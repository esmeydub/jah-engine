//! Static Predictor configuration transferred from measured laboratory experiments.
//! The experiment selector is absent from the ordinary production build.
mod selected;

// R101's measured candidates were rejected. A future non-baseline export
// needs an explicit production integration and validation before compiling.
#[cfg(not(feature = "transformer-lab"))]
const _: () = assert!(
    !selected::SHARE_SITES
        && !selected::SAMPLED_METHOD
        && !selected::METHOD_EDGE
        && !selected::METHOD_FULL
        && selected::RECENT == 0
);

#[derive(Clone, Copy)]
pub(super) struct Tuning {
    pub(super) class_aware: bool,
    pub(super) sampled_type: bool,
    #[cfg(any(test, feature = "transformer-lab"))]
    pub(super) share_sites: bool,
    #[cfg(any(test, feature = "transformer-lab"))]
    pub(super) sampled_method: bool,
    #[cfg(any(test, feature = "transformer-lab"))]
    pub(super) method_edge: bool,
    #[cfg(any(test, feature = "transformer-lab"))]
    pub(super) method_full: bool,
    #[cfg(feature = "transformer-lab")]
    pub(super) recent: u8,
}

impl Tuning {
    pub(super) fn selected() -> Self {
        let config = Self {
            class_aware: selected::CLASS_AWARE,
            sampled_type: selected::SAMPLED_TYPE,
            #[cfg(any(test, feature = "transformer-lab"))]
            share_sites: selected::SHARE_SITES,
            #[cfg(any(test, feature = "transformer-lab"))]
            sampled_method: selected::SAMPLED_METHOD,
            #[cfg(any(test, feature = "transformer-lab"))]
            method_edge: selected::METHOD_EDGE,
            #[cfg(any(test, feature = "transformer-lab"))]
            method_full: selected::METHOD_FULL,
            #[cfg(feature = "transformer-lab")]
            recent: selected::RECENT,
        };
        #[cfg(feature = "transformer-lab")]
        {
            return match std::env::var("JAH_PREDICTOR_EXPERIMENT").as_deref() {
                Ok("legacy") => Self {
                    class_aware: false,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("base" | "class") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("type") => Self {
                    class_aware: false,
                    sampled_type: true,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("both") => Self {
                    class_aware: true,
                    sampled_type: true,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("shared") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: true,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("shared-sampled") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: true,
                    sampled_method: true,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("site-sampled") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: true,
                    method_edge: false,
                    method_full: false,
                    recent: 0,
                },
                Ok("shared-word") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: true,
                    sampled_method: false,
                    method_edge: true,
                    method_full: false,
                    recent: 0,
                },
                Ok("site-word") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: true,
                    method_full: false,
                    recent: 0,
                },
                Ok("shared-full") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: true,
                    sampled_method: false,
                    method_edge: false,
                    method_full: true,
                    recent: 0,
                },
                Ok("recent") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 1,
                },
                Ok("recent-site") => Self {
                    class_aware: true,
                    sampled_type: false,
                    share_sites: false,
                    sampled_method: false,
                    method_edge: false,
                    method_full: false,
                    recent: 2,
                },
                _ => config,
            };
        }
        #[cfg(not(feature = "transformer-lab"))]
        config
    }
}

// This fingerprint only selects a slot. It never establishes identity.
pub(super) fn sample(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let Some((&first, rest)) = bytes.split_first() else {
        return 0;
    };
    let last = rest.last().copied().unwrap_or(first);
    let center = bytes[bytes.len() / 2];
    (bytes.len() as u32).wrapping_mul(0x85eb_ca6b)
        ^ u32::from(first).rotate_left(7)
        ^ u32::from(center).rotate_left(15)
        ^ u32::from(last).rotate_left(23)
}

// Mix up to four leading and trailing bytes with the existing length/first-byte key.
// Byte-indexing supports UTF-8 without reading beyond the string.
#[cfg(any(test, feature = "transformer-lab"))]
pub(super) fn words(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let mut first = 0u32;
    let mut last = 0u32;
    for &byte in bytes.iter().take(4) {
        first = (first << 8) | u32::from(byte);
    }
    for &byte in bytes[bytes.len().saturating_sub(4)..].iter() {
        last = (last << 8) | u32::from(byte);
    }
    first.rotate_left(11) ^ last.rotate_left(21)
}

// Even an oversized PHP method spelling costs at most 256 bytes to route.
#[cfg(any(test, feature = "transformer-lab"))]
pub(super) fn full_method(name: &str) -> u32 {
    name.as_bytes()
        .iter()
        .take(256)
        .fold(0x811c_9dc5u32, |key, &byte| {
            (key ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
}
