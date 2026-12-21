//! Owned, paired token trees for separately loaded units. A request may
//! share dense UTF-8 sources with method bodies without copying each name.
use super::{lex_units, string_literal, LiteralKind, K, SOURCE_LIMIT};
use std::{cell::Cell, rc::Rc};

mod persistent;
pub(crate) use persistent::Shared;

pub(crate) type Code = Rc<[Item]>;
// A leaf has either spelling or decoded bytes. Keep the common symbols
// static and share uncommon text across copies of methods and closures.
#[derive(Clone, Debug)]
pub(crate) enum Spelling {
    Round(Code),
    Square(Code),
    Brace(Code),
    Span {
        text: Rc<String>,
        start: u32,
        end: u32,
    },
    Symbol(&'static str),
    Text(Rc<str>),
    Binary(Rc<[u8]>),
}
impl Spelling {
    fn text(value: &str) -> Self {
        macro_rules! symbols {
            ($($s:literal),+) => {
                match value {
                    $($s => Self::Symbol($s),)+
                    _ => Self::Text(Rc::from(value)),
                }
            }
        }
        symbols!(
            "$this",
            "self",
            "static",
            "parent",
            "private",
            "public",
            "protected",
            "final",
            "abstract",
            "readonly",
            "function",
            "return",
            "new",
            "if",
            "else",
            "elseif",
            "foreach",
            "as",
            "use",
            "class",
            "const",
            "namespace",
            "null",
            "false",
            "true",
            "string",
            "int",
            "bool",
            "array",
            "void",
            "0",
            "1"
        )
    }
    fn as_str(&self) -> &str {
        match self {
            Self::Round(_) => "(",
            Self::Square(_) => "[",
            Self::Brace(_) => "{",
            Self::Span { text, start, end } => &text[*start as usize..*end as usize],
            Self::Symbol(s) => s,
            Self::Text(s) => s,
            Self::Binary(_) => "'",
        }
    }
}
impl From<&'static str> for Spelling {
    fn from(s: &'static str) -> Self {
        Self::Symbol(s)
    }
}
impl From<String> for Spelling {
    fn from(s: String) -> Self {
        Self::Text(s.into())
    }
}
#[derive(Debug)]
pub(crate) struct Item {
    pub spelling: Spelling,
    pub pos: u32,
    pub plan: Cell<(u16, u16)>,
}
impl Clone for Item {
    fn clone(&self) -> Self {
        // A copied token may be inserted into a different expression.
        Self {
            spelling: self.spelling.clone(),
            pos: self.pos,
            plan: Cell::default(),
        }
    }
}
// Leaves never carry an empty child allocation.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<Item>() <= 32);
impl Item {
    fn children(&self) -> Option<&Code> {
        match &self.spelling {
            Spelling::Round(c) | Spelling::Square(c) | Spelling::Brace(c) => Some(c),
            _ => None,
        }
    }
    pub fn body(&self) -> &[Item] {
        self.children().map_or(&[], |v| v.as_ref())
    }
    pub fn body_code(&self) -> Code {
        self.children().cloned().unwrap_or_default()
    }
    pub fn as_list(&mut self) {
        self.spelling = Spelling::Square(self.body_code());
    }

    pub fn s(&self) -> &str {
        self.spelling.as_str()
    }
    pub fn binary(&self) -> Option<&[u8]> {
        if let Spelling::Binary(b) = &self.spelling {
            Some(b)
        } else {
            None
        }
    }
}

// Reuse the operator already recognized by the lexer. The interpreter
// historically consumes the base operator for a subset of compound updates.
fn punctuation(kind: K<'_>, tail: &[u8]) -> Result<Spelling, String> {
    use super::Op;
    let symbol = match kind {
        K::Eq => "===",
        K::Ne => "!==",
        K::CoalesceAssign => "??=",
        K::Coalesce => "??",
        K::And => "&&",
        K::Or => "||",
        K::Spaceship => "<=>",
        K::LooseEq => "==",
        K::LooseNe if tail.first() == Some(&b'<') => "<>",
        K::LooseNe => "!=",
        K::LessEq => "<=",
        K::GreaterEq => ">=",
        K::Scope => "::",
        K::NullsafeMember => "?->",
        K::Member => "->",
        K::Arrow => "=>",
        K::Ellipsis => "...",
        K::Inc => "++",
        K::Dec => "--",
        K::ShiftLeft | K::Update(Op::ShiftLeft) => "<<",
        K::ShiftRight | K::Update(Op::ShiftRight) => ">>",
        K::Pow | K::Update(Op::Pow) => "**",
        K::Update(Op::Add) => "+=",
        K::Update(Op::Sub) => "-=",
        K::Update(Op::Mul) => "*=",
        K::Update(Op::Div) => "/=",
        K::Update(Op::Concat) => ".=",
        K::Amp | K::Update(Op::BitAnd) => "&",
        K::BitOr | K::Update(Op::BitOr) => "|",
        K::BitXor | K::Update(Op::BitXor) => "^",
        K::Mod | K::Update(Op::Mod) => "%",
        K::Silence => "@",
        K::Comma => ",",
        K::Question => "?",
        K::Colon => ":",
        K::Assign => "=",
        K::Add => "+",
        K::Sub => "-",
        K::Mul => "*",
        K::Div => "/",
        K::Dot => ".",
        K::Less | K::Echo => "<",
        K::Greater => ">",
        K::Not => "!",
        K::BitNot => "~",
        K::NamespaceSeparator => "\\",
        _ => return Err("bad unit operator".into()),
    };
    Ok(Spelling::Symbol(symbol))
}
fn binary(raw: &[u8], literal: LiteralKind, pos: usize) -> Result<Spelling, String> {
    let decoded = string_literal::decode(raw, literal, SOURCE_LIMIT, pos).map_err(|e| e.message)?;
    Ok(Spelling::Binary(Rc::from(decoded.as_bytes())))
}

#[derive(Clone)]
pub(crate) struct Prepared {
    pub code: Code,
    pub globals: bool,
}

// Every lookup follows a fresh budgeted read. No paths, scopes, return
// values, errors or references enter the table. Four 4 KiB slots also
// bound the number of retained tokens even for punctuation-only inputs.
#[derive(Default)]
pub(crate) struct Units {
    pub(crate) shared: Option<Shared>,
    slots: [Option<(Rc<String>, Prepared)>; 4],
    pub hits: usize,
    pub scans: usize,
}
impl Units {
    pub fn prepare(&mut self, bytes: Vec<u8>) -> Result<Prepared, String> {
        let small = bytes.capacity() <= 4096;
        let index = bytes.len() % self.slots.len();
        if small {
            if let Some((old, unit)) = &self.slots[index] {
                if bytes == old.as_bytes() {
                    self.hits += 1;
                    return Ok(unit.clone());
                }
            }
        }
        self.scans += 1;
        if bytes.capacity() > 128 * 1024 {
            return prepare(&bytes, None);
        }
        let text = match String::from_utf8(bytes) {
            Ok(s) => Rc::new(s),
            Err(e) => return prepare(e.as_bytes(), None),
        };
        if let Some(shared) = &self.shared {
            if let Some(unit) = shared.find(&text) {
                self.scans -= 1;
                if small {
                    self.slots[index] = Some((text, unit.clone()));
                }
                return Ok(unit);
            }
        }
        let unit = prepare(text.as_bytes(), Some(&text))?;
        if let Some(shared) = &self.shared {
            shared.insert(text.clone(), unit.clone());
        }
        if small {
            self.slots[index] = Some((text, unit.clone()));
        }
        Ok(unit)
    }
}

pub(crate) fn scan(source: &[u8]) -> Result<Code, String> {
    Ok(prepare(source, None)?.code)
}

fn prepare(source: &[u8], owner: Option<&Rc<String>>) -> Result<Prepared, String> {
    let (tokens, docs) = lex_units::<true>(source, true, true)
        .map_err(|e| format!("byte {} {}", e.offset, e.message))?;
    // Avoid pinning large comments or payloads for just a few names.
    let owner = owner.filter(|_| source.len() <= tokens.len().saturating_mul(12));
    let span = |text: &Rc<String>, start: usize, len: usize| -> Result<Spelling, String> {
        let end = start + len;
        text.get(start..end).ok_or("encoding")?;
        Ok(Spelling::Span {
            text: text.clone(),
            start: start as u32,
            end: end as u32,
        })
    };
    let mut globals = false;
    let prepared = super::document::prepare_all(&docs).map_err(|e| e.message)?;
    // Mano Amiga: keep every open group's prefix in one scratch vector.
    // Closing a group consumes only its suffix, leaving capacity for siblings.
    let mut active: Vec<Item> = Vec::new();
    let _ = active.try_reserve_exact(tokens.len().min(48));
    // The unit lexer rejects sources over eight times SOURCE_LIMIT. This
    // leaves room for a local plan without increasing the token's footprint.
    const _: () = assert!(SOURCE_LIMIT * 8 <= u32::MAX as usize);
    let mut stack: Vec<(usize, u32, u8)> = Vec::new();
    let empty = Code::default();
    for t in tokens {
        let tail = source.get(t.pos..).ok_or("bad token location")?;
        let kind = if let K::Document(i) = t.k {
            prepared[i].kind()
        } else {
            t.k
        };
        let spelling = match kind {
            K::Lp | K::Ls | K::Lb => {
                if stack.len() >= 64 {
                    return Err("unit nesting limit".into());
                }
                let end = match kind {
                    K::Lp => b')',
                    K::Ls => b']',
                    _ => b'}',
                };
                stack.push((active.len(), t.pos as u32, end));
                continue;
            }
            K::Rp | K::Rs | K::Rb => {
                let (offset, pos, end) = stack.pop().ok_or("unmatched close")?;
                if tail.first() != Some(&end) {
                    return Err("unbalanced unit".into());
                }
                let body = if offset == active.len() {
                    empty.clone()
                } else {
                    active.drain(offset..).collect::<Code>()
                };
                active.push(Item {
                    spelling: match end {
                        b')' => Spelling::Round(body),
                        b']' => Spelling::Square(body),
                        _ => Spelling::Brace(body),
                    },
                    pos,
                    plan: Cell::default(),
                });
                continue;
            }
            K::Var(v) if tail.starts_with(b"${") => format!(
                "${}",
                std::str::from_utf8(v).map_err(|_| "variable encoding")?
            )
            .into(),
            K::Eof => break,
            K::Semi => ";".into(),
            K::Str(raw, literal) | K::Interpolated(raw, _, literal) => {
                if matches!(t.k, K::Document(_)) {
                    // Documents have normalized bodies and a synthetic prefix.
                    match std::str::from_utf8(raw) {
                        Ok(value) => {
                            let quote = if literal == LiteralKind::Nowdoc {
                                "§"
                            } else {
                                "\""
                            };
                            format!("{quote}{value}").into()
                        }
                        Err(_) if matches!(kind, K::Str(..)) => binary(raw, literal, t.pos)?,
                        Err(_) => return Err("non UTF-8 string".into()),
                    }
                } else {
                    // Ordinary literals already have the exact prefix in source.
                    // Skip an optional binary marker and exclude the closing quote.
                    let start = usize::from(matches!(tail.first(), Some(b'b' | b'B')));
                    if let Some(text) = owner {
                        span(text, t.pos + start, raw.len() + 1)?
                    } else {
                        let token = &tail[start..start + 1 + raw.len()];
                        match std::str::from_utf8(token) {
                            Ok(value) => Spelling::Text(Rc::from(value)),
                            Err(_) => binary(raw, literal, t.pos)?,
                        }
                    }
                }
            }
            K::InlineText(raw) => {
                for spelling in ["echo".into(), Spelling::Binary(Rc::from(raw)), ";".into()] {
                    active.push(Item {
                        spelling,
                        pos: t.pos as u32,
                        plan: Cell::default(),
                    });
                }
                continue;
            }
            K::Document(_) => return Err("document source".into()),
            K::Cast(_) | K::BoolCast => {
                let size = tail.iter().position(|&x| x == b')').ok_or("invalid cast")?;
                String::from_utf8_lossy(&tail[..=size])
                    .to_ascii_lowercase()
                    .into()
            }
            K::Num(n) if n.contains(&b'_') => String::from_utf8_lossy(n).replace('_', "").into(),
            K::Name(n) | K::Num(n) => {
                globals |= n == b"global";
                if let Some(text) = owner {
                    span(text, t.pos, n.len())?
                } else {
                    Spelling::text(std::str::from_utf8(n).map_err(|_| "encoding")?)
                }
            }
            K::Var(v) => {
                // Preserve how the unit parser splits a leading double dollar.
                let size = if v.starts_with(b"$") { 1 } else { v.len() + 1 };
                if let Some(text) = owner {
                    span(text, t.pos, size)?
                } else {
                    Spelling::text(std::str::from_utf8(&tail[..size]).map_err(|_| "encoding")?)
                }
            }
            _ => punctuation(kind, tail)?,
        };
        active.push(Item {
            spelling,
            pos: t.pos as u32,
            plan: Cell::default(),
        });
    }
    if !stack.is_empty() {
        return Err("unclosed unit".into());
    }
    Ok(Prepared {
        code: active.into(),
        globals,
    })
}
pub(crate) fn decode(s: &str, double: bool) -> Result<String, String> {
    let kind = if double {
        LiteralKind::Double
    } else {
        LiteralKind::Single
    };
    let value =
        string_literal::decode(s.as_bytes(), kind, SOURCE_LIMIT, 0).map_err(|e| e.message)?;
    String::from_utf8(value.as_bytes().to_vec()).map_err(|_| "encoding".into())
}

pub(crate) fn double(s: &str) -> Result<crate::Value, String> {
    let value = string_literal::decode(s.as_bytes(), LiteralKind::Double, SOURCE_LIMIT, 0)
        .map_err(|e| e.message)?;
    Ok(crate::Value::Bytes(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collision_and_reuse() {
        let mut units = Units::default();
        let a = b"<?php echo 1;";
        let b = b"<?php echo 2;";
        let first = units.prepare(a.to_vec()).unwrap();
        let second = units.prepare(a.to_vec()).unwrap();
        assert!(Rc::ptr_eq(&first.code, &second.code));
        let changed = units.prepare(b.to_vec()).unwrap();
        assert_eq!(first.code[1].s(), "1");
        assert_eq!(changed.code[1].s(), "2");
        assert_eq!((units.scans, units.hits), (2, 1));
    }

    #[test]
    fn errors_never_train() {
        let mut units = Units::default();
        for _ in 0..2 {
            assert!(units.prepare(b"<?php (]".to_vec()).is_err());
        }
        assert_eq!((units.scans, units.hits), (2, 0));
    }

    #[test]
    fn capacity_is_bounded() {
        let mut units = Units::default();
        let mut source = Vec::with_capacity(4097);
        source.extend_from_slice(b"<?php echo 1;");
        let alive = units.prepare(source).unwrap();
        assert!(units.slots.iter().all(Option::is_none));
        for i in 0..100 {
            units
                .prepare(format!("<?php echo {i};").into_bytes())
                .unwrap();
        }
        assert_eq!(alive.code[1].s(), "1");
        assert!(units
            .slots
            .iter()
            .flatten()
            .all(|(s, _)| s.capacity() <= 4096));
    }

    #[test]
    fn global_detection_and_binary_fallback() {
        let mut units = Units::default();
        let module = units
            .prepare(b"<?php function f(){global $x;}".to_vec())
            .unwrap();
        assert!(module.globals);
        let raw = units.prepare(b"<?php echo '\xff';".to_vec()).unwrap();
        assert_eq!(raw.code[1].binary().unwrap(), &[255]);
        assert!(!raw.globals);
    }
}
