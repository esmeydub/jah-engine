//! Ordered PHP array subset; identity edges are non-owning handles. Packed positions or ordered hash-indexed entries.
use crate::{DataError, Value};
use crate::memory::reserve;
use crate::segments::Segments;
use crate::lifecycle::table_links::TableElementLink;
use std::{collections::HashMap, rc::Rc};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key { Int(i64), Bytes(Rc<[u8]>) }
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArrayKey(Key);
impl ArrayKey {
    // Object iteration preserves numeric property names as strings.
    pub(crate) fn property(bytes:&[u8])->Self{Self(Key::Bytes(Rc::from(bytes)))}
    pub fn int(n: i64) -> Self { Self(Key::Int(n)) }
    /// Normalize canonical signed decimal keys within the i64 range, including binary keys.
    pub fn bytes(b: &[u8]) -> Self {
        if let Ok(s) = std::str::from_utf8(b) {
            if let Ok(n) = s.parse::<i64>() {
                if b == b"0" || (b.first().is_some_and(|x| matches!(*x, b'1'..=b'9'))) || (b.first() == Some(&b'-') && b.get(1).is_some_and(|x| matches!(*x, b'1'..=b'9'))) { return Self::int(n); }
            }
        }
        Self(Key::Bytes(Rc::from(b)))
    }
    pub fn as_int(&self) -> Option<i64> { match &self.0 { Key::Int(n) => Some(*n), _ => None } }
    pub fn as_bytes(&self) -> Option<&[u8]> { match &self.0 { Key::Bytes(b) => Some(b), _ => None } }
}

#[derive(Debug)]
struct Mixed { entries: Vec<(ArrayKey, Value)>, index: HashMap<ArrayKey, usize> }
impl Mixed {
    fn with_capacity(n: usize) -> Result<Self, DataError> {
        let mut entries = Vec::new();
        let mut index = HashMap::new();
        entries.try_reserve_exact(n).map_err(|_| DataError::AllocationFailed)?;
        index.try_reserve(n).map_err(|_| DataError::AllocationFailed)?;
        Ok(Self { entries, index })
    }
    fn add_reserved(&mut self, key: ArrayKey, value: Value) {
        self.index.insert(key.clone(), self.entries.len());
        self.entries.push((key, value));
    }
}
#[derive(Debug)]
enum Repr { Packed(Vec<Value>), Segmented(Segments), Mixed(Mixed) }
#[derive(Debug)]
struct Storage { repr: Repr, next: Option<i64>, limit: usize, depth: usize, edges: usize, links: Option<Box<HashMap<ArrayKey, TableElementLink>>> }
// A read-only identity of a logical table, not of a physical segment. The
// borrow prevents reuse of the allocation during the snapshot. No address is
// exposed, stored in the heap, or dereferenced through a raw pointer.
pub(crate) struct TableIdentity<'a>(&'a Storage);
impl PartialEq for TableIdentity<'_> {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self.0, other.0) }
}
impl Eq for TableIdentity<'_> {}
impl std::hash::Hash for TableIdentity<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { std::ptr::hash(self.0, state); }
}
/// Bound physical array nesting independently of cycles through heap handles.
pub const MAX_ARRAY_DEPTH: usize = 32;
fn value_depth(v: &Value) -> usize { if let Value::Array(a)=v { a.inner.depth } else { 0 } }
fn plain_scalar(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Bytes(_))
}
fn has_edges(v: &Value) -> bool { match v { Value::Object(_) | Value::Reference(_) => true, Value::Array(a) => a.has_identity_edges(), _ => false } }
impl Storage {
    fn len(&self) -> usize { match &self.repr { Repr::Packed(v) => v.len(), Repr::Segmented(v) => v.len(), Repr::Mixed(m) => m.entries.len() } }
    fn get(&self, key: &ArrayKey) -> Option<&Value> {
        match &self.repr {
            Repr::Packed(v) => v.get(usize::try_from(key.as_int()?).ok()?),
            Repr::Segmented(v) => v.get(usize::try_from(key.as_int()?).ok()?),
            Repr::Mixed(m) => m.entries.get(*m.index.get(key)?).map(|(_, v)| v),
        }
    }
    fn copy_links(&self) -> Result<Option<Box<HashMap<ArrayKey, TableElementLink>>>, DataError> {
        let Some(links) = &self.links else { return Ok(None); };
        let mut copy = HashMap::new();
        copy.try_reserve(links.len()).map_err(|_| DataError::AllocationFailed)?;
        for (key, link) in links.iter() { let _ = copy.insert(key.clone(), link.try_duplicate()?); }
        Ok(Some(Box::new(copy)))
    }
    fn forget_link(&mut self, key: &ArrayKey) {
        if let Some(links) = &mut self.links {
            let _ = links.remove(key);
            if links.is_empty() { self.links = None; }
        }
    }
    fn set_linked(&mut self, key: ArrayKey, link: TableElementLink) -> Result<Option<Value>, DataError> {
        // Keep the existing ledger alive until set succeeds. There is no
        // fallible reservation between committing the slot and its token.
        let mut links = self.links.take().unwrap_or_default();
        if !links.contains_key(&key) && links.try_reserve(1).is_err() {
            if !links.is_empty() { self.links = Some(links); }
            return Err(DataError::AllocationFailed);
        }
        let result = self.set::<false>(key.clone(), Value::Reference(link.id()));
        match result {
            Ok(old) => { let _ = links.insert(key, link); self.links = Some(links); Ok(old) },
            Err((error, _)) => { if !links.is_empty() { self.links = Some(links); } Err(error) },
        }
    }
    fn try_share_contents(&self) -> Result<Self, DataError> {
        let repr = match &self.repr {
            Repr::Packed(v) => {
                let mut copy = Vec::new();
                copy.try_reserve_exact(v.len()).map_err(|_| DataError::AllocationFailed)?;
                copy.extend(v.iter().map(Value::share));
                Repr::Packed(copy)
            }
            Repr::Segmented(v) => Repr::Segmented(v.share_directory()?),
            Repr::Mixed(m) => {
                let mut copy = Mixed::with_capacity(m.entries.len())?;
                for (k,v) in &m.entries { copy.add_reserved(k.clone(), v.share()); }
                Repr::Mixed(copy)
            }
        };
        Ok(Self { repr, next: self.next, limit: self.limit, depth: self.depth, edges: self.edges, links: self.copy_links()? })
    }
    fn promote(&mut self, additional: usize) -> Result<(), DataError> {
        if let Repr::Packed(v) = &mut self.repr {
            let capacity = v.len().checked_add(additional).ok_or(DataError::SizeOverflow)?;
            let mut m = Mixed::with_capacity(capacity)?;
            // All fallible reservations completed before moving the old values.
            for (i, value) in std::mem::take(v).into_iter().enumerate() { m.add_reserved(ArrayKey::int(i as i64), value); }
            self.repr = Repr::Mixed(m);
        } else if let Repr::Segmented(v) = &self.repr {
            let capacity = v.len().checked_add(additional).ok_or(DataError::SizeOverflow)?;
            let mut m = Mixed::with_capacity(capacity)?;
            for i in 0..v.len() { m.add_reserved(ArrayKey::int(i as i64), v.get(i).expect("segment invariant").share()); }
            self.repr = Repr::Mixed(m);
        }
        Ok(())
    }
    fn update_next(&mut self, key: &ArrayKey) {
        if let Some(n) = key.as_int() {
            if self.next.map_or(true, |next| n >= next) { self.next = Some(n.saturating_add(1)); }
        }
    }
    fn set<const NEW_KEY: bool>(&mut self, key: ArrayKey, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        let depth = value_depth(&value) + 1;
        if depth > MAX_ARRAY_DEPTH { return Err((DataError::LimitExceeded,value)); }
        let edge = has_edges(&value) as usize;
        let linked_key = if NEW_KEY { None } else { self.links.as_ref().map(|_| key.clone()) };
        let old = self.set_inner::<NEW_KEY>(key,value)?;
        if let Some(key) = linked_key { self.forget_link(&key); }
        // Depth is a conservative high-water mark; edge count is exact per direct entry.
        self.depth = self.depth.max(depth);
        self.edges = self.edges - old.as_ref().is_some_and(has_edges) as usize + edge;
        Ok(old)
    }
    fn set_inner<const NEW_KEY: bool>(&mut self, key: ArrayKey, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        if let Repr::Packed(v) = &mut self.repr {
            if let Some(i) = key.as_int().and_then(|n| usize::try_from(n).ok()) {
                if !NEW_KEY {
                    if let Some(slot) = v.get_mut(i) { return Ok(Some(std::mem::replace(slot, value))); }
                }
                if i == v.len() {
                    if let Err(e) = reserve(v, 1, self.limit) { return Err((e, value)); }
                    v.push(value); self.update_next(&key); return Ok(None);
                }
            }
            if v.len() >= self.limit { return Err((DataError::LimitExceeded, value)); }
            if let Err(e) = self.promote(1) { return Err((e, value)); }
        }
        if let Repr::Segmented(v) = &mut self.repr {
            if let Some(i) = key.as_int().and_then(|n| usize::try_from(n).ok()) {
                if !NEW_KEY && i < v.len() { return v.replace(i,value); }
                if i == v.len() { v.push(value,self.limit)?; self.update_next(&key); return Ok(None); }
            }
            if v.len() >= self.limit { return Err((DataError::LimitExceeded,value)); }
            if let Err(e) = self.promote(1) { return Err((e,value)); }
        }
        if let Repr::Mixed(m) = &mut self.repr {
            if !NEW_KEY {
                if let Some(&i) = m.index.get(&key) { return Ok(Some(std::mem::replace(&mut m.entries[i].1, value))); }
            }
            if let Err(e) = reserve(&mut m.entries, 1, self.limit) { return Err((e, value)); }
            if m.index.try_reserve(1).is_err() { return Err((DataError::AllocationFailed, value)); }
            m.add_reserved(key.clone(), value);
            self.update_next(&key);
            return Ok(None);
        }
        unreachable!("packed or mixed")
    }
    fn remove(&mut self, key: &ArrayKey) -> Result<Option<Value>, DataError> {
        let old = self.remove_inner(key)?;
        self.edges -= old.as_ref().is_some_and(has_edges) as usize;
        if old.is_some() { self.forget_link(key); }
        Ok(old)
    }
    fn remove_inner(&mut self, key: &ArrayKey) -> Result<Option<Value>, DataError> {
        if let Repr::Packed(v) = &mut self.repr {
            let Some(i) = key.as_int().and_then(|n| usize::try_from(n).ok()) else { return Ok(None) };
            if i >= v.len() { return Ok(None); }
            if i == v.len()-1 { return Ok(v.pop()); }
            self.promote(0)?;
        }
        if let Repr::Segmented(v) = &mut self.repr {
            let Some(i) = key.as_int().and_then(|n| usize::try_from(n).ok()) else { return Ok(None) };
            if i >= v.len() { return Ok(None); }
            if i == v.len()-1 { return v.pop(); }
            self.promote(0)?;
        }
        if let Repr::Mixed(m) = &mut self.repr {
            let Some(i) = m.index.remove(key) else { return Ok(None) };
            let (_, value) = m.entries.remove(i);
            for (offset, (k,_)) in m.entries[i..].iter().enumerate() {
                *m.index.get_mut(k).expect("index invariant") = i + offset;
            }
            return Ok(Some(value));
        }
        unreachable!("packed or mixed")
    }
}

#[derive(Debug)]
// PHP's internal cursor belongs to this logical value. Moving it never
// clones the table, and a by-value copy inherits an independent position.
// len() denotes an invalid cursor until another element is appended.
pub struct PhpArray { position: usize, inner: Rc<Storage> }
impl PhpArray {
    pub fn new(limit: usize) -> Self { Self { position: 0, inner: Rc::new(Storage { repr: Repr::Packed(Vec::new()), next: None, limit, depth: 1, edges: 0, links: None }) } }
    /// Experimental explicit representation; ordinary arrays retain the contiguous default.
    pub fn new_segmented(limit: usize) -> Self { Self { position: 0, inner: Rc::new(Storage { repr: Repr::Segmented(Segments::new()), next: None, limit, depth: 1, edges: 0, links: None }) } }
    /// Build a fresh packed table of integers with no identity edges.
    pub(crate) fn from_packed_integers(
        integers: impl ExactSizeIterator<Item = i64>, limit: usize, segmented: bool,
    ) -> Result<Self, DataError> {
        let count = integers.len();
        if count > limit { return Err(DataError::LimitExceeded); }
        let next = if count == 0 {
            None
        } else {
            Some(i64::try_from(count).map_err(|_| DataError::SizeOverflow)?)
        };
        let repr = if segmented {
            let mut values = Segments::new();
            for integer in integers { values.push(Value::Int(integer), limit).map_err(|(error, _)| error)?; }
            Repr::Segmented(values)
        } else {
            let mut values = Vec::new();
            values.try_reserve_exact(count).map_err(|_| DataError::AllocationFailed)?;
            values.extend(integers.map(Value::Int));
            Repr::Packed(values)
        };
        Ok(Self { position: 0, inner: Rc::new(Storage { repr, next, limit, depth: 1, edges: 0, links: None }) })
    }
    /// Explicit preparation for known localized writes to shared versions.
    /// Mixed arrays are not eligible. Logical order, next key and identity edges are preserved.
    /// Returns true only when the representation changed. No implicit policy or predictor.
    pub fn prepare_segmented(&mut self) -> Result<bool, DataError> {
        let Repr::Packed(values) = &self.inner.repr else { return Ok(false) };
        let mut blocks = Segments::new();
        for value in values {
            blocks.push(value.share(), self.inner.limit).map_err(|(error, _)| error)?;
        }
        let next = Storage { repr: Repr::Segmented(blocks), next: self.inner.next, limit: self.inner.limit, depth: self.inner.depth, edges: self.inner.edges, links: self.inner.copy_links()? };
        self.inner = Rc::new(next);
        Ok(true)
    }
    /// Restore dense contiguous storage explicitly; mixed arrays are not eligible.
    pub fn prepare_contiguous(&mut self) -> Result<bool, DataError> {
        let Repr::Segmented(blocks) = &self.inner.repr else { return Ok(false) };
        let mut values = Vec::new();
        values.try_reserve_exact(blocks.len()).map_err(|_| DataError::AllocationFailed)?;
        for i in 0..blocks.len() { values.push(blocks.get(i).expect("segment invariant").share()); }
        let next = Storage { repr: Repr::Packed(values), next: self.inner.next, limit: self.inner.limit, depth: self.inner.depth, edges: self.inner.edges, links: self.inner.copy_links()? };
        self.inner = Rc::new(next);
        Ok(true)
    }
    pub fn segment_count(&self) -> Option<usize> { match &self.inner.repr { Repr::Segmented(v) => Some(v.block_count()), _ => None } }
    /// Counts physically shared blocks at matching positions, not bytes copied or allocated.
    pub fn shared_segments(&self, other: &Self) -> Option<usize> { match (&self.inner.repr,&other.inner.repr) { (Repr::Segmented(a),Repr::Segmented(b)) => Some(a.shared_blocks(b)), _ => None } }
    pub fn len(&self) -> usize { self.inner.len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn has_identity_edges(&self) -> bool { self.inner.edges != 0 }
    pub fn is_packed(&self) -> bool { matches!(&self.inner.repr, Repr::Packed(_) | Repr::Segmented(_)) }
    pub fn share(&self) -> Self { Self { position: self.position, inner: Rc::clone(&self.inner) } }
    pub fn shares_storage(&self, other: &Self) -> bool { Rc::ptr_eq(&self.inner, &other.inner) }
    pub(crate) fn table_identity(&self) -> TableIdentity<'_> { TableIdentity(self.inner.as_ref()) }
    /// A distinct top-level table; segmented blocks and child values remain shared.
    pub(crate) fn duplicate_table(&self) -> Result<Self, DataError> {
        Ok(Self { position: self.position, inner: Rc::new(self.inner.try_share_contents()?) })
    }
    // Explicit registered-COW API only; no new checks on ordinary array writes.
    pub(crate) fn unique_table(&self) -> bool { Rc::strong_count(&self.inner) == 1 }
    pub(crate) fn registered_element(&self, key: &ArrayKey) -> Option<crate::ReferenceId> {
        self.inner.links.as_ref()?.get(key).map(TableElementLink::id)
    }
    pub(crate) fn registered_link_layout(&self) -> (usize, usize) {
        self.inner.links.as_ref().map_or((0, 0), |m| (m.len(), m.capacity()))
    }
    pub(crate) fn has_append_history(&self) -> bool { self.inner.next.is_some() }

    pub fn get(&self, key: &ArrayKey) -> Option<&Value> { self.inner.get(key) }
    pub(crate) fn cursor(&self) -> usize { self.position }
    pub(crate) fn seek(&mut self, position: usize) { self.position = position.min(self.len()); }
    pub(crate) fn value_at(&self, position: usize) -> Option<&Value> {
        match &self.inner.repr { Repr::Packed(v) => v.get(position), Repr::Segmented(v) => v.get(position), Repr::Mixed(m) => m.entries.get(position).map(|(_,v)|v) }
    }
    /// Ordered logical iteration, not PHP foreach-by-reference semantics.
    pub fn entry(&self, position: usize) -> Option<(ArrayKey, &Value)> {
        match &self.inner.repr {
            Repr::Packed(v) => Some((ArrayKey::int(i64::try_from(position).ok()?), v.get(position)?)),
            Repr::Segmented(v) => Some((ArrayKey::int(i64::try_from(position).ok()?), v.get(position)?)),
            Repr::Mixed(m) => m.entries.get(position).map(|(k,v)| (k.clone(),v)),
        }
    }
    // Never expose a mutable Value outside this module: changing its kind can
    // invalidate depth/identity-edge metadata of every ancestor.
    fn exclusive_entry_mut(&mut self, key: &ArrayKey) -> Option<&mut Value> {
        let inner = Rc::get_mut(&mut self.inner)?;
        match &mut inner.repr {
            Repr::Packed(v) => v.get_mut(usize::try_from(key.as_int()?).ok()?),
            Repr::Segmented(v) => v.get_exclusive_mut(usize::try_from(key.as_int()?).ok()?),
            Repr::Mixed(m) => m.entries.get_mut(*m.index.get(key)?).map(|(_, v)| v),
        }
    }
    fn exclusive_array_at_path(&mut self, path: &[ArrayKey]) -> Option<&mut PhpArray> {
        let mut current = self;
        for key in path {
            let Value::Array(child) = current.exclusive_entry_mut(key)? else { return None; };
            current = child;
        }
        Some(current)
    }
    /// Only the binary payload is mutable; depth, key history and identity
    /// edges cannot change. The byte buffer still enforces its own COW.
    pub(crate) fn exclusive_bytes_at_path(&mut self, path: &[ArrayKey]) -> Option<&mut crate::ByteString> {
        let (key, parents) = path.split_last()?;
        match self.exclusive_array_at_path(parents)?.exclusive_entry_mut(key)? {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }
    /// Replace existing non-identity scalar with non-identity scalar, only
    /// through exclusive tables/blocks. No structural metadata changes.
    /// On a miss the input value and storage remain untouched.
    pub(crate) fn try_replace_scalar_path(&mut self, parents: &[ArrayKey], key: &ArrayKey, value: &mut Value) -> bool {
        if !plain_scalar(value) { return false; }
        let Some(slot) = self.exclusive_array_at_path(parents).and_then(|a| a.exclusive_entry_mut(key)) else { return false; };
        if !plain_scalar(slot) { return false; }
        *slot = std::mem::replace(value, Value::Undefined);
        true
    }
    /// Scalar removal changes only terminal table metadata (length, order).
    /// Ancestor edge counts and conservative depth remain valid.
    pub(crate) fn try_remove_scalar_path(&mut self, parents: &[ArrayKey], key: &ArrayKey) -> Option<Result<bool, DataError>> {
        let a = self.exclusive_array_at_path(parents)?;
        if !plain_scalar(a.exclusive_entry_mut(key)?) { return None; }
        Some(a.remove(key).map(|v| v.is_some()))
    }
    /// Explicit engine-only registration; raw `set` is a replacement of
    /// storage, not a PHP write through a reference cell.
    pub(crate) fn set_linked(&mut self, key: ArrayKey, link: TableElementLink) -> Result<Option<Value>, DataError> {
        if self.get(&key).is_none() && self.len() >= self.inner.limit { return Err(DataError::LimitExceeded); }
        if let Some(inner) = Rc::get_mut(&mut self.inner) { return inner.set_linked(key, link); }
        let mut next = self.inner.try_share_contents()?;
        let old = next.set_linked(key, link)?;
        self.inner = Rc::new(next);
        Ok(old)
    }
    pub fn set(&mut self, key: ArrayKey, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        // Integer-to-integer replacement of an existing exclusive packed slot
        // changes neither physical depth nor the identity-edge count nor next key.
        // All other cases retain the checked general COW/metadata path.
        if matches!(&value, Value::Int(_)) {
            if let Some(i) = key.as_int().and_then(|n| usize::try_from(n).ok()) {
                if let Some(inner) = Rc::get_mut(&mut self.inner) {
                    if let Repr::Packed(values) = &mut inner.repr {
                        if let Some(slot) = values.get_mut(i) {
                            if matches!(&*slot, Value::Int(_)) {
                                return Ok(Some(std::mem::replace(slot, value)));
                            }
                        }
                    }
                }
            }
        }
        self.set_general(key, value)
    }
    #[inline(never)]
    fn set_general(&mut self, key: ArrayKey, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        if matches!(&value, Value::Undefined) { return Err((DataError::InvalidValue,value)); }
        if self.get(&key).is_none() && self.len() >= self.inner.limit { return Err((DataError::LimitExceeded,value)); }
        self.write_key::<false>(key, value)
    }
    fn write_key<const NEW_KEY: bool>(&mut self, key: ArrayKey, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        if let Some(inner) = Rc::get_mut(&mut self.inner) { return inner.set::<NEW_KEY>(key, value); }
        let mut next = match self.inner.try_share_contents() { Ok(x) => x, Err(e) => return Err((e,value)) };
        let old = next.set::<NEW_KEY>(key, value)?;
        self.inner = Rc::new(next);
        Ok(old)
    }
    pub fn append(&mut self, value: Value) -> Result<i64, (DataError, Value)> {
        let n = self.inner.next.unwrap_or(0);
        let key = ArrayKey::int(n);
        // The cursor is greater than every live integer key until it
        // saturates. Removal never rewinds it, even for the maximum key.
        if n == i64::MAX && self.get(&key).is_some() { return Err((DataError::IndexOccupied, value)); }
        if matches!(value, Value::Undefined) { return Err((DataError::InvalidValue, value)); }
        if self.len() >= self.inner.limit { return Err((DataError::LimitExceeded, value)); }
        self.write_key::<true>(key, value)?;
        Ok(n)
    }
    // Unlike unset, popping the latest integer key may rewind the append cursor.
    pub(crate) fn pop_last(&mut self)->Result<Value,DataError>{
        let Some((key,_))=self.entry(self.len().wrapping_sub(1)) else{return Ok(Value::Null)};
        let value=self.remove(&key)?.ok_or(DataError::InvalidValue)?;
        self.position=0;
        if let Some(i)=key.as_int(){
            let inner=Rc::get_mut(&mut self.inner).ok_or(DataError::InvalidValue)?;
            if inner.next==i.checked_add(1){inner.next=Some(i);}
        }
        Ok(value)
    }
    pub fn remove(&mut self, key: &ArrayKey) -> Result<Option<Value>, DataError> {
        let index = match &self.inner.repr {
            Repr::Mixed(m) => m.index.get(key).copied(),
            _ => key.as_int().and_then(|i| usize::try_from(i).ok()).filter(|&i| i < self.len()),
        };
        let Some(index) = index else { return Ok(None) };
        let old = if let Some(inner) = Rc::get_mut(&mut self.inner) {
            inner.remove(key)?
        } else {
            let mut next = self.inner.try_share_contents()?;
            let old = next.remove(key)?;
            self.inner = Rc::new(next);
            old
        };
        // Entries are dense in logical order, even for mixed keys.
        // Deleting the current entry advances to its former successor.
        if index < self.position { self.position -= 1; }
        Ok(old)
    }
}

#[cfg(test)]
mod exclusive_path_tests {
    use super::*;
    fn tree(segmented: bool) -> PhpArray {
        let mut child = if segmented { PhpArray::new_segmented(8) } else { PhpArray::new(8) };
        child.append(Value::Int(1)).unwrap();
        child.append(Value::Int(2)).unwrap();
        let mut root = PhpArray::new(8);
        root.set(ArrayKey::bytes(b"child"), Value::Array(child)).unwrap();
        root
    }
    #[test]
    fn scalar_edit_keeps_table_order_and_append_history() {
        for segmented in [false, true] {
            let mut a = tree(segmented);
            let path = [ArrayKey::bytes(b"child")];
            let mut v = Value::Bool(true);
            assert!(a.try_replace_scalar_path(&path, &ArrayKey::int(1), &mut v));
            assert!(matches!(v, Value::Undefined));
            assert_eq!(a.try_remove_scalar_path(&path, &ArrayKey::int(1)), Some(Ok(true)));
            assert!(!a.has_identity_edges());
            assert_eq!(a.inner.depth, 2);
            let Some(Value::Array(b)) = a.get(&path[0]) else { panic!("child expected") };
            assert_eq!(b.len(), 1);
            assert!(matches!(b.get(&ArrayKey::int(0)), Some(Value::Int(1))));
            let mut b = b.share();
            assert_eq!(b.append(Value::Int(3)).unwrap(), 2);
        }
    }
    #[test]
    fn fast_path_declines_shared_or_structural_values() {
        let mut a = tree(true);
        let path = [ArrayKey::bytes(b"child")];
        let snapshot = a.share();
        let mut v = Value::Int(7);
        assert!(!a.try_replace_scalar_path(&path, &ArrayKey::int(0), &mut v));
        assert!(matches!(v, Value::Int(7)));
        assert_eq!(a.try_remove_scalar_path(&path, &ArrayKey::int(0)), None);
        assert!(a.shares_storage(&snapshot));
        drop(snapshot);
        let mut v = Value::Array(PhpArray::new(8));
        assert!(!a.try_replace_scalar_path(&path, &ArrayKey::int(0), &mut v));
        assert!(matches!(v, Value::Array(_)));
        assert_eq!(a.try_remove_scalar_path(&[], &path[0]), None);
    }
}
