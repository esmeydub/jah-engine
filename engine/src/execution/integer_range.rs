//! Integer progression planning independent of storage layout.
#[derive(Debug, Clone, Copy)]
pub(super) enum RangeFault { ZeroStep, NegativeIncreasingStep, StepExceedsSpan, Capacity }

pub(super) fn plan(
    start: i64, end: i64, step: i64, limit: usize,
) -> Result<impl ExactSizeIterator<Item = i64>, RangeFault> {
    if step == 0 { return Err(RangeFault::ZeroStep); }
    if start < end && step < 0 { return Err(RangeFault::NegativeIncreasingStep); }

    let start = i128::from(start);
    let end = i128::from(end);
    let span = (end - start).abs();
    let magnitude = i128::from(step).abs();
    if span != 0 && magnitude > span { return Err(RangeFault::StepExceedsSpan); }

    let count = usize::try_from(span / magnitude + 1).map_err(|_| RangeFault::Capacity)?;
    if count > limit { return Err(RangeFault::Capacity); }
    let stride = if start > end { -magnitude } else { magnitude };
    // The last emitted index is at most span / magnitude. Each value
    // therefore fits between the original i64 endpoints, without wrapping.
    Ok((0..count).map(move |index| (start + index as i128 * stride) as i64))
}
