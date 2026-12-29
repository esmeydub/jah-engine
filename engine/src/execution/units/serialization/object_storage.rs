//! Native payload for SplObjectStorage, shared by serialization and hydration.
use super::*;

pub(super) fn encode(request: &mut Request, id: ObjectId) -> R<PhpArray> {
    let map = request.object_maps.get(&id).ok_or("uninitialized object storage")?;
    let mut items: Vec<_> = map.values().collect();
    items.sort_unstable_by_key(|(_, _, order)| *order);
    let mut pairs = request.array();
    for (key, value, _) in items {
        pairs.append(key.share()).map_err(|_| "object storage payload limit")?;
        pairs.append(value.share()).map_err(|_| "object storage payload limit")?;
    }
    let mut payload = request.array();
    payload.append(V::Array(pairs)).map_err(|_| "object storage payload")?;
    payload.append(V::Array(request.raw_object_array(id)?)).map_err(|_| "object storage payload")?;
    Ok(payload)
}

impl Request {
    pub(super) fn hydrate_object_storage(&mut self, id: ObjectId, payload: PhpArray) -> R<()> {
        let (Some(V::Array(pairs)), Some(V::Array(properties))) =
            (payload.get(&Key::int(0)), payload.get(&Key::int(1)))
        else {
            return self.native_exception("UnexpectedValueException", "Incomplete or ill-typed serialization data".into());
        };
        if pairs.len() % 2 != 0 {
            return self.native_exception("UnexpectedValueException", "Incomplete or ill-typed serialization data".into());
        }
        let mut map = Map::new();
        for index in (0..pairs.len()).step_by(2) {
            let key = pairs.get(&Key::int(index as i64));
            let value = pairs.get(&Key::int((index + 1) as i64));
            let (Some(key), Some(value)) = (key, value) else {
                return self.native_exception("UnexpectedValueException", "Incomplete or ill-typed serialization data".into());
            };
            let V::Object(key) = self.heap.dereference(key).map_err(|_| "object storage key")? else {
                return self.native_exception("UnexpectedValueException", "Non-object key".into());
            };
            let order = map.get(key).map_or(index, |entry: &(V, V, usize)| entry.2);
            map.insert(*key, (V::Object(*key), value.share(), order));
        }
        for index in 0..properties.len() {
            let (key, value) = properties.entry(index).ok_or("object storage property")?;
            let raw = key.as_bytes().ok_or("object storage property name")?;
            let name = ByteString::from_bytes(raw, OUTPUT_LIMIT).map_err(|_| "object storage property name")?;
            if let V::Reference(cell) = value {
                self.heap.bind_property(id, &name, *cell).map_err(|_| "object storage property alias")?;
            } else {
                self.heap.set_property(id, &name, value).map_err(|_| "object storage property value")?;
            }
        }
        self.object_maps.insert(id, map);
        Ok(())
    }
}
