//! Iteration over visible fields of a hooked object. Getters are called when
//! their field is visited, so loop effects can change the next yielded value.
use super::*;
use std::collections::VecDeque;

pub(super) struct PropertyCursor {
    source: V,
    lexical_this: Option<V>,
    context: Context,
    suppression: usize,
    by_reference: bool,
    pending: VecDeque<String>,
    seen: HashSet<String>,
}

impl PropertyCursor {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        roots.push(&self.source);
        roots.extend(self.lexical_this.iter());
    }
}

impl Request {
    pub(super) fn has_iteration_hooks(&self, object: ObjectId) -> bool {
        let Some(mut class) = self.objects.get(&object).map(String::as_str) else { return false };
        while let Some(declaration) = self.lookup_declared_type(class) {
            if !declaration.hooks.is_empty() {
                return true;
            }
            class = &declaration.base;
        }
        false
    }

    pub(super) fn property_cursor(
        &mut self, frame: &Frame, object: ObjectId, by_reference: bool,
    ) -> R<PropertyCursor> {
        let target = self.initialize_lazy(object)?;
        let class = self.object_class(&V::Object(target))?;
        let mut declarations = Vec::new();
        let mut owner = class.as_str();
        while let Some(class) = self.lookup_declared_type(owner) {
            declarations.push(class);
            owner = &class.base;
        }
        let mut pending = VecDeque::new();
        let mut seen = HashSet::new();
        for declaration in declarations.into_iter().rev() {
            for name in &declaration.property_order {
                if !declaration.statics.contains_key(name) && seen.insert(name.clone()) {
                    pending.push_back(name.clone());
                }
            }
        }
        self.work = self.work.checked_sub(seen.len()).ok_or("property iteration work limit")?;
        let mut cursor = PropertyCursor {
            source: V::Object(object),
            lexical_this: frame.vars.get("$this").map(V::share),
            context: frame.ctx.clone(),
            suppression: frame.suppression,
            by_reference,
            pending,
            seen,
        };
        self.extend_property_cursor(&mut cursor, target)?;
        Ok(cursor)
    }

    fn extend_property_cursor(&mut self, cursor: &mut PropertyCursor, object: ObjectId) -> R<()> {
        let (_, fields) = self.heap.comparison_fields(object).map_err(|_| "iteration fields")?;
        self.work = self.work.checked_sub(fields.len()).ok_or("property iteration work limit")?;
        for (name, _) in fields {
            let name = std::str::from_utf8(name.as_bytes()).map_err(|_| "iteration property name")?;
            if !cursor.seen.contains(name) {
                cursor.seen.insert(name.to_owned());
                cursor.pending.push_back(name.to_owned());
            }
        }
        Ok(())
    }

    pub(super) fn pull_property(&mut self, cursor: &mut PropertyCursor) -> R<Option<(V, V)>> {
        let V::Object(source) = cursor.source else { return Err("expected object cursor".into()) };
        let object = self.initialize_lazy(source)?;
        if cursor.pending.is_empty() && cursor.by_reference {
            self.extend_property_cursor(cursor, object)?;
        }
        let mut scope = Frame { ctx: cursor.context.clone(), suppression: cursor.suppression, ..Frame::default() };
        if let Some(this) = &cursor.lexical_this {
            scope.vars.insert("$this".into(), this.share());
        }
        while let Some(name) = cursor.pending.pop_front() {
            self.work = self.work.checked_sub(1).ok_or("property iteration work limit")?;
            if !self.visible(object, &name, &scope) {
                continue;
            }
            if let Some(value) = self.read_iterated_property(&scope, object, &name, cursor.by_reference)? {
                return Ok(Some((text(&name)?, value)));
            }
        }
        Ok(None)
    }

    pub(super) fn get_object_properties(&mut self, frame: &Frame, object: ObjectId) -> R<V> {
        if !self.has_iteration_hooks(object) {
            return self.mangled_object_vars(frame, object, false);
        }
        let mut cursor = self.property_cursor(frame, object, false)?;
        let mut result = self.array();
        while let Some((name, value)) = self.pull_property(&mut cursor)? {
            result.set(key(&name)?, value).map_err(|_| "object property count")?;
        }
        Ok(V::Array(result))
    }
}
