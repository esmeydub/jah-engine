//! One-way aggregate boundary for a single CLI request. Only bounded samples enter the model.
use super::{execute_request, with_worker, ArrayMode, Request, R, SOURCE_LIMIT};
use crate::ini::Settings;
use std::path::PathBuf;

/// Four tokens. Each contains a count bucket and a fraction in sixteenths.
/// No site, identifier, payload, pointer or exact counter crosses the boundary.
pub use super::optimization::Outcome;
pub use crate::transformer::Signals;

#[derive(Default)]
pub struct Measurement {
    pub guarded: bool,
    pub signals: Signals,
    pub outcome: Outcome,
    #[cfg(feature = "transformer-lab")]
    pub training: [u8; 4],
}

use super::signals::token;

/// Additional lab-only log2 buckets: depth, dispatch volume, unit volume and work.
#[cfg(feature = "transformer-lab")]
pub(super) fn training_snapshot(req: &Request) -> [u8; 4] {
    let bucket = |n: usize| if n == 0 { 0 } else { n.ilog2().min(16) as u8 };
    [
        bucket(req.peak_depth),
        bucket(req.methods.hits.saturating_add(req.methods.misses)),
        bucket(req.units.hits.saturating_add(req.units.scans)),
        bucket(1_000_000usize.saturating_sub(req.work)),
    ]
}

pub(super) fn snapshot(req: &Request) -> Signals {
    let m = &req.methods;
    aggregate(
        m.hits,
        m.misses,
        m.skipped,
        req.types.counts(),
        req.units.hits,
        req.units.scans,
    )
}

pub(super) fn aggregate(
    mh: usize,
    mm: usize,
    skipped: usize,
    (hits, misses): (usize, usize),
    uh: usize,
    scans: usize,
) -> Signals {
    [
        token(mh, mh as u128 + mm as u128),
        token(hits, hits as u128 + misses as u128),
        token(uh, uh as u128 + scans as u128),
        // Skipped replacements are already included in misses.
        token(skipped, mm as u128),
    ]
}

/// Identical request limits and lifecycle, without a resident cache.
pub fn run(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: Settings,
) -> R<((Vec<u8>, i32), Signals)> {
    run_mode(source, file, mode, settings, false).map(|(r, m)| (r, m.signals))
}

pub fn run_mode(
    source: Vec<u8>,
    file: PathBuf,
    mode: ArrayMode,
    settings: Settings,
    guarded: bool,
) -> R<((Vec<u8>, i32), Measurement)> {
    if source.len() > SOURCE_LIMIT {
        return Err("source limit".into());
    }
    with_worker(false, move |_| {
        let mut profile = Measurement {
            guarded,
            ..Measurement::default()
        };
        let result = execute_request(
            source,
            file,
            mode,
            settings,
            true,
            false,
            None,
            Some(&mut profile),
        )?;
        Ok((result, profile))
    })
}

#[cfg(test)]
mod tests {
    use super::token;
    #[test]
    fn bucket_boundaries() {
        assert_eq!(token(0, 0), [0, 0]);
        assert_eq!(token(31, 62), [4, 8]);
        assert_eq!(token(32, 64), [5, 8]);
        assert_eq!(token(1, 0), [0, 0]);
    }
    #[test]
    fn bounded_wide_counts() {
        assert_eq!(token(usize::MAX, 2 * usize::MAX as u128), [16, 8]);
        assert_eq!(token(usize::MAX, usize::MAX as u128), [16, 16]);
    }
}
