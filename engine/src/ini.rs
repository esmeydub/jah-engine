//! Request-local settings implemented by the CLI and PHP diagnostic path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub(crate) error_reporting: i32,
    pub(crate) display_errors: bool,
}

impl Settings {
    pub const E_ERROR: i32 = 1;
    pub const E_WARNING: i32 = 2;
    pub const E_PARSE: i32 = 4;
    pub const E_COMPILE_ERROR: i32 = 64;
    pub const E_DEPRECATED: i32 = 1 << 13;
    pub const E_ALL: i32 = 30_719;

    pub(crate) fn error_constant(name: &[u8]) -> Option<i32> {
        Some(match name {
            b"E_ERROR" => Self::E_ERROR,
            b"E_WARNING" => Self::E_WARNING,
            b"E_PARSE" => Self::E_PARSE,
            b"E_NOTICE" => 1 << 3,
            b"E_CORE_ERROR" => 1 << 4,
            b"E_CORE_WARNING" => 1 << 5,
            b"E_COMPILE_ERROR" => Self::E_COMPILE_ERROR,
            b"E_COMPILE_WARNING" => 1 << 7,
            b"E_USER_ERROR" => 1 << 8,
            b"E_USER_WARNING" => 1 << 9,
            b"E_USER_NOTICE" => 1 << 10,
            b"E_RECOVERABLE_ERROR" => 1 << 12,
            b"E_DEPRECATED" => Self::E_DEPRECATED,
            b"E_USER_DEPRECATED" => 1 << 14,
            b"E_ALL" => Self::E_ALL,
            _ => return None,
        })
    }

    /// The PHPT display profile prints diagnostics inline and disables logging.
    pub const fn displayed() -> Self {
        Self { error_reporting: Self::E_ALL, display_errors: true }
    }

    pub const fn displays(self, severity: i32) -> bool {
        self.display_errors && self.error_reporting & severity != 0
    }

    /// Recognize the deliberately bounded configuration syntax used by the CLI.
    pub fn apply(&mut self, assignment: &str) -> Result<(), &'static str> {
        let (name, value) = assignment.split_once('=').ok_or("expected -d directive=value")?;
        let name = name.trim();
        let value = value.trim();
        match name {
            "error_reporting" => {
                self.error_reporting = if value == "E_ALL" {
                    Self::E_ALL
                } else {
                    value.parse().map_err(|_| "unsupported error_reporting value")?
                };
            }
            "display_errors" => {
                self.display_errors = match value.to_ascii_lowercase().as_str() {
                    "0" | "off" | "false" | "no" | "none" | "" => false,
                    "1" | "on" | "true" | "yes" => true,
                    _ => return Err("unsupported display_errors value"),
                };
            }
            _ => return Err("unsupported INI directive"),
        }
        Ok(())
    }
}
