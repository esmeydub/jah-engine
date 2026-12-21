//! Mano Amiga prepares only the layout of an immutable parameter list.
//! Arguments, reference cells, promotion and defaults belong to each call.
use super::{Code, OnceCell, Rc, Tokens};
use std::ops::{Deref, Range};

#[derive(Clone)]
pub(super) struct Parameters {
    code: Code,
    layout: OnceCell<Rc<[Slot]>>,
}

pub(super) struct Slot {
    pub name: Option<usize>,
    pub default: Option<Range<usize>>,
    pub variadic: bool,
    pub promoted: bool,
    // Method binding and array_walk inspect any ampersand in R81.
    // Function binding requires one immediately before a variable.
    pub ampersand: bool,
    pub by_reference: bool,
}

impl From<Code> for Parameters {
    fn from(code: Code) -> Self {
        Self {
            code,
            layout: OnceCell::new(),
        }
    }
}

// Keep the exact original tokens available for reflection and diagnostics.
impl Deref for Parameters {
    type Target = Tokens;
    fn deref(&self) -> &Tokens {
        &self.code
    }
}

impl Parameters {
    pub(super) fn slots(&self) -> &[Slot] {
        if self.code.is_empty() {
            return &[];
        }
        self.layout.get_or_init(|| {
            let mut start = 0;
            // Match parts(), including ignored empty fields and trailing commas.
            self.code
                .split(|t| t.s() == ",")
                .filter_map(|param| {
                    let base = start;
                    let end = base + param.len();
                    start = end + 1;
                    if param.is_empty() {
                        return None;
                    }
                    let mut slot = Slot {
                        name: None,
                        default: None,
                        variadic: false,
                        promoted: false,
                        ampersand: false,
                        by_reference: false,
                    };
                    for (i, token) in param.iter().enumerate() {
                        match token.s() {
                            "public" | "protected" | "private" if slot.name.is_none() => {
                                slot.promoted = true
                            }
                            "..." => slot.variadic = true,
                            "&" => slot.ampersand = true,
                            "=" if slot.default.is_none() => slot.default = Some(base + i + 1..end),
                            name if name.starts_with('$') => {
                                slot.name.get_or_insert(base + i);
                                slot.by_reference |= i > 0 && param[i - 1].s() == "&";
                            }
                            _ => {}
                        }
                    }
                    // A malformed name must fail only when its position is reached.
                    Some(slot)
                })
                .collect()
        })
    }
    pub(super) fn has_ampersand(&self) -> bool {
        self.slots().iter().any(|p| p.ampersand)
    }
}
