#![forbid(unsafe_code)]
//! Bounded PHP byte storage, independent of execution and heap identities.
mod bytes;
pub mod memory;
pub use bytes::ByteString;
pub use memory::DataError;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_cow() {
        let mut a = ByteString::from_bytes(b"a", 3).unwrap();
        let b = a.share();
        a.write_offset(2, b'c').unwrap();
        assert_eq!(a.as_bytes(), b"a c");
        assert_eq!(b.as_bytes(), b"a");
        assert_eq!(a.append(b"!"), Err(DataError::LimitExceeded));
        assert_eq!(a.as_bytes(), b"a c");
    }
    #[test]
    fn repeated_bytes() {
        let a = ByteString::from_bytes(b"a\0", 2).unwrap();
        assert_eq!(a.repeated(6, 6).unwrap().as_bytes(), b"a\0a\0a\0");
        assert_eq!(a.repeated(6, 5).unwrap_err(), DataError::LimitExceeded);
    }
}
