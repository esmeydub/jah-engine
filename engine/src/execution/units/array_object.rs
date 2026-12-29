//! Native ArrayObject storage and the ArrayAccess/IteratorAggregate contracts.
use super::*;

pub(super) struct Storage {
    pub(super) value: V,
    flags: i64,
}

impl Request {
    pub(super) fn init_array_object(&mut self, id: ObjectId, args: &[V]) -> R<()> {
        let value = args
            .first()
            .map_or_else(|| V::Array(self.array()), V::share);
        if !matches!(value, V::Array(_) | V::Object(_)) {
            return self.native_exception(
                "TypeError",
                "ArrayObject::__construct(): Argument #1 ($array) must be of type array|object"
                    .into(),
            );
        }
        let flags = match args.get(1) {
            Some(V::Int(value)) => *value,
            None => 0,
            _ => return Err("ArrayObject flags must be int".into()),
        };
        self.array_objects.insert(id, Storage { value, flags });
        Ok(())
    }

    pub(super) fn array_object_call(
        &mut self,
        id: ObjectId,
        method: &str,
        args: &[V],
        frame: &Frame,
        line: Option<u32>,
    ) -> Option<R<V>> {
        if !self.array_objects.contains_key(&id) {
            return None;
        }
        let operation = method.to_ascii_lowercase();
        match operation.as_str() {
            "count" | "offsetget" | "offsetset" | "offsetexists" | "offsetunset"
            | "getarraycopy" | "getiterator" | "getflags" | "setflags" | "exchangearray"
            | "__construct" => Some(self.array_object_operation(id, &operation, args, frame, line)),
            _ => None,
        }
    }

    fn array_object_operation(
        &mut self,
        id: ObjectId,
        operation: &str,
        args: &[V],
        frame: &Frame,
        line: Option<u32>,
    ) -> R<V> {
        if operation == "__construct" {
            self.init_array_object(id, args)?;
            return Ok(V::Null);
        }
        let storage = self.array_objects.get(&id).ok_or("ArrayObject storage")?;
        let value = storage.value.share();
        if operation == "getflags" {
            return Ok(V::Int(storage.flags));
        }
        if operation == "setflags" {
            let Some(V::Int(flags)) = args.first() else {
                return Err("ArrayObject flags must be int".into());
            };
            self.array_objects
                .get_mut(&id)
                .ok_or("ArrayObject storage")?
                .flags = *flags;
            return Ok(V::Null);
        }
        let mut array = match &value {
            V::Array(array) => array.share(),
            V::Object(object) => self.raw_object_array(*object)?,
            _ => return Err("ArrayObject storage value".into()),
        };
        match operation {
            "count" => Ok(V::Int(array.len() as i64)),
            "getarraycopy" => Ok(V::Array(array)),
            "getiterator" => self.new_object("ArrayIterator", vec![V::Array(array)]),
            "exchangearray" => {
                let new = args.first().ok_or("ArrayObject array")?;
                if !matches!(new, V::Array(_) | V::Object(_)) {
                    return Err("ArrayObject exchange requires array or object".into());
                }
                self.array_objects
                    .get_mut(&id)
                    .ok_or("ArrayObject storage")?
                    .value = new.share();
                Ok(V::Array(array))
            }
            _ => {
                let offset = args.first().ok_or("missing ArrayObject offset")?;
                let key = if matches!(offset, V::Null) && operation == "offsetset" {
                    None
                } else {
                    Some(key(offset)?)
                };
                let previous = key.as_ref().and_then(|key| array.get(key));
                match operation {
                    "offsetexists" => Ok(V::Bool(
                        previous.is_some_and(|v| !matches!(v, V::Null | V::Undefined)),
                    )),
                    "offsetget" => match previous {
                        Some(v) => self.dynamic_return(v.share()),
                        None => {
                            let display = match key.as_ref().and_then(Key::as_int) {
                                Some(n) => n.to_string(),
                                None => format!("\"{}\"", string(offset)?),
                            };
                            self.unit_warning(
                                frame,
                                line,
                                &format!("Undefined array key {display}"),
                            )?;
                            Ok(V::Null)
                        }
                    },
                    "offsetset" => {
                        let new_value = args.get(1).ok_or("missing ArrayObject value")?;
                        if let V::Object(object) = value {
                            let name = string(offset)?;
                            self.heap
                                .set_property(object, &bytes(&name)?, new_value)
                                .map_err(|_| "ArrayObject property")?;
                        } else {
                            if let Some(key) = key {
                                array
                                    .set(key, new_value.share())
                                    .map_err(|_| "ArrayObject write")?;
                            } else {
                                array
                                    .append(new_value.share())
                                    .map_err(|_| "ArrayObject append")?;
                            }
                            self.array_objects
                                .get_mut(&id)
                                .ok_or("ArrayObject storage")?
                                .value = V::Array(array);
                        }
                        Ok(V::Null)
                    }
                    "offsetunset" => {
                        if let V::Object(object) = value {
                            let name = string(offset)?;
                            self.heap
                                .unset_property(object, name.as_bytes())
                                .map_err(|_| "ArrayObject unset")?;
                        } else if let Some(key) = key {
                            array.remove(&key).map_err(|_| "ArrayObject unset")?;
                            self.array_objects
                                .get_mut(&id)
                                .ok_or("ArrayObject storage")?
                                .value = V::Array(array);
                        }
                        Ok(V::Null)
                    }
                    _ => Err("unsupported ArrayObject method".into()),
                }
            }
        }
    }

}
