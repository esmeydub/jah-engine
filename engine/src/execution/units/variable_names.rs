//! Resolve indirect variable names once, before accessing their storage.
use super::*;

pub(super) fn indirect(spelling: &str) -> bool {
    spelling.starts_with("$$") || spelling == "${"
}

impl Request {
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
