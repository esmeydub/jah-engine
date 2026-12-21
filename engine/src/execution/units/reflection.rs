use super::*;
impl Request {
    pub(super) fn reflect(&mut self, class: &str, props: &[(&str, V)]) -> R<ObjectId> {
        let id = self.heap.object().map_err(|_| "reflection object limit")?;
        self.objects.insert(id, class.to_owned());
        for (k, v) in props {
            self.heap
                .set_property(id, &bytes(k)?, v)
                .map_err(|_| "reflection field")?
        }
        Ok(id)
    }
    pub(super) fn attributes(&mut self, attrs: &Tokens, args: &[V]) -> R<V> {
        let mut out = self.array();
        for a in attrs.iter().filter(|x| x.s() == "[") {
            for item in parts(a.body()) {
                let key = spelling(&item[..seek(item, "(").unwrap_or(item.len())]);
                if let Some(filter) = args.first() {
                    let filter = string(filter)?;
                    if !filter.eq_ignore_ascii_case(&key)
                        && !(matches!(args.get(1), Some(V::Int(2))) && self.is_a(&key, &filter))
                    {
                        continue;
                    }
                }
                let id = self.reflect("ReflectionAttribute", &[("name", text(&key)?)])?;
                out.append(V::Object(id)).map_err(|_| "attributes")?;
            }
        }
        Ok(V::Array(out))
    }
    pub(super) fn parameter(
        &mut self,
        fun: Rc<Function>,
        i: usize,
        name: &str,
        args: &[V],
    ) -> R<V> {
        let p = parts(&fun.params).nth(i).ok_or("parameter index")?;
        let j = p
            .iter()
            .position(|v| v.s().starts_with('$'))
            .ok_or("parameter")?;
        let mut start = 0;
        while start < j
            && matches!(
                s(p, start),
                "[" | "public" | "private" | "protected" | "readonly"
            )
        {
            start += 1;
        }
        let mut end = j;
        while end > start && matches!(s(p, end - 1), "&" | "...") {
            end -= 1
        }
        let nullable = s(p, start) == "?";
        start += usize::from(nullable);
        let ty = spelling(&p[start..end]);
        let has_default = seek(p, "=").is_ok();
        let null = nullable || ty == "mixed" || ty.is_empty() || s(p, j + 2) == "null";
        match name {
            "getAttributes" => self.attributes(&p[..j], args),
            "getName" => text(&p[j].s()[1..]),
            "getPosition" => Ok(V::Int(i as i64)),
            "isVariadic" => Ok(V::Bool(seek(&p[..j], "...").is_ok())),
            "isPassedByReference" => Ok(V::Bool(seek(&p[..j], "&").is_ok())),
            "isOptional" => Ok(V::Bool(has_default || seek(&p[..j], "...").is_ok())),
            "isDefaultValueAvailable" => Ok(V::Bool(has_default)),
            "getDefaultValue" => self.eval(
                &mut Frame {
                    ctx: fun.ctx.clone(),
                    ..Default::default()
                },
                &p[seek(p, "=")? + 1..],
            ),
            "allowsNull" => Ok(V::Bool(null)),
            "getDeclaringClass" => {
                if fun.ctx.class.is_empty() {
                    Ok(V::Null)
                } else {
                    self.new_object("ReflectionClass", vec![text(&fun.ctx.class)?])
                }
            }
            "hasType" => Ok(V::Bool(!ty.is_empty())),
            "getType" if ty.is_empty() => Ok(V::Null),
            "getType" => {
                if ty.contains(['|', '&']) {
                    return Err("composite reflection type".into());
                }
                let builtin = matches!(
                    ty.as_str(),
                    "bool"
                        | "int"
                        | "float"
                        | "string"
                        | "array"
                        | "object"
                        | "callable"
                        | "iterable"
                        | "mixed"
                        | "null"
                        | "false"
                        | "true"
                );
                let n = if builtin || matches!(ty.as_str(), "self" | "parent") {
                    ty
                } else {
                    fun.ctx.resolve(&ty)
                };
                Ok(V::Object(self.reflect(
                    "ReflectionNamedType",
                    &[
                        ("name", text(&n)?),
                        ("builtin", V::Bool(builtin)),
                        ("nullable", V::Bool(null)),
                    ],
                )?))
            }
            _ => Err(format!("ReflectionParameter::{name}")),
        }
    }
}
