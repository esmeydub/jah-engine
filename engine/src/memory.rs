//! Local logical limits. These are not a global allocator or RSS budget.
pub use jah_types::DataError;
pub(crate) use jah_types::memory::{reserve, checked_end};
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
