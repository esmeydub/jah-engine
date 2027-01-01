//! Visibility and receiver contracts shared by userland method call sites.
use super::*;

impl Request {
    pub(super) fn method_visible(&self, scope: &str, method: &Function) -> bool {
        let owner = &method.ctx.class;
        if method.visibility == "public" || scope.eq_ignore_ascii_case(owner) {
            return true;
        }
        if method.visibility != "protected" || scope.is_empty() {
            return false;
        }

        let mut prototype = owner.as_str();
        if !method.ctx.method.eq_ignore_ascii_case("__construct") {
            let name = method.ctx.method.to_ascii_lowercase();
            let mut class = self.lookup_declared_type(owner);
            for _ in 0..super::super::MAX_CLASSES {
                let Some(parent) = class.and_then(|class| self.lookup_declared_type(&class.base)) else {
                    break;
                };
                if parent.methods.get(&name).is_some_and(|parent_method| parent_method.visibility != "private") {
                    prototype = &parent.declared;
                }
                class = Some(parent);
            }
        }
        self.is_a(scope, prototype) || self.is_a(prototype, scope)
    }

    pub(super) fn compatible_method_receiver(&self, frame: &Frame, class: &str) -> Option<ObjectId> {
        let V::Object(id) = frame.vars.get("$this")? else { return None; };
        self.objects.get(id).filter(|actual| self.is_a(actual, class)).map(|_| *id)
    }

    pub(super) fn magic_dispatch(
        &self, caller: &Frame, class: &str, receiver: Option<ObjectId>,
    ) -> Option<(Rc<Function>, Option<ObjectId>)> {
        if let Some(object) = receiver.or_else(|| self.compatible_method_receiver(caller, class)) {
            if let Some(hook) = self.method(class, "__call") {
                return Some((hook, Some(object)));
            }
        }
        if receiver.is_none() {
            return self.method(class, "__callStatic").map(|hook| (hook, None));
        }
        None
    }
}
