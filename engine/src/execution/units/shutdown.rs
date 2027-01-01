//! Request-local deferred calls retain only the receiver and argument roots.
use super::callback_contracts::{CallbackParameter, CallbackReceiver};
use super::*;

pub(super) struct DeferredCall {
    callable: V,
    method: CallbackReceiver,
    frame: Frame,
    arguments: Vec<V>,
}

impl DeferredCall {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        roots.push(&self.callable);
        roots.extend(self.frame.vars.values());
        roots.extend(&self.arguments);
    }
}

impl Request {
    pub(super) fn register_shutdown(
        &mut self, caller: &Frame, values: &[V], line: Option<u32>,
    ) -> R<V> {
        let builtin = "register_shutdown_function";
        let Some((callable, args)) = values.split_first() else {
            return self.native_exception(
                "ArgumentCountError",
                format!("{builtin}() expects at least 1 argument, 0 given"),
            );
        };
        let parameter = CallbackParameter { function: Some(builtin), index: 1, nullable: false };
        let mut method = self.validate_callback(caller, callable, parameter, line)?;
        let frame = self.deferred_callback_frame(caller, callable, &mut method)?;
        crate::memory::reserve(&mut self.shutdown, 1, 32).map_err(|_| "shutdown callback limit")?;
        self.shutdown.push(Rc::new(DeferredCall {
            callable: callable.share(),
            method,
            frame,
            arguments: args.iter().map(V::share).collect(),
        }));
        Ok(V::Null)
    }

    pub(super) fn run_shutdown(&mut self, mut status: i32) -> R<i32> {
        let mut index = 0;
        while let Some(call) = self.shutdown.get(index).cloned() {
            let args = call.arguments.iter().map(V::share).collect::<Vec<_>>();
            let site = self.call_trace.site.take();
            let result = self.invoke_validated_callback(
                &call.frame, &call.callable, args.into(), None,
                "register_shutdown_function", &call.method,
            );
            self.call_trace.site = site;
            self.complete_phase(result)?;
            if let Some(code) = self.exit_status.take() {
                status = code;
                break;
            }
            index += 1;
        }
        Ok(status)
    }
}
