//! Local logical limits. These are not a global allocator or RSS budget.
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataError {
    LimitExceeded,
    SizeOverflow,
    AllocationFailed,
    OutOfBounds,
    IndexOccupied,
    InvalidValue,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LimitExceeded => "logical container limit exceeded",
            Self::SizeOverflow => "size arithmetic overflow",
            Self::AllocationFailed => "reservation failed",
            Self::OutOfBounds => "index outside container",
            Self::IndexOccupied => "automatic integer key already occupied",
            Self::InvalidValue => "undefined is not an array element",
        })
    }
}
impl std::error::Error for DataError {}

pub(crate) fn checked_end(len: usize, additional: usize, limit: usize) -> Result<usize, DataError> {
    let end = len.checked_add(additional).ok_or(DataError::SizeOverflow)?;
    if end > limit { return Err(DataError::LimitExceeded); }
    Ok(end)
}

/// Geometric growth capped at the logical limit for the requested capacity.
/// Vec may reserve more capacity than requested; this is not a physical limit.
pub(crate) fn reserve<T>(vec: &mut Vec<T>, additional: usize, limit: usize) -> Result<(), DataError> {
    let end = checked_end(vec.len(), additional, limit)?;
    if end > vec.capacity() {
        let target = end.max(vec.capacity().saturating_mul(2).max(8).min(limit));
        vec.try_reserve_exact(target - vec.len()).map_err(|_| DataError::AllocationFailed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic_and_limits() {
        assert_eq!(checked_end(usize::MAX, 1, usize::MAX), Err(DataError::SizeOverflow));
        assert_eq!(checked_end(4, 1, 4), Err(DataError::LimitExceeded));
        assert_eq!(checked_end(4, 0, 4), Ok(4));
        let mut v = Vec::<u8>::new();
        assert_eq!(reserve(&mut v, usize::MAX, usize::MAX), Err(DataError::AllocationFailed));
        assert!(v.is_empty());
    }
}
