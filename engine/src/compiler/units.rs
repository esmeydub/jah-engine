//! Owned, paired token trees for separately loaded units. A request may
//! release the source after scanning while method bodies remain callable.
use super::{lex_units, string_literal, LiteralKind, K, SOURCE_LIMIT};
use std::rc::Rc;

pub(crate) type Code = Rc<[Item]>;
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub spelling: String,
    pub binary: Option<Rc<[u8]>>,
    pub body: Code,
    pub pos: usize,
}
impl Item {
    pub fn s(&self) -> &str {
        &self.spelling
    }
}
pub(crate) fn scan(source: &[u8]) -> Result<Code, String> {
    let (tokens, docs) = lex_units(source, true, true, true)
        .map_err(|e| format!("byte {} {}", e.offset, e.message))?;
    let prepared = super::document::prepare_all(&docs).map_err(|e| e.message)?;
    let mut active = Vec::new();
    let mut stack: Vec<(Vec<Item>, usize, &str, &str)> = Vec::new();
    for t in tokens {
        let tail = source.get(t.pos..).ok_or("bad token location")?;
        let kind = if let K::Document(i) = t.k {
            prepared[i].kind()
        } else {
            t.k
        };
        let mut binary = None;
        let mut spelling = match kind {
            K::Str(raw, kind) if std::str::from_utf8(raw).is_err() => {
                let decoded = string_literal::decode(raw, kind, SOURCE_LIMIT, t.pos)
                    .map_err(|e| e.message)?;
                binary = Some(Rc::from(decoded.as_bytes()));
                String::from("'")
            }
            K::Var(v) if tail.starts_with(b"${") => format!(
                "${}",
                std::str::from_utf8(v).map_err(|_| "variable encoding")?
            ),
            K::Eof => break,
            K::Ls if tail.starts_with(b"#[") => "[".into(),
            K::Semi => ";".into(),
            K::Str(raw, kind) | K::Interpolated(raw, _, kind) => {
                let quote = if kind == LiteralKind::Nowdoc {
                    "§"
                } else if kind == LiteralKind::Single {
                    "'"
                } else {
                    "\""
                };
                format!(
                    "{quote}{}",
                    std::str::from_utf8(raw).map_err(|_| "non UTF-8 string")?
                )
            }
            K::InlineText(raw) => {
                for (spelling, binary) in [("echo", None), ("'", Some(Rc::from(raw))), (";", None)]
                {
                    active.push(Item {
                        spelling: spelling.into(),
                        pos: t.pos,
                        body: Code::default(),
                        binary,
                    });
                }
                continue;
            }
            K::Document(_) => return Err("document source".into()),
            K::Cast(_) | K::BoolCast => {
                let size = tail.iter().position(|&x| x == b')').ok_or("invalid cast")?;
                String::from_utf8_lossy(&tail[..=size]).to_ascii_lowercase()
            }
            K::Num(n) => String::from_utf8_lossy(n).replace('_', ""),
            _ => {
                let size = if tail.first().is_some_and(|&b| super::ident(b) || b == b'$') {
                    1 + tail[1..]
                        .iter()
                        .take_while(|&&b| super::ident_more(b))
                        .count()
                } else {
                    [
                        "?->", "===", "!==", "...", "??=", "<=>", "->", "::", "=>", "||", "&&",
                        "<=", ">=", "!=", "==", "??", ".=", "+=", "-=", "++", "--", "**", "<<",
                        ">>", "<>", "*=", "/=",
                    ]
                    .into_iter()
                    .find(|s| tail.starts_with(s.as_bytes()))
                    .map_or(1, str::len)
                };
                std::str::from_utf8(tail.get(..size).ok_or("bad token")?)
                    .map_err(|_| "encoding")?
                    .to_owned()
            }
        };
        let mut pos = t.pos;
        let mut body = Code::default();
        match spelling.as_str() {
            "(" | "[" | "{" => {
                if stack.len() >= 64 {
                    return Err("unit nesting limit".into());
                }
                let (start, end) = match spelling.as_str() {
                    "(" => ("(", ")"),
                    "[" => ("[", "]"),
                    _ => ("{", "}"),
                };
                stack.push((std::mem::take(&mut active), pos, start, end));
                continue;
            }
            ")" | "]" | "}" => {
                let (parent, at, start, end) = stack.pop().ok_or("unmatched close")?;
                if spelling != end {
                    return Err("unbalanced unit".into());
                }
                body = active.into();
                active = parent;
                pos = at;
                spelling = start.into();
            }
            _ => {}
        }
        active.push(Item {
            binary,
            spelling,
            body,
            pos,
        });
    }
    if !stack.is_empty() {
        return Err("unclosed unit".into());
    }
    Ok(active.into())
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
