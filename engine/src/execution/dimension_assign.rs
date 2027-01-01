//! Simple keyed assignment, separated from read-modify-write and quiet access.
//! Preserve the existing array writeback contract; string mutation is terminal only.
use super::{ArrayKey, ArrayMode, Value, Error, empty_array, array_key, set_array_value, string_offset};

pub(super) struct Context<'a> {
    pub(super) mode: ArrayMode,
    pub(super) limit: usize,
    pub(super) remaining: &'a mut usize,
}
impl Context<'_> {
    #[inline(never)]
    pub(super) fn assign(&mut self, target: &mut Value, parents: &[ArrayKey], key: &Value, mut rhs: Value) -> Result<(), Error> {
        if !parents.is_empty() {
            if let Value::Array(a) = target {
                if let Some(bytes) = a.exclusive_bytes_at_path(parents) {
                    return string_offset::write(bytes, key, &rhs, self.limit, self.remaining);
                }
                // Integer key is allocation-free. Other keys retain the normal
                // typed resolution; no speculative string-key allocation.
                if let Value::Int(n) = key {
                    if a.try_replace_scalar_path(parents, &ArrayKey::int(*n), &mut rhs) { return Ok(()); }
                }
            }
        }
        self.assign_rebuild(target, parents, key, rhs)
    }
    // Only the value-producing instruction needs a result snapshot. Determine
    // the terminal kind before mutation, without retaining a borrow or sharing
    // any parent. A string offset yields a one-byte string, never the raw RHS.
    pub(super) fn assign_optional_result(&mut self,target:&mut Value,parents:&[ArrayKey],key:&Value,rhs:Value,wanted:bool)->Result<Option<Value>,Error>{
        let result=if wanted {
            let mut terminal=Some(&*target);
            for p in parents {
                terminal=match terminal {Some(Value::Array(a))=>a.get(p),_=>None};
            }
            Some(if matches!(terminal,Some(Value::Bytes(_))) {
                let byte=string_offset::rhs_byte(&rhs)?;
                Value::Bytes(super::ByteString::from_bytes(&[byte],self.limit)?)
            } else {rhs.share()})
        } else {None};
        self.assign(target,parents,key,rhs)?;
        Ok(result)
    }
    fn assign_rebuild(&mut self, target: &mut Value, parents: &[ArrayKey], key: &Value, rhs: Value) -> Result<(), Error> {
        if let Some((first,rest))=parents.split_first() {
            match target {
                Value::Array(a) => {
                    let mut child=match a.get(first) {
                        Some(v @ (Value::Array(_) | Value::Bytes(_))) => v.share(),
                        None | Some(Value::Null | Value::Bool(false)) => Value::Array(empty_array(self.mode)),
                        _ => return Err(Error::UnsupportedOperands),
                    };
                    self.assign_rebuild(&mut child,rest,key,rhs)?;
                    a.set(first.clone(),child).map_err(|(e,_)|Error::Data(e))?;
                    Ok(())
                },
                Value::Null | Value::Undefined | Value::Bool(false) => {
                    let mut next=Value::Array(empty_array(self.mode));
                    self.assign_rebuild(&mut next,parents,key,rhs)?;
                    *target=next;
                    Ok(())
                },
                _ => Err(Error::UnsupportedOperands),
            }
        } else if let Value::Bytes(s)=target {
            string_offset::write(s,key,&rhs,self.limit,self.remaining)
        } else {
            let key = array_key(key)?;
            if let Value::Array(array) = target {
                return array.set(key, rhs).map(|_| ()).map_err(|(error, _)| Error::Data(error));
            }
            set_array_value(target, &[], Some(key), rhs, self.mode)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ByteString, PhpArray};

    fn nested(mode: ArrayMode) -> Value {
        let mut root = empty_array(mode);
        let mut child = empty_array(mode);
        child.set(ArrayKey::int(0), Value::Bytes(ByteString::from_bytes(b"abcd", 16).unwrap())).unwrap();
        root.set(ArrayKey::int(0), Value::Array(child)).unwrap();
        Value::Array(root)
    }
    fn bytes(v: &Value) -> &[u8] {
        let Value::Array(a) = v else { panic!("array expected") };
        let Some(Value::Array(b)) = a.get(&ArrayKey::int(0)) else { panic!("child expected") };
        let Some(Value::Bytes(s)) = b.get(&ArrayKey::int(0)) else { panic!("bytes expected") };
        s.as_bytes()
    }
    #[test]
    fn exclusive_nested_budget_is_one_store() {
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let mut v = nested(mode);
            let mut remaining = 1;
            let path = [ArrayKey::int(0), ArrayKey::int(0)];
            Context { mode, limit: 16, remaining: &mut remaining }.assign(&mut v, &path, &Value::Int(1), Value::Int(7)).unwrap();
            assert_eq!(bytes(&v), b"a7cd");
            assert_eq!(remaining, 0);
        }
    }
    #[test]
    fn shared_ancestor_keeps_copy_budget_and_original() {
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let mut v = nested(mode);
            let original = v.share();
            let path = [ArrayKey::int(0), ArrayKey::int(0)];
            let mut remaining = 1;
            assert_eq!(Context { mode, limit: 16, remaining: &mut remaining }.assign(&mut v, &path, &Value::Int(1), Value::Int(7)), Err(Error::ResourceLimit));
            assert_eq!(bytes(&v), b"abcd");
            assert_eq!(bytes(&original), b"abcd");
            remaining = 5;
            Context { mode, limit: 16, remaining: &mut remaining }.assign(&mut v, &path, &Value::Int(1), Value::Int(7)).unwrap();
            assert_eq!(bytes(&v), b"a7cd");
            assert_eq!(bytes(&original), b"abcd");
            assert_eq!(remaining, 0);
        }
    }
    #[test]
    fn shared_segment_even_with_exclusive_directory() {
        let mut a = PhpArray::new_segmented(512);
        a.append(Value::Bytes(ByteString::from_bytes(b"abcd", 16).unwrap())).unwrap();
        for _ in 1..257 { a.append(Value::Int(0)).unwrap(); }
        let original = a.share();
        a.set(ArrayKey::int(256), Value::Int(1)).unwrap();
        assert!(!a.shares_storage(&original));
        assert_eq!(a.shared_segments(&original), Some(1));
        let mut v = Value::Array(a);
        let mut remaining = 1;
        let path = [ArrayKey::int(0)];
        assert_eq!(Context { mode: ArrayMode::Segmented, limit: 16, remaining: &mut remaining }.assign(&mut v, &path, &Value::Int(1), Value::Int(7)), Err(Error::ResourceLimit));
        remaining = 5;
        Context { mode: ArrayMode::Segmented, limit: 16, remaining: &mut remaining }.assign(&mut v, &path, &Value::Int(1), Value::Int(7)).unwrap();
        assert!(matches!(original.get(&ArrayKey::int(0)), Some(Value::Bytes(s)) if s.as_bytes()==b"abcd"));
        assert!(matches!(&v, Value::Array(a) if matches!(a.get(&ArrayKey::int(0)), Some(Value::Bytes(s)) if s.as_bytes()==b"a7cd")));
        assert_eq!(remaining, 0);
    }
}
