//! An ordered set of Iterator objects traversed together. The request retains
//! child iterators only while their MultipleIterator owner remains live.
use super::*;

const NEED_ALL: i64 = 1;
const KEYS_ASSOC: i64 = 2;

pub(super) fn flag(class: &str, name: &str) -> Option<i64> {
    if !class.eq_ignore_ascii_case("MultipleIterator") {
        return None;
    }
    match name {
        "MIT_NEED_ANY" | "MIT_KEYS_NUMERIC" => Some(0),
        "MIT_NEED_ALL" => Some(NEED_ALL),
        "MIT_KEYS_ASSOC" => Some(KEYS_ASSOC),
        _ => None,
    }
}

pub(super) struct State {
    flags: i64,
    children: Vec<(V, V)>,
}

impl State {
    pub(super) fn iterators(&self) -> impl Iterator<Item = &V> {
        self.children.iter().map(|(iterator, _)| iterator)
    }
}

impl Request {
    pub(super) fn construct_multiple_iterator(
        &mut self, id: ObjectId, arguments: call_arguments::Arguments,
    ) -> R<()> {
        let mut flags = arguments.values.first().map(V::share);
        if arguments.values.len() + arguments.named.len() > 1 {
            return self.native_exception("ArgumentCountError", "MultipleIterator::__construct() expects at most 1 argument".into());
        }
        if let Some((name, value)) = arguments.named.into_iter().next() {
            if name != "flags" {
                return self.raise_error(format!("Unknown named parameter ${name}"));
            }
            flags = Some(value);
        }
        let flags = flags.unwrap_or(V::Int(NEED_ALL));
        let V::Int(flags) = flags else {
            return self.native_exception("TypeError", "MultipleIterator::__construct(): Argument #1 ($flags) must be of type int".into());
        };
        self.multiple_iterators.insert(id, State { flags, children: Vec::new() });
        Ok(())
    }

    pub(super) fn multiple_iterator_call(
        &mut self, caller: &Frame, owner: ObjectId, name: &str, arguments: Vec<V>,
    ) -> R<V> {
        let method = name.to_ascii_lowercase();
        let state = self.multiple_iterators.get_mut(&owner).ok_or("uninitialized MultipleIterator")?;
        match method.as_str() {
            "getflags" => return Ok(V::Int(state.flags)),
            "setflags" => {
                let Some(V::Int(flags)) = arguments.first() else {
                    return self.native_exception("TypeError", "MultipleIterator::setFlags(): Argument #1 ($flags) must be of type int".into());
                };
                state.flags = *flags;
                return Ok(V::Null);
            }
            "countiterators" => return Ok(V::Int(state.children.len() as i64)),
            "attachiterator" | "detachiterator" | "containsiterator" => {
                return self.manage_multiple_iterator(owner, &method, &arguments);
            }
            "valid" | "current" | "key" | "next" | "rewind" => {}
            _ => return self.raise_error(format!("Call to undefined method MultipleIterator::{name}()")),
        }
        let flags = state.flags;
        let children: Vec<_> = state.children.iter().map(|(child, label)| (child.share(), label.share())).collect();
        if !self.active_multiple_iterators.insert(owner) {
            return self.native_exception("RuntimeException", "MultipleIterator traversal is recursive".into());
        }
        let result = self.traverse_multiple_iterator(caller, &children, flags, &method);
        self.active_multiple_iterators.remove(&owner);
        result
    }

    fn manage_multiple_iterator(&mut self, owner: ObjectId, method: &str, arguments: &[V]) -> R<V> {
        let child = arguments.first().ok_or("missing Iterator argument")?;
        let class = self.object_class(child).unwrap_or_default();
        if !matches!(child, V::Object(_)) || !self.is_a(&class, "Iterator") {
            let actual = self.value_type(child)?;
            return self.native_exception("TypeError", format!("MultipleIterator::{method}(): Argument #1 ($iterator) must be of type Iterator, {actual} given"));
        }
        let state = self.multiple_iterators.get_mut(&owner).ok_or("uninitialized MultipleIterator")?;
        let position = state.children.iter().position(|(current, _)| {
            matches!((current, child), (V::Object(left), V::Object(right)) if left == right)
        });
        match method {
            "containsiterator" => Ok(V::Bool(position.is_some())),
            "detachiterator" => {
                if let Some(index) = position { state.children.remove(index); }
                Ok(V::Null)
            }
            _ => {
                let label = arguments.get(1).map_or(V::Null, V::share);
                if !matches!(label, V::Null | V::Int(_) | V::Bytes(_)) {
                    let actual = self.value_type(&label)?;
                    return self.native_exception("TypeError", format!("MultipleIterator::attachIterator(): Argument #2 ($info) must be of type string|int|null, {actual} given"));
                }
                if !matches!(label, V::Null) && state.children.iter().any(|(_, key)| {
                        matches!(expr::binary("===", key, &label), Ok(V::Bool(true)))
                    }) {
                    return self.native_exception("InvalidArgumentException", "Key duplication error".into());
                }
                if let Some(index) = position {
                    state.children[index].1 = label;
                } else {
                    if state.children.len() >= 1024 { return Err("MultipleIterator child limit".into()); }
                    state.children.push((child.share(), label));
                }
                Ok(V::Null)
            }
        }
    }

    fn traverse_multiple_iterator(
        &mut self, caller: &Frame, children: &[(V, V)], flags: i64, method: &str,
    ) -> R<V> {
        if children.is_empty() {
            return match method {
                "valid" => Ok(V::Bool(false)),
                "current" | "key" => self.native_exception("RuntimeException", format!("Called {method}() on an invalid iterator")),
                _ => Ok(V::Null),
            };
        }
        let all = flags & NEED_ALL != 0;
        let mut entries = self.array();
        for (iterator, label) in children {
            self.work = self.work.checked_sub(1).ok_or("MultipleIterator work limit")?;
            if matches!(method, "rewind" | "next") {
                self.dispatch(caller, iterator, method, vec![])?;
                continue;
            }
            let valid = yes(&self.dispatch(caller, iterator, "valid", vec![])?)?;
            if method == "valid" {
                if valid != all { return Ok(V::Bool(valid)); }
                continue;
            }
            let item = if valid {
                self.dispatch(caller, iterator, method, vec![])?
            } else if all {
                return self.native_exception("RuntimeException", format!("Called {method}() with non valid sub iterator"));
            } else {
                V::Null
            };
            if flags & KEYS_ASSOC != 0 {
                if matches!(label, V::Null) {
                    return self.native_exception("InvalidArgumentException", "Sub-Iterator is associated with NULL".into());
                }
                let key = self.array_key(caller, label)?;
                entries.set(key, item).map_err(|_| "MultipleIterator result limit")?;
            } else {
                entries.append(item).map_err(|_| "MultipleIterator result limit")?;
            }
        }
        match method {
            "valid" => Ok(V::Bool(all)),
            "current" | "key" => Ok(V::Array(entries)),
            _ => Ok(V::Null),
        }
    }
}
