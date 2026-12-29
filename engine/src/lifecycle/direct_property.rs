//! A direct probe borrows initialized scalar data only. No field pointer survives the instruction.
use super::{ByteString, Heap, HeapError, Node, ObjectId, Value};

impl Heap {
    #[inline]
    pub(crate) fn direct_scalar(
        &self,
        id: ObjectId,
        name: &[u8],
        slot: u8,
        descriptor_work: usize,
    ) -> Result<Option<&Value>, HeapError> {
        let Node::Object {
            class,
            fields,
            unset_declared: 0,
        } = self.node(id.0)?
        else {
            return Ok(None);
        };
        let Some((key, v)) = fields.get(usize::from(slot)) else {
            return Ok(None);
        };
        if *class == 0
            || key.as_bytes() != name
            || !matches!(
                v,
                Value::Null | Value::Int(_) | Value::Float(_) | Value::Bytes(_) | Value::Bool(_)
            )
        {
            return Ok(None);
        }
        // From here on there is no fallback. Preserve each failure boundary.
        self.charge_class_work(descriptor_work)?;
        self.class_lookup_fields(*class, fields.len(), name)?;
        Ok(Some(v))
    }

    #[inline]
    pub(crate) fn store_direct_scalar(
        &mut self,
        id: ObjectId,
        name: &ByteString,
        value: &Value,
        slot: u8,
        descriptor_work: usize,
    ) -> Result<bool, HeapError> {
        if self
            .direct_scalar(id, name.as_bytes(), slot, descriptor_work)?
            .is_none()
        {
            return Ok(false);
        }
        // Retain the second authority charge and the existing checked store.
        self.charge_class_work(descriptor_work)?;
        self.set_property_permitted(id, name, value, false, Some(slot))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{ByteString, Heap, HeapError, Value};
    use crate::execution::MAX_CLASS_NAME;
    const D: usize = 1 + MAX_CLASS_NAME;
    const PAIR: usize = D + D + 1;
    fn key() -> ByteString {
        ByteString::from_bytes(b"x", 8).unwrap()
    }
    #[test]
    fn write_boundaries() {
        for (budget, left) in [
            (D - 1, D - 1),
            (PAIR - 1, D),
            (PAIR + D - 1, D - 1),
            (2 * PAIR - 1, D),
        ] {
            let mut h = Heap::new(4, 4, 64);
            let id = h.class_object(1, &[(key(), Value::Int(3))]).unwrap();
            h.class_work.set(budget);
            assert_eq!(
                h.store_direct_scalar(id, &key(), &Value::Int(5), 0, D),
                Err(HeapError::WorkLimit)
            );
            assert_eq!(h.class_work.get(), left);
            assert!(matches!(
                h.comparison_fields(id).unwrap().1[0].1,
                Value::Int(3)
            ));
        }
    }
    #[test]
    fn exact_read_write() {
        let mut h = Heap::new(4, 4, 64);
        let id = h.class_object(1, &[(key(), Value::Int(3))]).unwrap();
        h.class_work.set(3 * PAIR);
        assert!(h
            .store_direct_scalar(id, &key(), &Value::Int(5), 0, D)
            .unwrap());
        assert!(matches!(
            h.direct_scalar(id, b"x", 0, D),
            Ok(Some(Value::Int(5)))
        ));
        assert_eq!(h.class_work.get(), 0);
    }
    #[test]
    fn miss_is_free() {
        let mut h = Heap::new(4, 4, 64);
        let id = h.class_object(1, &[(key(), Value::Int(3))]).unwrap();
        h.class_work.set(0);
        assert!(h.direct_scalar(id, b"y", 0, D).unwrap().is_none());
        assert!(h.direct_scalar(id, b"x", 1, D).unwrap().is_none());
        assert_eq!(h.class_work.get(), 0);
    }
    #[test]
    fn stale_handle() {
        let mut h = Heap::new(1, 4, 64);
        let id = h.class_object(1, &[(key(), Value::Int(3))]).unwrap();
        h.collect().unwrap();
        let _other = h.class_object(1, &[(key(), Value::Int(5))]).unwrap();
        assert!(matches!(
            h.direct_scalar(id, b"x", 0, D),
            Err(HeapError::Stale)
        ));
    }
}
