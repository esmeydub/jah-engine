//! Bounded quantization used by Predictor.
pub(super) fn token(events: usize, total: u128) -> [u8; 2] {
    if events == 0 || total < events as u128 {
        return [0; 2];
    }
    [
        events.ilog2().min(16) as u8,
        (16 * events as u128 / total) as u8,
    ]
}
