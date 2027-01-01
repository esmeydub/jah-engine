//! Dispatch PHP warnings to the request handler before rendering them.
use super::*;
use crate::ini::Settings;

pub(super) struct LastDiagnostic {
    severity: i32,
    message: String,
    file: Rc<PathBuf>,
    line: u32,
}

pub(super) fn silenced_report(reporting: i32) -> i32 {
    reporting & (Settings::E_ERROR | Settings::E_PARSE
        | Settings::E_CORE_ERROR | Settings::E_COMPILE_ERROR
        | Settings::E_USER_ERROR | Settings::E_RECOVERABLE_ERROR)
}

impl Request {
    pub(super) fn unit_warning(
        &mut self,
        frame: &Frame,
        line: Option<u32>,
        message: &str,
    ) -> R<()> {
        self.emit_diagnostic(frame, line, Settings::E_WARNING, b"\nWarning: ", message)
            .map(|_| ())
    }

    pub(super) fn unit_notice(&mut self, frame: &Frame, message: &str) -> R<()> {
        self.emit_diagnostic(frame, None, Settings::E_NOTICE, b"\nNotice: ", message)
            .map(|_| ())
    }

    pub(super) fn temporary_reference_notice(&mut self, frame: &Frame, assigning: bool) -> R<()> {
        let verb = if assigning { "assigned" } else { "passed" };
        self.unit_notice(frame, &format!("Only variables should be {verb} by reference"))
    }

    pub(super) fn ineffective_import(&mut self, scope: &Context, position: u32, name: &str) -> R<()> {
        if self.settings.displays(Settings::E_COMPILE_WARNING) {
            let line = self.call_trace.line_at(scope, position).unwrap_or(1);
            let message = format!("The use statement with non-compound name '{name}' has no effect");
            super::super::diagnostics::render_at(
                &mut self.output, OUTPUT_LIMIT, scope.file.as_os_str().as_encoded_bytes(),
                line, b"\nWarning: ", &[message.as_bytes()],
            ).map_err(|_| "compile warning limit")?;
        }
        Ok(())
    }

    pub(super) fn eval_suppressed(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        let previous = self.settings.error_reporting;
        let suppressed = silenced_report(previous);
        let outer = self.silence_base;
        if outer.is_none() {
            self.silence_base = Some((previous, suppressed));
        }
        self.settings.error_reporting = suppressed;
        frame.suppression += 1;
        let answer = self.eval(frame, tokens);
        frame.suppression -= 1;
        self.silence_base = outer;
        if self.settings.error_reporting == suppressed {
            self.settings.error_reporting = previous;
        }
        answer
    }

    pub(super) fn unit_deprecation(&mut self, frame: &Frame, message: &str) -> R<()> {
        self.emit_diagnostic(frame,None,Settings::E_DEPRECATED,b"\nDeprecated: ",message).map(|_| ())
    }

    pub(super) fn unit_deprecation_at(&mut self,frame:&Frame,line:Option<u32>,message:&str) -> R<()> {
        self.emit_diagnostic(frame,line,Settings::E_DEPRECATED,b"\nDeprecated: ",message).map(|_| ())
    }

    pub(super) fn unit_attribute_deprecation(&mut self,frame:&Frame,line:Option<u32>,message:&str) -> R<()> {
        self.emit_diagnostic(frame,line,Settings::E_USER_DEPRECATED,b"\nDeprecated: ",message).map(|_| ())
    }

    fn emit_diagnostic(
        &mut self,
        frame: &Frame,
        line: Option<u32>,
        severity: i32,
        prefix: &[u8],
        message: &str,
    ) -> R<bool> {
        let line = line.unwrap_or_else(|| self.call_trace.current_line());
        if !self.handling_warning
            && self
                .error_masks
                .last()
                .is_some_and(|mask| mask & severity != 0)
        {
            let handler = self
                .handlers
                .get("error_handler")
                .and_then(|stack| stack.last())
                .filter(|value| !matches!(value, V::Null))
                .map(V::share);
            if let Some(handler) = handler {
                let args = vec![
                    V::Int(i64::from(severity)),
                    text(message)?,
                    text(&frame.ctx.file.to_string_lossy())?,
                    V::Int(i64::from(line)),
                ];
                self.handling_warning = true;
                let result = self.invoke(&handler, args);
                self.handling_warning = false;
                if !matches!(result?, V::Bool(false)) {
                    return Ok(true);
                }
            }
        }
        let duplicate = self.settings.ignore_repeated_errors && self.last_diagnostic.as_ref().is_some_and(|last| {
            last.message == message && (self.settings.ignore_repeated_source
                || last.line == line && last.file.as_path() == frame.ctx.file.as_path())
        });
        if duplicate {
            return Ok(false);
        }
        self.last_diagnostic = Some(LastDiagnostic {
            severity,
            message: message.into(),
            file: frame.ctx.file.clone(),
            line,
        });
        if self.settings.displays(severity) {
            super::super::diagnostics::render_at(
                &mut self.output,
                OUTPUT_LIMIT,
                frame.ctx.file.as_os_str().as_encoded_bytes(),
                line,
                prefix,
                &[message.as_bytes()],
            )
            .map_err(|_| "unit warning limit")?;
        }
        Ok(false)
    }

    pub(super) fn trigger_user_diagnostic(
        &mut self,
        frame: &Frame,
        line: Option<u32>,
        message: &str,
        severity: i32,
    ) -> R<V> {
        let prefix: &[u8] = match severity {
            Settings::E_USER_WARNING => b"\nWarning: ",
            Settings::E_USER_NOTICE => b"\nNotice: ",
            Settings::E_USER_DEPRECATED => b"\nDeprecated: ",
            Settings::E_USER_ERROR => {
                self.emit_diagnostic(frame,line,Settings::E_DEPRECATED,b"\nDeprecated: ",
                    "Passing E_USER_ERROR to trigger_error() is deprecated since 8.4, throw an exception or call exit with a string message instead")?;
                b"\nFatal error: "
            }
            _ => return self.native_exception("ValueError", "trigger_error(): Argument #2 ($error_level) must be one of E_USER_ERROR, E_USER_WARNING, E_USER_NOTICE, or E_USER_DEPRECATED".into()),
        };
        let handled = self.emit_diagnostic(frame, line, severity, prefix, message)?;
        if !handled && severity == Settings::E_USER_ERROR {
            self.skip_finalizers = true;
            self.exit_status = Some(255);
            return Err("user error".into());
        }
        Ok(V::Bool(true))
    }

    pub(super) fn last_error(&self) -> R<V> {
        let Some(error) = &self.last_diagnostic else {
            return Ok(V::Null);
        };
        let mut array = self.array();
        for (key, value) in [
            ("type", V::Int(i64::from(error.severity))),
            ("message", text(&error.message)?),
            ("file", text(&error.file.to_string_lossy())?),
            ("line", V::Int(i64::from(error.line))),
        ] {
            array
                .set(Key::bytes(key.as_bytes()), value)
                .map_err(|_| "last error field")?;
        }
        Ok(V::Array(array))
    }

    pub(super) fn include_file(&mut self, frame: &mut Frame, operation: &str, name: &str) -> R<V> {
        if self.uses_user_include(name) {
            let mut native = Context::default();
            native.function = operation.into();
            let argument = text(name)?;
            self.call_trace.enter(&native, None, vec![argument].into())?;
            let result = self.include_user_source(frame, operation, name);
            self.call_trace.leave();
            return result;
        }
        let reason = match self.load(frame, name, operation.ends_with("_once")) {
            Err(error) if error == "module not found" => "No such file or directory",
            Err(error) if error == "module permission denied" => "Permission denied",
            result => return result,
        };
        self.include_failure(frame, operation, name, reason)
    }

    pub(super) fn include_failure(&mut self, frame: &Frame, operation: &str, name: &str, reason: &str) -> R<V> {
        let path = self.include_path.clone();
        self.unit_warning(
            frame,
            None,
            &format!("{operation}({name}): Failed to open stream: {reason}"),
        )?;
        if operation.starts_with("require") {
            self.raise_error(format!(
                "Failed opening required '{name}' (include_path='{path}')"
            ))
        } else {
            self.unit_warning(
                frame,
                None,
                &format!(
                    "{operation}(): Failed opening '{name}' for inclusion (include_path='{path}')"
                ),
            )?;
            Ok(V::Bool(false))
        }
    }
}
