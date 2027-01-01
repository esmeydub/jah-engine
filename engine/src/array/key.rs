//! PHP keys use integer normalization, independent of byte storage.
use std::{
    hash::{Hash, Hasher},
    rc::Rc,
};

const INLINE_BYTES: usize = 15;

#[derive(Debug, Clone)]
enum Key {
    Int(i64),
    Inline {
        length: u8,
        bytes: [u8; INLINE_BYTES],
    },
    Shared(Rc<[u8]>),
}

#[derive(Debug, Clone)]
pub struct ArrayKey(Key);

impl ArrayKey {
    // Object iteration preserves numeric property names as strings.
    pub(crate) fn property(value: &[u8]) -> Self {
        if value.len() <= INLINE_BYTES {
            let mut bytes = [0; INLINE_BYTES];
            bytes[..value.len()].copy_from_slice(value);
            Self(Key::Inline {
                length: value.len() as u8,
                bytes,
            })
        } else {
            Self(Key::Shared(Rc::from(value)))
        }
    }

    pub fn int(value: i64) -> Self {
        Self(Key::Int(value))
    }

    /// Normalize canonical signed decimal keys within the i64 range.
    pub fn bytes(value: &[u8]) -> Self {
        if value == b"0" {
            return Self::int(0);
        }
        if matches!(value, [b'1'..=b'9', ..] | [b'-', b'1'..=b'9', ..]) {
            if let Some(integer) = std::str::from_utf8(value)
                .ok()
                .and_then(|decimal| decimal.parse::<i64>().ok())
            {
                return Self::int(integer);
            }
        }
        Self::property(value)
    }

    pub fn as_int(&self) -> Option<i64> {
        match self.0 {
            Key::Int(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match &self.0 {
            Key::Int(_) => None,
            Key::Inline { length, bytes } => Some(&bytes[..usize::from(*length)]),
            Key::Shared(bytes) => Some(bytes),
        }
    }
}

impl PartialEq for ArrayKey {
    fn eq(&self, other: &Self) -> bool {
        match (self.as_int(), other.as_int()) {
            (Some(left), Some(right)) => left == right,
            (None, None) => self.as_bytes() == other.as_bytes(),
            _ => false,
        }
    }
}

impl Eq for ArrayKey {}

impl Hash for ArrayKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if let Some(integer) = self.as_int() {
            0u8.hash(state);
            integer.hash(state);
        } else if let Some(bytes) = self.as_bytes() {
            1u8.hash(state);
            bytes.hash(state);
        }
    }
}
