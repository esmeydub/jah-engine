//! Export PHP expressions with the layout used by var_export and Reflection.
use super::*;

impl Request {
    pub(super) fn export_value(&mut self, value: &V, depth: usize) -> R<String> {
        self.write_export(value, depth, &mut HashSet::new())
    }

    fn write_export(&mut self, value: &V, depth: usize, active: &mut HashSet<ObjectId>) -> R<String> {
        if depth > 32 {
            return Err("export depth".into());
        }
        self.work = self.work.checked_sub(1).ok_or("export work")?;
        let value = self.heap.dereference(value).map_err(|_| "export reference")?.share();
        match &value {
            V::Object(object) if self.is_a(&self.object_class(&value)?, "UnitEnum") => {
                let label = self.heap.property(*object, b"name").map_err(|_| "enum name")?.ok_or("case name")?;
                Ok(format!("\\{}::{}", self.object_class(&value)?, string(label)?))
            }
            V::Object(object) => {
                let class = self.object_class(&value)?;
                let object = self.initialize_lazy(*object)?;
                if !active.insert(object) { return Ok("NULL".into()); }
                let fields = self.raw_object_array(object)?;
                let mut exported = Vec::with_capacity(fields.len());
                for index in 0..fields.len() {
                    let (key, value) = fields.entry(index).ok_or("export property")?;
                    let bytes = key.as_bytes().ok_or("export property key")?;
                    let name = bytes.rsplit(|byte| *byte == 0).next().unwrap_or(bytes);
                    let name = V::Bytes(ByteString::from_bytes(name, OUTPUT_LIMIT).map_err(|_| "export property name")?);
                    exported.push((name, value.share()));
                }
                let array = self.export_entries(exported, depth, true, active);
                active.remove(&object);
                let array = array?;
                if class.eq_ignore_ascii_case("stdClass") {
                    Ok(format!("(object) {array}"))
                } else {
                    Ok(format!("\\{class}::__set_state({array})"))
                }
            }
            V::Int(number) => Ok(number.to_string()),
            V::Bool(flag) => Ok(flag.to_string()),
            V::Null => Ok("NULL".into()),
            V::Bytes(_) => Ok(format!("'{}'", string(&value)?.replace('\\', "\\\\").replace('\'', "\\'"))),
            V::Array(_) => self.export_entries(values(&value)?, depth, false, active),
            _ => Err("unsupported export".into()),
        }
    }

    fn export_entries(
        &mut self, entries: Vec<(V, V)>, depth: usize, properties: bool, active: &mut HashSet<ObjectId>,
    ) -> R<String> {
        let indent = "  ".repeat(depth);
        let mut result = if properties { String::from("array(\n") } else { String::from("array (\n") };
        for (key, value) in entries {
            let name = self.write_export(&key, depth + 1, active)?;
            let inner = self.heap.dereference(&value).map_err(|_| "export item")?;
            let multiline = matches!(inner, V::Array(_) | V::Object(_));
            let display = self.write_export(&value, depth + 1, active)?;
            let gap = if properties { "   " } else { "  " };
            let separator = if multiline { format!("\n{indent}  ") } else { String::new() };
            let entry = format!("{indent}{gap}{name} => {separator}{display},\n");
            if result.len().saturating_add(entry.len()) > OUTPUT_LIMIT {
                return Err("export limit".into());
            }
            result.push_str(&entry);
        }
        result.push_str(&indent);
        result.push(')');
        Ok(result)
    }
}
