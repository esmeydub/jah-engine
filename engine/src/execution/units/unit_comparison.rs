//! Loose object comparison follows proxy storage and charges recursive work.
use super::*;
use std::cmp::Ordering;

impl Request {
    pub(super) fn compare_unit_objects(
        &mut self,
        frame: &Frame,
        op: &str,
        left: V,
        right: V,
    ) -> R<V> {
        if matches!(op, "==" | "!=")
            && (matches!(&left, V::Bool(_)) || matches!(&right, V::Bool(_)))
            && (matches!(&left, V::Object(id) if self.enum_object(*id))
                || matches!(&right, V::Object(id) if self.enum_object(*id)))
        {
            return Ok(V::Bool((op == "==") == (yes(&left)? == yes(&right)?)));
        }
        let mut visited = HashSet::new();
        let order = self.compare_object_values(frame, &left, &right, &mut visited, 0)?;
        Ok(match op {
            "==" => V::Bool(order == Some(Ordering::Equal)),
            "!=" => V::Bool(order != Some(Ordering::Equal)),
            "<" => V::Bool(order == Some(Ordering::Less)),
            ">" => V::Bool(order == Some(Ordering::Greater)),
            "<=" => V::Bool(matches!(order, Some(Ordering::Less | Ordering::Equal))),
            ">=" => V::Bool(matches!(order, Some(Ordering::Greater | Ordering::Equal))),
            "<=>" => V::Int(match order {
                Some(Ordering::Less) => -1,
                Some(Ordering::Equal) => 0,
                _ => 1,
            }),
            _ => return Err("object comparison operator".into()),
        })
    }

    fn compare_object_values(
        &mut self,
        frame: &Frame,
        left: &V,
        right: &V,
        visited: &mut HashSet<(ObjectId, ObjectId)>,
        depth: usize,
    ) -> R<Option<Ordering>> {
        if depth > 32 {
            return Err("object comparison depth limit".into());
        }
        self.work = self
            .work
            .checked_sub(1)
            .ok_or("object comparison work limit")?;
        let left = self.dynamic_return(left.share())?;
        let right = self.dynamic_return(right.share())?;
        if matches!(&left, V::Object(id) if self.enum_object(*id))
            || matches!(&right, V::Object(id) if self.enum_object(*id))
        {
            return Ok(match (&left,&right) {
                (V::Object(a), V::Object(b)) if a == b => Some(Ordering::Equal),
                _ => None,
            });
        }
        match (&left, &right) {
            (V::Object(a), V::Object(b)) => {
                if a == b {
                    return Ok(Some(Ordering::Equal));
                }
                let ca = self.object_class(&left)?;
                let cb = self.object_class(&right)?;
                if !ca.eq_ignore_ascii_case(&cb) {
                    return Ok(None);
                }
                if ca.eq_ignore_ascii_case("Closure") {
                    return Ok(self.same_closure(*a, *b).then_some(Ordering::Equal));
                }
                let a = self.initialize_lazy(*a)?;
                let b = self.initialize_lazy(*b)?;
                if a == b || !visited.insert((a, b)) {
                    return Ok(Some(Ordering::Equal));
                }
                let left = self.raw_object_array(a)?;
                let right = self.raw_object_array(b)?;
                if left.len() != right.len() {
                    return Ok(Some(left.len().cmp(&right.len())));
                }
                for index in 0..left.len() {
                    let (key, value) = left.entry(index).ok_or("left object field")?;
                    let Some(other) = right.get(&key) else {
                        return Ok(None);
                    };
                    let order =
                        self.compare_object_values(frame, value, other, visited, depth + 1)?;
                    if order != Some(Ordering::Equal) {
                        return Ok(order);
                    }
                }
                visited.remove(&(a, b));
                Ok(Some(Ordering::Equal))
            }
            (V::Object(_), V::Bytes(_))
                if self
                    .method(&self.object_class(&left)?, "__toString")
                    .is_some() =>
            {
                let text = self.dispatch(frame, &left, "__toString", vec![])?;
                self.compare_object_values(frame, &text, &right, visited, depth + 1)
            }
            (V::Bytes(_), V::Object(_))
                if self
                    .method(&self.object_class(&right)?, "__toString")
                    .is_some() =>
            {
                let text = self.dispatch(frame, &right, "__toString", vec![])?;
                self.compare_object_values(frame, &left, &text, visited, depth + 1)
            }
            _ => {
                if yes(&expr::binary("==", &left, &right)?)? {
                    return Ok(Some(Ordering::Equal));
                }
                if yes(&expr::binary("<", &left, &right)?)? {
                    return Ok(Some(Ordering::Less));
                }
                Ok(Some(Ordering::Greater))
            }
        }
    }
}
