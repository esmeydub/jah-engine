//! Bounded lookup of a computed member name against a known source class.
use super::{classes, Error, Heap, Limits, Value, MAX_CLASS_METHODS};
use crate::ByteString;

#[derive(Debug)]
pub(crate) struct MemberName {
    pub(crate) name: ByteString,
    pub(crate) is_static: bool,
}

#[derive(Debug)]
pub struct StaticMethodNames {
    pub(crate) class: ByteString,
    pub(crate) members: Vec<MemberName>,
    pub(crate) has_fallback: bool,
}

pub(super) enum Resolution {
    Direct(usize),
    Magic(Option<ByteString>),
    NotString,
    Fault(ByteString),
}

impl StaticMethodNames {
    pub(super) fn validate(&self, limits: Limits) -> Result<(), Error> {
        if self.members.len() > MAX_CLASS_METHODS {
            return Err(Error::ResourceLimit);
        }
        classes::class_name_cost(&self.class, limits)?;
        for member in &self.members {
            classes::name_cost(&member.name, limits)?;
        }
        Ok(())
    }

    pub(super) fn resolve(&self, value: &Value, heap: &Heap, limits: Limits) -> Result<Resolution, Error> {
        let Value::Bytes(name) = value else { return Ok(Resolution::NotString); };
        let bytes = name.as_bytes();
        // A full-length comparison is only needed when the lengths agree.
        let work = self.members.len().checked_mul(1 + bytes.len().min(super::MAX_CLASS_NAME))
            .ok_or(Error::ResourceLimit)?;
        heap.charge_class_work(work)?;
        if let Some((index, member)) = self.members.iter().enumerate()
            .find(|(_, member)| member.name.as_bytes().eq_ignore_ascii_case(bytes))
        {
            if member.is_static {
                return Ok(Resolution::Direct(index + 1));
            }
            let message = self.message(&[
                b"Non-static method ", self.class.as_bytes(), b"::", member.name.as_bytes(),
                b"() cannot be called statically",
            ], limits)?;
            return Ok(Resolution::Fault(message));
        }

        heap.charge_class_work(bytes.len())?;
        let prefix = bytes.split(|&byte| byte == 0).next().unwrap_or(bytes);
        if self.has_fallback {
            let truncated = if prefix.len() == bytes.len() {
                None
            } else {
                Some(ByteString::from_bytes(prefix, limits.string_bytes)?)
            };
            return Ok(Resolution::Magic(truncated));
        }
        let message = self.message(&[
            b"Call to undefined method ", self.class.as_bytes(), b"::", prefix, b"()",
        ], limits)?;
        Ok(Resolution::Fault(message))
    }

    fn message(&self, parts: &[&[u8]], limits: Limits) -> Result<ByteString, Error> {
        Ok(ByteString::from_slices(parts, limits.string_bytes, limits.string_bytes)?)
    }
}
