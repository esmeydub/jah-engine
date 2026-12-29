//! PHP payloads and structural sharing; variable assignment with aliases belongs to Heap.
use crate::{DataError, PhpArray};
use crate::lifecycle::{ObjectId, ReferenceId};

// Keep the engine's public type path and ownership examples stable.
// Binary allocation and copy-on-write live in jah-types.
// Object and reference identities still belong to this engine.
// The alias adds no storage or conversion cost.

/// Binary string with explicit sharing and copy-on-write. `try_copy` is a deep copy.
/// ```compile_fail
/// use php_rust_engine::ByteString;
/// let mut s = ByteString::from_bytes(b"abc", 8).unwrap();
/// let view = s.as_bytes();
/// s.append(b"d").unwrap();
/// assert_eq!(view, b"abc");
/// ```
/// ```compile_fail
/// use php_rust_engine::ByteString;
/// let s = ByteString::from_bytes(b"abc", 8).unwrap();
/// let bytes = s.try_into_bytes().unwrap();
/// assert_eq!(s.len(), bytes.len());
/// ```
pub type ByteString = jah_types::ByteString;

#[derive(Debug)]
pub enum Value { Undefined, Null, Bool(bool), Int(i64), Float(f64), Bytes(ByteString), Array(PhpArray), Object(ObjectId), Reference(ReferenceId) }
impl Value {
    pub fn kind(&self) -> &'static str {
        match self { Self::Undefined => "undefined", Self::Null => "NULL", Self::Bool(_) => "boolean", Self::Int(_) => "integer", Self::Float(_) => "double", Self::Bytes(_) => "string", Self::Array(_) => "array", Self::Object(_) => "object", Self::Reference(_) => "reference" }
    }
    /// Structural slot copy: preserves reference identity; not PHP variable assignment.
    pub fn share(&self) -> Self {
        match self { Self::Undefined => Self::Undefined, Self::Null => Self::Null,
            Self::Bool(x) => Self::Bool(*x), Self::Int(x) => Self::Int(*x), Self::Float(x) => Self::Float(*x),
            Self::Bytes(x) => Self::Bytes(x.share()), Self::Array(x) => Self::Array(x.share()), Self::Object(x) => Self::Object(*x), Self::Reference(x) => Self::Reference(*x) }
    }
    /// Retain the phase04 explicit binary-buffer copy; arrays are semantic COW copies.
    pub fn try_copy(&self) -> Result<Self, DataError> {
        match self { Self::Bytes(x) => Ok(Self::Bytes(x.try_copy()?)), _ => Ok(self.share()) }
    }
}
