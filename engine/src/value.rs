//! PHP payloads and structural sharing; variable assignment with aliases belongs to Heap.
use crate::memory::{reserve, checked_end, DataError};
use crate::PhpArray;
use crate::lifecycle::{ObjectId, ReferenceId};
use std::rc::Rc;

#[derive(Debug)]
struct Buffer { bytes: Vec<u8>, limit: usize }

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
#[derive(Debug)]
pub struct ByteString { inner: Rc<Buffer> }
impl ByteString {
    pub fn new(limit: usize) -> Self { Self { inner: Rc::new(Buffer { bytes: Vec::new(), limit }) } }
    pub fn with_capacity(capacity: usize, limit: usize) -> Result<Self, DataError> {
        checked_end(0, capacity, limit)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(capacity).map_err(|_| DataError::AllocationFailed)?;
        Ok(Self { inner: Rc::new(Buffer { bytes, limit }) })
    }
    pub fn from_bytes(bytes: &[u8], limit: usize) -> Result<Self, DataError> {
        let mut result = Self::with_capacity(bytes.len(), limit)?;
        Rc::get_mut(&mut result.inner).expect("fresh owner").bytes.extend_from_slice(bytes);
        Ok(result)
    }
    /// Bound the initial fragments separately from the completed buffer's growth.
    /// The stored limit covers the initial bytes even if the preferred limit is smaller.
    pub(crate) fn from_slices(parts: &[&[u8]], initial_limit: usize, preferred_limit: usize) -> Result<Self, DataError> {
        let len = parts.iter().try_fold(0, |len, part| checked_end(len, part.len(), initial_limit))?;
        let mut result = Self::with_capacity(len, preferred_limit.max(len))?;
        let target = &mut Rc::get_mut(&mut result.inner).expect("fresh owner").bytes;
        for part in parts {
            target.extend_from_slice(part);
        }
        Ok(result)
    }
    /// Build an exactly sized binary result, reserving before invoking the mapper.
    pub(crate) fn from_byte_fn(len: usize, limit: usize, f: impl FnMut(usize) -> u8) -> Result<Self, DataError> {
        let mut result = Self::with_capacity(len, limit)?;
        Rc::get_mut(&mut result.inner).expect("fresh owner").bytes.extend((0..len).map(f));
        Ok(result)
    }
    pub fn as_bytes(&self) -> &[u8] { &self.inner.bytes }
    pub fn len(&self) -> usize { self.inner.bytes.len() }
    pub fn is_empty(&self) -> bool { self.inner.bytes.is_empty() }
    pub fn capacity(&self) -> usize { self.inner.bytes.capacity() }
    pub fn limit(&self) -> usize { self.inner.limit }
    pub fn share(&self) -> Self { Self { inner: Rc::clone(&self.inner) } }
    pub fn shares_storage(&self, other: &Self) -> bool { Rc::ptr_eq(&self.inner, &other.inner) }
    pub fn append(&mut self, bytes: &[u8]) -> Result<(), DataError> {
        let end = checked_end(self.len(), bytes.len(), self.limit())?;
        if bytes.is_empty() { return Ok(()); }
        if let Some(inner) = Rc::get_mut(&mut self.inner) {
            reserve(&mut inner.bytes, bytes.len(), inner.limit)?;
            inner.bytes.extend_from_slice(bytes);
        } else {
            let mut next = Self::with_capacity(end, self.limit())?;
            let target = &mut Rc::get_mut(&mut next.inner).expect("fresh owner").bytes;
            target.extend_from_slice(self.as_bytes());
            target.extend_from_slice(bytes);
            *self = next;
        }
        Ok(())
    }
    /// Build a repeated byte string with one bounded reservation.
    pub(crate) fn repeated(&self, size: usize, limit: usize) -> Result<Self, DataError> {
        if size == self.len() && self.limit() == limit {
            return Ok(self.share());
        }
        if size == 0 {
            return Ok(Self::new(limit));
        }
        if self.is_empty() || size < self.len() {
            return Err(DataError::InvalidValue);
        }
        let mut result = Self::with_capacity(size, limit)?;
        let target = &mut Rc::get_mut(&mut result.inner).expect("fresh owner").bytes;
        target.extend_from_slice(self.as_bytes());
        while target.len() < size {
            let additional = target.len().min(size - target.len());
            target.extend_from_within(..additional);
        }
        Ok(result)
    }

    pub fn set_byte(&mut self, index: usize, byte: u8) -> Result<(), DataError> {
        if index >= self.len() { return Err(DataError::OutOfBounds); }
        if let Some(inner) = Rc::get_mut(&mut self.inner) { inner.bytes[index] = byte; }
        else {
            let mut next = self.try_copy()?;
            Rc::get_mut(&mut next.inner).expect("fresh owner").bytes[index] = byte;
            *self = next;
        }
        Ok(())
    }
    // Logical byte-work bound: one store, padding, and possible relocation/copy.
    pub(crate) fn offset_write_work(&self, index: usize) -> Result<usize, DataError> {
        let end=index.checked_add(1).ok_or(DataError::SizeOverflow)?;
        if end > self.limit() {return Err(DataError::LimitExceeded);}
        let growth=end.saturating_sub(self.len());
        let copy=if Rc::strong_count(&self.inner)>1 || end>self.capacity() {self.len()}else{0};
        growth.checked_add(copy).and_then(|n|n.checked_add(1)).ok_or(DataError::SizeOverflow)
    }
    pub(crate) fn write_offset(&mut self, index: usize, byte: u8) -> Result<(), DataError> {
        if index < self.len() {return self.set_byte(index,byte);}
        let end=index.checked_add(1).ok_or(DataError::SizeOverflow)?;
        if end > self.limit() {return Err(DataError::LimitExceeded);}
        if let Some(inner)=Rc::get_mut(&mut self.inner) {
            let additional=end-inner.bytes.len();
            reserve(&mut inner.bytes,additional,inner.limit)?;
            inner.bytes.resize(end,b' ');
            inner.bytes[index]=byte;
        }else{
            let mut next=Self::with_capacity(end,self.limit())?;
            let bytes=&mut Rc::get_mut(&mut next.inner).expect("fresh owner").bytes;
            bytes.extend_from_slice(self.as_bytes());
            bytes.resize(end,b' ');
            bytes[index]=byte;
            *self=next;
        }
        Ok(())
    }
    pub fn try_copy(&self) -> Result<Self, DataError> { Self::from_bytes(self.as_bytes(), self.limit()) }
    /// Exclusive storage retains capacity. Shared storage is discarded, never mutated.
    pub fn clear(&mut self) {
        if let Some(inner) = Rc::get_mut(&mut self.inner) { inner.bytes.clear(); }
        else { *self = Self::new(self.limit()); }
    }
    /// Move without copying if exclusive; otherwise return the original owner.
    pub fn try_into_bytes(self) -> Result<Vec<u8>, Self> {
        Rc::try_unwrap(self.inner).map(|inner| inner.bytes).map_err(|inner| Self { inner })
    }
}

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
