//! A bounded two-way inline cache for request-local user methods.
//! The trained index only selects a bucket. Every use verifies the full
//! class and method spelling, even if a bucket is shared across call sites.
//! Only immutable positive declarations are retained, never the receiver.
use super::{
    optimization::Policy,
    tuning::{self, Tuning},
    Function, Rc, Request,
};

const BUCKETS: usize = 256;
const MAX_KEY: usize = 256;

pub(super) struct Target {
    site: u32,
    pub class: String,
    method: String,
    pub fun: Rc<Function>,
}

#[derive(Default)]
struct Bucket {
    ways: [Option<Rc<Target>>; 2],
    replacements: u8,
    pause: u8,
}

#[derive(Default)]
pub(super) struct Methods {
    pub(super) policy: Policy,
    #[cfg(feature = "transformer-lab")]
    class_aware: bool,
    #[cfg(feature = "transformer-lab")]
    share_sites: bool,
    #[cfg(feature = "transformer-lab")]
    sampled_method: bool,
    #[cfg(feature = "transformer-lab")]
    method_edge: bool,
    #[cfg(feature = "transformer-lab")]
    method_full: bool,
    #[cfg(feature = "transformer-lab")]
    recent_mode: u8,
    #[cfg(feature = "transformer-lab")]
    recent_index: Option<usize>,
    #[cfg(feature = "transformer-lab")]
    recent_site: u32,
    retained: Option<Rc<Target>>,
    entries: Vec<Bucket>,
    pub skipped: usize,
    pub hits: usize,
    pub misses: usize,
}

impl Request {
    pub(super) fn learn_method(
        &mut self,
        site: u32,
        class: &str,
        method: &str,
        fun: &Rc<Function>,
    ) {
        self.methods.train(site, class, method, fun);
    }
}

impl Target {
    fn direct(class: &str, method: &str, fun: &Function) -> bool {
        !method.starts_with("__")
            && !method.is_empty()
            && fun.visibility == "public"
            && fun.ctx.class == class
            && fun.ctx.function == method
            && fun.captures.is_empty()
    }
}

impl Methods {
    pub(super) fn new(enabled: bool) -> Self {
        #[cfg(feature = "transformer-lab")]
        let tuning = Tuning::selected();
        Self {
            policy: Policy::new(enabled && super::optimization::LEARNED_ENABLED),
            #[cfg(feature = "transformer-lab")]
            class_aware: tuning.class_aware,
            #[cfg(feature = "transformer-lab")]
            share_sites: tuning.share_sites,
            #[cfg(feature = "transformer-lab")]
            sampled_method: tuning.sampled_method,
            #[cfg(feature = "transformer-lab")]
            method_edge: tuning.method_edge,
            #[cfg(feature = "transformer-lab")]
            method_full: tuning.method_full,
            #[cfg(feature = "transformer-lab")]
            recent_mode: tuning.recent,
            ..Self::default()
        }
    }

    #[cfg(feature = "transformer-lab")]
    fn bucket(&self, site: u32, class: &str, method: &str) -> usize {
        let config = Tuning {
            class_aware: self.class_aware,
            share_sites: self.share_sites,
            sampled_method: self.sampled_method,
            method_edge: self.method_edge,
            method_full: self.method_full,
            recent: self.recent_mode,
            sampled_type: false,
        };
        route(site, class, method, config)
    }

    #[cfg(not(feature = "transformer-lab"))]
    fn bucket(&self, site: u32, class: &str, method: &str) -> usize {
        // The held-out evaluation retained R100's exact production routing.
        let salt = u32::from(method.as_bytes().first().copied().unwrap_or(0));
        let key = site ^ (method.len() as u32).rotate_left(12) ^ salt.rotate_left(20);
        let key = if Tuning::selected().class_aware {
            key ^ tuning::sample(class)
        } else {
            key
        };
        (key.wrapping_mul(0x9e37_79b9) >> (32 - BUCKETS.trailing_zeros())) as usize
    }

    pub(super) fn probe(&mut self, site: u32, class: &str, method: &str) -> Option<Rc<Target>> {
        #[cfg(feature = "transformer-lab")]
        let recent = self.recent_mode;
        #[cfg(feature = "transformer-lab")]
        if recent != 0 && (recent == 1 || self.recent_site == site) {
            if let Some(bucket) = self
                .recent_index
                .and_then(|index| self.entries.get_mut(index))
            {
                if let Some(target) = &bucket.ways[0] {
                    if target.class == class && target.method == method {
                        self.hits += 1;
                        bucket.replacements = 0;
                        self.recent_site = site;
                        return Some(target.clone());
                    }
                }
            }
        }
        let index = self.bucket(site, class, method);
        if let Some(bucket) = self.entries.get_mut(index) {
            for way in 0..2 {
                if let Some(target) = &bucket.ways[way] {
                    if target.class == class && target.method == method {
                        self.hits += 1;
                        bucket.replacements = 0;
                        let result = target.clone();
                        if way != 0 {
                            bucket.ways.swap(0, way);
                        }
                        #[cfg(feature = "transformer-lab")]
                        if recent != 0 {
                            self.recent_index = Some(index);
                            self.recent_site = site;
                        }
                        return Some(result);
                    }
                }
            }
        }
        if self.policy.active() {
            // Charge every additional check, including unsuccessful ones.
            let hit = self
                .retained
                .as_ref()
                .filter(|t| t.site == site && t.class == class && t.method == method)
                .cloned();
            self.policy
                .charge(hit.is_some(), self.policy.matches(site, method));
            if !self.policy.active() {
                self.retained = None;
            }
            if hit.is_some() {
                self.hits += 1;
                return hit;
            }
        }
        self.misses += 1;
        None
    }

    pub(super) fn train(&mut self, site: u32, class: &str, method: &str, fun: &Rc<Function>) {
        if class.len().saturating_add(method.len()) > MAX_KEY || !fun.captures.is_empty() {
            return;
        }
        if self.entries.is_empty() {
            if self.entries.try_reserve_exact(BUCKETS).is_err() {
                return;
            }
            self.entries.resize_with(BUCKETS, Default::default);
        }
        let index = self.bucket(site, class, method);
        let bucket = &mut self.entries[index];
        // Arguments can recurse and install exactly the target we missed.
        if bucket
            .ways
            .iter()
            .flatten()
            .any(|t| t.class == class && t.method == method)
        {
            return;
        }
        let eligible = (self.policy.sampling() || self.policy.matches(site, method))
            && Target::direct(class, method, fun)
            && bucket.ways.iter().all(|way| {
                way.as_ref().is_some_and(|t| {
                    t.site == site
                        && t.method == method
                        && t.class != class
                        && Target::direct(&t.class, method, &t.fun)
                })
            });
        if eligible {
            self.policy.record(site, method, bucket.pause != 0);
        }
        if bucket.ways[1].is_some() {
            // Keep looking up the two survivors. Only pause allocations.
            // A new dominant class can always enter after eight misses.
            if bucket.pause != 0 {
                bucket.pause -= 1;
                self.skipped += 1;
                return;
            }
            bucket.replacements += 1;
            if bucket.replacements == 4 {
                bucket.replacements = 0;
                bucket.pause = 8;
            }
        }
        // Keep at most one already-resolved declaration about to be evicted.
        if eligible && self.retained.is_none() && self.policy.matches(site, method) {
            self.retained = bucket.ways[1].take();
        }
        bucket.ways[1] = bucket.ways[0].take();
        bucket.ways[0] = Some(Rc::new(Target {
            site,
            class: class.into(),
            method: method.into(),
            fun: fun.clone(),
        }));
        #[cfg(feature = "transformer-lab")]
        if self.recent_mode != 0 {
            self.recent_index = Some(index);
            self.recent_site = site;
        }
    }
}

// Routing is a bounded hint; it never establishes the method identity.
#[cfg(any(test, feature = "transformer-lab"))]
fn route(site: u32, class: &str, method: &str, config: Tuning) -> usize {
    let method_key = if config.method_full {
        tuning::full_method(method).rotate_left(11)
    } else if config.sampled_method {
        tuning::sample(method).rotate_left(11)
    } else {
        let salt = u32::from(method.as_bytes().first().copied().unwrap_or(0));
        let base = (method.len() as u32).rotate_left(12) ^ salt.rotate_left(20);
        if config.method_edge {
            base ^ tuning::words(method)
        } else {
            base
        }
    };
    let offset = if config.share_sites { 0 } else { site };
    let key = offset ^ method_key;
    let key = if config.class_aware {
        key ^ tuning::sample(class)
    } else {
        key
    };
    (key.wrapping_mul(0x9e37_79b9) >> (32 - BUCKETS.trailing_zeros())) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(shared: bool, sampled: bool, edge: bool, full: bool) -> Tuning {
        Tuning {
            class_aware: true,
            sampled_type: false,
            share_sites: shared,
            sampled_method: sampled,
            method_edge: edge,
            method_full: full,
            #[cfg(feature = "transformer-lab")]
            recent: 0,
        }
    }

    #[test]
    fn shared_index_ignores_source_offset_only_when_selected() {
        for c in [
            config(true, false, false, false),
            config(true, true, false, false),
            config(true, false, true, false),
            config(true, false, false, true),
        ] {
            let index = route(0, "Example", "run", c);
            assert!((1..1000).all(|site| route(site, "Example", "run", c) == index));
        }
        let c = config(false, false, false, false);
        assert!(
            (1..1000).any(|site| route(site, "Example", "run", c) != route(0, "Example", "run", c))
        );
    }

    #[test]
    fn routing_hashes_are_bounded_for_short_and_non_ascii_keys() {
        for c in [
            config(false, false, false, false),
            config(true, true, false, false),
            config(true, false, true, false),
            config(true, false, false, true),
        ] {
            for name in [
                "",
                "x",
                "xy",
                "xyz",
                "abcd",
                "例",
                "xé例",
                "many_bytes_of_method_name",
            ] {
                assert!(route(u32::MAX, name, name, c) < BUCKETS);
            }
            let long = "x".repeat(8192);
            assert!(route(u32::MAX, &long, &long, c) < BUCKETS);
        }
    }
}
