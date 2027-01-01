//! Request-local settings implemented by the CLI and PHP diagnostic path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub(crate) error_reporting: i32,
    pub(crate) display_errors: bool,
    native_fatal: bool,
    pub(crate) assertions: i8,
    precision: i8,
    pub(crate) ignore_repeated_errors: bool,
    pub(crate) ignore_repeated_source: bool,
    pub(crate) assertion_exceptions: bool,
    ignore_exception_arguments: bool,
}

impl Settings {
    pub const E_ERROR: i32 = 1;
    pub const E_WARNING: i32 = 2;
    pub const E_PARSE: i32 = 4;
    pub const E_NOTICE: i32 = 1 << 3;
    pub const E_CORE_ERROR: i32 = 1 << 4;
    pub const E_COMPILE_ERROR: i32 = 64;
    pub const E_COMPILE_WARNING: i32 = 1 << 7;
    pub const E_USER_ERROR: i32 = 1 << 8;
    pub const E_USER_WARNING: i32 = 1 << 9;
    pub const E_USER_NOTICE: i32 = 1 << 10;
    pub const E_RECOVERABLE_ERROR: i32 = 1 << 12;
    pub const E_DEPRECATED: i32 = 1 << 13;
    pub const E_USER_DEPRECATED: i32 = 1 << 14;
    pub const E_ALL: i32 = 30_719;

    pub(crate) fn error_constant(name: &[u8]) -> Option<i32> {
        Some(match name {
            b"E_ERROR" => Self::E_ERROR,
            b"E_WARNING" => Self::E_WARNING,
            b"E_PARSE" => Self::E_PARSE,
            b"E_NOTICE" => Self::E_NOTICE,
            b"E_CORE_ERROR" => 1 << 4,
            b"E_CORE_WARNING" => 1 << 5,
            b"E_COMPILE_ERROR" => Self::E_COMPILE_ERROR,
            b"E_COMPILE_WARNING" => Self::E_COMPILE_WARNING,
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
        Self { error_reporting: Self::E_ALL, display_errors: true, native_fatal: false, ignore_exception_arguments: false, assertions: 1, assertion_exceptions: true, precision: 14, ignore_repeated_errors: false, ignore_repeated_source: false }
    }

    pub fn with_native_fatal(mut self, enabled: bool) -> Self {
        self.native_fatal = enabled;
        self
    }

    pub(crate) fn precision(self) -> i8 { self.precision }

    pub fn filters_repeated_errors(self) -> bool { self.ignore_repeated_errors }

    fn directive_switch(value: &str) -> Result<bool, &'static str> {
        match value {
            "1" => Ok(true),
            "0" => Ok(false),
            _ => Err("supported values for this INI setting are 0 and 1"),
        }
    }

    pub(crate) fn uses_native_fatal(self) -> bool { self.native_fatal }

    pub(crate) fn ignores_exception_arguments(self) -> bool { self.ignore_exception_arguments }

    pub const fn displays(self, severity: i32) -> bool {
        self.display_errors && self.error_reporting & severity != 0
    }

    pub(crate) fn assertion_mode(value: &str) -> Result<i8, &'static str> {
        value.parse::<i8>().ok().filter(|&mode| (-1..=1).contains(&mode)).ok_or("unsupported zend.assertions value")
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
            "zend.exception_ignore_args" => {
                self.ignore_exception_arguments = match value {
                    "0" | "Off" | "off" => false,
                    "1" | "On" | "on" => true,
                    _ => return Err("unsupported zend.exception_ignore_args value"),
                };
            }
            "ignore_repeated_errors" => self.ignore_repeated_errors = Self::directive_switch(value)?,
            "ignore_repeated_source" => self.ignore_repeated_source = Self::directive_switch(value)?,
            "precision" => {
                self.precision = value.parse().ok().filter(|value| (-1..=17).contains(value))
                    .ok_or("precision must be between -1 and 17")?;
            }
            // Automatic collection is the supported CLI startup state.
            // Disabling it requires retaining PHP's candidate buffer across transitions.
            "zend.enable_gc" if value == "1" => {}
            "zend.enable_gc" => return Err("zend.enable_gc startup supports only 1"),
            "zend.assertions" => self.assertions = Self::assertion_mode(value)?,
            "assert.exception" => {
                self.assertion_exceptions = match value.to_ascii_lowercase().as_str() {
                    "1" | "on" | "yes" | "true" => true,
                    "0" | "off" | "no" | "false" | "" => false,
                    _ => return Err("unsupported assert.exception value"),
                };
            }
            _ => return Err("unsupported INI directive"),
        }
        Ok(())
    }
}
