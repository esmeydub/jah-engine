//! Resolve indirect variable names once, before accessing their storage.
use super::*;

pub(super) fn indirect(spelling: &str) -> bool {
    spelling.starts_with("$$") || spelling == "${"
}

pub(super) fn literal_global_name(key: &Tokens) -> Option<String> {
    let [token] = key else { return None; };
    let raw = token.s();
    let double = raw.starts_with('"');
    if double && raw.contains('$') {
        return None;
    }
    if double || raw.starts_with('\'') {
        let decoded = crate::compiler::units::decode(raw.get(1..)?, double).ok()?;
        return Some(format!("${decoded}"));
    }
    None
}

impl Request {
    pub(super) fn global_name(&mut self, frame: &mut Frame, key: &Tokens) -> R<String> {
        let value = self.eval(frame, key)?;
        let name = self.variable_key(frame, value)?;
        Ok(format!("${name}"))
    }

    pub(super) fn write_global_slot(&mut self, frame: &mut Frame, name: String, value: V) -> R<()> {
        if name == "$GLOBALS" {
            return self.raise_error("Cannot re-assign $GLOBALS".into());
        }
        if !matches!(value, V::Undefined | V::Reference(_)) {
            if let Some(V::Reference(cell)) = self.globals.get(&name) {
                let cell = *cell;
                self.assign_tracked_reference(cell, &value)?;
                return Ok(());
            }
        }
        if frame.entry {
            frame.vars.insert(name.clone(), value.share());
        }
        self.globals.insert(name, value);
        Ok(())
    }

    pub(super) fn variable_key(&mut self, frame: &Frame, value: V) -> R<String> {
        let value = self.cast_value(frame, "string", value)?;
        let key = string(&value)?;
        self.work = self.work.checked_sub(key.len()).ok_or("variable name work")?;
        Ok(key)
    }

    pub(super) fn variable_name(&mut self, frame: &mut Frame, item: &T, write: bool) -> R<String> {
        let spelling = item.s();
        let name = if spelling == "${" {
            let value = self.eval(frame, item.body())?;
            format!("${}", self.variable_key(frame, value)?)
        } else if spelling.starts_with("$$") {
            let direct = spelling.trim_start_matches('$');
            let levels = spelling.len() - direct.len();
            let mut name = format!("${direct}");
            for _ in 1..levels {
                let value = self.read_variable(frame, &name)?;
                name = format!("${}", self.variable_key(frame, value)?);
            }
            name
        } else {
            return Ok(spelling.into());
        };
        if write && name == "$this" {
            return self.raise_error("Cannot re-assign $this".into());
        }
        if write && name == "$GLOBALS" {
            return self.raise_error("$GLOBALS can only be modified using the $GLOBALS[$name] = $value syntax".into());
        }
        Ok(name)
    }
}
