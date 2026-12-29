//! Closures for dynamic methods retain the actual receiver and lexical scope.
use super::*;

pub(super) struct Trampoline {
    pub(super) target: V,
    pub(super) class: String,
    pub(super) method: String,
    scope: Context,
}

impl Clone for Trampoline {
    fn clone(&self) -> Self {
        Self { target: self.target.share(), class: self.class.clone(), method: self.method.clone(), scope: self.scope.clone() }
    }
}

impl Request {
    pub(super) fn magic_method_closure(
        &mut self, caller: &Frame, receiver: &V, class: String, method: String,
    ) -> R<V> {
        let id = self.reflect("Closure", &[])?;
        let scope = caller.ctx.clone();
        self.trampolines.insert(id, Trampoline { target: receiver.share(), class, method, scope });
        Ok(V::Object(id))
    }

    pub(super) fn invoke_magic_closure(
        &mut self, trampoline: Trampoline, arguments: call_arguments::Arguments, capture: bool,
    ) -> R<V> {
        let scope = Frame { ctx: trampoline.scope, ..Default::default() };
        self.dispatch_bound(&scope, &trampoline.target, &trampoline.method, arguments, false, None, None, None, capture)
    }

    pub(super) fn bind_magic_closure(
        &mut self, caller: &Frame, id: ObjectId, args: &[V], line: Option<u32>,
    ) -> R<V> {
        let mut trampoline = self.trampolines.get(&id).cloned().ok_or("magic closure")?;
        if let Some(scope) = args.get(1) {
            let scope = match scope {
                V::Null => String::new(),
                V::Bytes(_) => string(scope)?,
                V::Object(_) => self.object_class(scope)?,
                _ => return Err("invalid magic closure scope".into()),
            };
            if scope != "static" && !scope.eq_ignore_ascii_case(&trampoline.class) {
                return self.closure_warning(caller,line,"Cannot rebind scope of closure created from method");
            }
        }
        match (&trampoline.target, args.first()) {
            (V::Object(_), Some(receiver @ V::Object(_))) => {
                let class = self.object_class(receiver)?;
                if !self.is_a(&class, &trampoline.class) {
                    return self.closure_warning(caller,line,&format!(
                        "Cannot bind method {}::{}() to object of class {class}", trampoline.class, trampoline.method,
                    ));
                }
                trampoline.target = receiver.share();
            }
            (V::Object(_), Some(V::Null)) => return self.closure_warning(caller,line,"Cannot unbind $this of method"),
            (V::Bytes(_), Some(V::Object(_))) => return self.closure_warning(caller,line,"Cannot bind an instance to a static closure"),
            (V::Bytes(_), Some(V::Null)) => {}
            _ => return Err("invalid magic closure receiver".into()),
        }
        let bound = self.reflect("Closure", &[])?;
        self.trampolines.insert(bound,trampoline);
        Ok(V::Object(bound))
    }
}
