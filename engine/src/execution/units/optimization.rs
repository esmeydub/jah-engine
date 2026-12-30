//! Request-local Predictor policy over a static, validated decision table.
pub type Signals = [[u8; 2]; 4];
mod learned;
pub(super) const LEARNED_ENABLED: bool = learned::HAS_APPROVALS;

mod site;
use site::{Evidence, SITES, STEP};
const WINDOW: u8 = 32;
const MIN_HITS: u8 = 8;
const CHECKS: usize = 4;
const PROBES: u16 = 8192;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Idle,
    Declined,
    Approved,
    Reused,
}

#[cfg(feature = "transformer-lab")]
impl Outcome {
    pub fn message(self) -> &'static [u8] {
        match self {
            Self::Idle => b"transformer v2 guarded idle\n",
            Self::Declined => b"transformer v2 guarded declined\n",
            Self::Approved => b"transformer v2 guarded approved\n",
            Self::Reused => b"transformer v2 guarded reused\n",
        }
    }
}

enum Plan {
    RetainOne,
}

// Recheck raw engine counters independently of the quantized model input.
fn validate(approved: bool, skipped: usize, misses: usize) -> Option<Plan> {
    if approved && skipped >= STEP && skipped <= misses && skipped >= misses.div_ceil(4) {
        Some(Plan::RetainOne)
    } else {
        None
    }
}

#[derive(Default)]
pub(super) struct Policy {
    samples: usize,
    sites: Vec<Evidence>,
    selected: Option<usize>,
    window: u8,
    window_hits: u8,
    remaining: u16,
    pub(super) outcome: Outcome,
}

impl Policy {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            samples: if enabled { CHECKS } else { 0 },
            ..Self::default()
        }
    }

    pub(super) fn sampling(&self) -> bool {
        self.samples != 0
    }

    pub(super) fn record(&mut self, offset: u32, method: &str, skipped: bool) {
        self.record_with(offset, method, skipped, learned::permits);
    }

    fn record_with(
        &mut self,
        offset: u32,
        method: &str,
        skipped: bool,
        propose: impl FnOnce(Signals) -> bool,
    ) {
        if !self.sampling() {
            return;
        }
        let index = match self.sites.iter().position(|e| e.matches(offset, method)) {
            Some(index) => index,
            None if self.sites.len() < SITES && skipped => {
                if self.sites.try_reserve_exact(1).is_err() {
                    return;
                }
                let Some(evidence) = Evidence::new(offset, method) else {
                    return;
                };
                self.sites.push(evidence);
                self.sites.len() - 1
            }
            None => return,
        };
        let evidence = &mut self.sites[index];
        if !evidence.record(skipped) {
            return;
        }
        let skips = evidence.skipped;
        let misses = evidence.misses;
        self.consider(
            skips,
            misses,
            || {
                [
                    [0, 0],
                    [0, 0],
                    [0, 0],
                    super::signals::token(skips, misses as u128),
                ]
            },
            propose,
        );
        if self.active() {
            self.selected = Some(index);
        }
    }

    fn consider(
        &mut self,
        skipped: usize,
        misses: usize,
        snapshot: impl FnOnce() -> Signals,
        propose: impl FnOnce(Signals) -> bool,
    ) {
        if !self.sampling() || skipped < STEP {
            return;
        }
        self.samples -= 1;
        self.outcome = Outcome::Declined;
        if let Some(Plan::RetainOne) = validate(propose(snapshot()), skipped, misses) {
            self.samples = 0;
            self.remaining = PROBES;
            self.outcome = Outcome::Approved;
        }
    }

    pub(super) fn matches(&self, offset: u32, method: &str) -> bool {
        self.active()
            && self
                .selected
                .is_some_and(|i| self.sites[i].matches(offset, method))
    }

    pub(super) fn active(&self) -> bool {
        self.remaining != 0
    }

    pub(super) fn charge(&mut self, hit: bool, selected_site: bool) {
        if self.active() {
            self.remaining -= 1;
            if hit {
                self.outcome = Outcome::Reused;
            }
            if selected_site {
                self.window += 1;
                self.window_hits += u8::from(hit);
                if self.window == WINDOW {
                    if self.window_hits < MIN_HITS {
                        self.remaining = 0;
                    }
                    self.window = 0;
                    self.window_hits = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
