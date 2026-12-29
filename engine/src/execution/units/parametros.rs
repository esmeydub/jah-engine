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
    pub widen_float: bool,
    pub promoted: bool,
    pub attributes: Range<usize>,
    pub contract: Option<super::call_types::Contract>,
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
                    start = base + param.len() + 1;
                    let hooked = param.last().is_some_and(|token| token.s() == "{");
                    let param = &param[..param.len() - usize::from(hooked)];
                    let end = base + param.len();
                    if param.is_empty() {
                        return None;
                    }
                    let mut slot = Slot {
                        name: None,
                        default: None,
                        variadic: false,
                        widen_float: false,
                        promoted: hooked,
                        contract: None,
                        attributes: base..base + param.iter().take_while(|token| token.s() == "[").count(),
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
                                let marker = i.saturating_sub(usize::from(i > 0 && param[i - 1].s() == "..."));
                                slot.by_reference |= marker > 0 && param[marker - 1].s() == "&";
                            }
                            _ => {}
                        }
                    }
                    // A malformed name must fail only when its position is reached.
                    if slot.default.is_some() {
                        if let Some(index)=slot.name {
                            slot.widen_float=super::declarations::float_only(&param[..index-base]);
                        }
                    }
                    if let Some(index) = slot.name {
                        let mut end = index - base;
                        end -= usize::from(slot.variadic);
                        end -= usize::from(slot.by_reference);
                        let implicit_null = param.get(index - base + 2..)
                            .is_some_and(|tokens| matches!(tokens, [token] if token.s().eq_ignore_ascii_case("null")));
                        slot.contract = super::call_types::Contract::read(&param[..end], implicit_null);
                    }
                    Some(slot)
                })
                .collect()
        })
    }
    pub(super) fn has_ampersand(&self) -> bool {
        self.slots().iter().any(|p| p.ampersand)
    }
}
