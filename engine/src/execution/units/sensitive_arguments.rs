//! The trace owns wrappers for sensitive arguments. Their underlying values
//! are available through the PHP object API and stay out of fatal output.
use super::*;

fn annotated(function: &Function, slot: &parametros::Slot) -> bool {
    has_sensitive_attribute(&function.ctx, &function.params[slot.attributes.clone()])
}

pub(super) fn has_sensitive_attribute(scope: &Context, attributes: &Tokens) -> bool {
    attributes.iter().any(|group| {
        parts(group.body()).any(|attribute| {
            let end = seek(attribute, "(").unwrap_or(attribute.len());
            scope.resolve(&spelling(&attribute[..end])).eq_ignore_ascii_case("SensitiveParameter")
        })
    })
}

impl Request {
    pub(super) fn trace_arguments(&mut self, function: &Function, args: &Rc<[V]>) -> R<Rc<[V]>> {
        let slots = function.params.slots();
        if args.is_empty() || !slots.iter().any(|slot| !slot.attributes.is_empty()) {
            return Ok(args.clone());
        }
        let mut trace = Vec::with_capacity(args.len());
        for (index, value) in args.iter().enumerate() {
            let slot = slots
                .get(index)
                .or_else(|| slots.last().filter(|slot| slot.variadic));
            if slot.is_some_and(|slot| annotated(function, slot)) {
                let object = self.reflect("SensitiveParameterValue", &[])?;
                trace.push(self.wrap_sensitive(object, value)?);
            } else {
                trace.push(value.share());
            }
        }
        Ok(trace.into())
    }

    pub(super) fn trace_named_arguments(
        &mut self,
        function: &Function,
        args: &[(String, V)],
    ) -> R<Vec<(String, V)>> {
        if args.is_empty() {
            return Ok(Vec::new());
        }
        let sensitive = function
            .params
            .slots()
            .last()
            .is_some_and(|variadic| variadic.variadic && annotated(function, variadic));
        let mut traced = Vec::with_capacity(args.len());
        for (name, value) in args {
            let value = if sensitive {
                let id = self.reflect("SensitiveParameterValue", &[])?;
                self.wrap_sensitive(id, value)?
            } else {
                value.share()
            };
            traced.push((name.clone(), value));
        }
        Ok(traced)
    }

    pub(super) fn hook_trace_arguments(&mut self, accessor: &Accessor, args: &Rc<[V]>) -> R<Rc<[V]>> {
        if let Some((first, rest)) = args.split_first().filter(|_| accessor.sensitive_parameter) {
            let object = self.reflect("SensitiveParameterValue", &[])?;
            let mut trace = Vec::with_capacity(args.len());
            trace.push(self.wrap_sensitive(object, first)?);
            trace.extend(rest.iter().map(V::share));
            return Ok(trace.into());
        }
        Ok(args.clone())
    }

    pub(super) fn wrap_sensitive(&mut self, object: ObjectId, value: &V) -> R<V> {
        let data = self
            .heap
            .dereference(value)
            .map_err(|_| "sensitive argument value")?
            .share();
        self.sensitive_values.insert(object, data);
        Ok(V::Object(object))
    }

    pub(super) fn sensitive_method(&mut self, object: ObjectId, name: &str) -> R<V> {
        if name.eq_ignore_ascii_case("getValue") {
            return self
                .sensitive_values
                .get(&object)
                .map(V::share)
                .ok_or_else(|| "sensitive argument value".into());
        }
        if name.eq_ignore_ascii_case("__debugInfo") {
            return Ok(V::Array(self.array()));
        }
        self.raise_error(format!(
            "Call to undefined method SensitiveParameterValue::{name}()"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini::Settings;

    #[test]
    fn traces_wrap_only_sensitive_values() {
        let source = br#"<?php
namespace Lab;
use SensitiveParameter as Secret;
function probe(#[Secret] $private, $public) {
    $args = debug_backtrace()[0]['args'];
    echo get_class($args[0]), '|', $args[0]->getValue(), '|', $args[1], "\n";
    throw new \Exception('trace');
}
try { probe('test-secret-value', 7); } catch (\Throwable $error) {
    echo $error->getTraceAsString();
}"#;
        for mode in [ArrayMode::Contiguous, ArrayMode::Segmented] {
            let output = run_configured(
                source.to_vec(),
                "/tmp/r105-trace.php".into(),
                mode,
                Settings::displayed(),
                true,
                false,
            )
            .unwrap();
            let output = String::from_utf8(output).unwrap();
            let (values, trace) = output.split_once('\n').unwrap();
            assert_eq!(values, "SensitiveParameterValue|test-secret-value|7");
            assert!(trace.contains("Lab\\probe(Object(SensitiveParameterValue), 7)"));
            assert!(!trace.contains("test-secret-value"));
        }
    }
}
