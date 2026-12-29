//! Non-mutating sequence operations on VM snapshots. Mutators prepare a
//! complete replacement before publishing it through the original binding.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sequence {
    Next,
    Prev,
    End,
    Reset,
    Fill,
    Slice,
    Reverse,
    Pop,
    Shift,
    Unshift,
    Splice,
    Join,
    Substr,
    Replace,
    RepeatKeys,
    Combine,
    Diff,
    Intersect,
    ReverseString,
    Explode,
    Find,
    FindIgnoringCase,
    ContainsValue,
    SearchValue,
    FindTail,
    FindTailAlias,
    FindTailIgnoringCase,
    FindTailFromEnd,
    Unescape,
    DivideFloat,
    ToInteger,
    Basename,
    Dirname,
    IniQuantity,
    Minimum,
    Maximum,
}
#[derive(Clone, Copy)]
pub(super) enum ArgumentType {
    Text,
    Integer,
    Boolean,
    Float,
    Array,
}

impl ArgumentType {
    pub(super) fn name(self) -> &'static [u8] {
        match self {
            Self::Text => b"string",
            Self::Integer => b"int",
            Self::Boolean => b"bool",
            Self::Float => b"float",
            Self::Array => b"array",
        }
    }

    pub(super) fn exact(self, value: &Value) -> bool {
        matches!(
            (self, value),
            (Self::Text, Value::Bytes(_))
                | (Self::Integer, Value::Int(_))
                | (Self::Boolean, Value::Bool(_))
                | (Self::Float, Value::Float(_) | Value::Int(_))
                | (Self::Array, Value::Array(_))
        )
    }

    pub(super) fn coercion(self) -> Option<return_types::ScalarCoercion> {
        if matches!(self, Self::Array) {
            return None;
        }
        Some(return_types::ScalarCoercion {
            string: matches!(self, Self::Text),
            int: matches!(self, Self::Integer),
            boolean: matches!(self, Self::Boolean),
            float: matches!(self, Self::Float),
        })
    }
}

impl Sequence {
    pub(super) fn entries() -> &'static [(&'static [u8], Self)] {
        use Sequence::*;
        &[
            (b"next", Next),
            (b"prev", Prev),
            (b"end", End),
            (b"reset", Reset),
            (b"array_fill", Fill),
            (b"array_slice", Slice),
            (b"array_reverse", Reverse),
            (b"array_pop", Pop),
            (b"array_shift", Shift),
            (b"array_unshift", Unshift),
            (b"array_splice", Splice),
            (b"implode", Join),
            (b"join", Join),
            (b"substr", Substr),
            (b"str_replace", Replace),
            (b"array_fill_keys", RepeatKeys),
            (b"array_combine", Combine),
            (b"array_diff", Diff),
            (b"array_intersect", Intersect),
            (b"strrev", ReverseString),
            (b"explode", Explode),
            (b"strpos", Find),
            (b"stripos", FindIgnoringCase),
            (b"in_array", ContainsValue),
            (b"array_search", SearchValue),
            (b"strstr", FindTail),
            (b"strchr", FindTailAlias),
            (b"stristr", FindTailIgnoringCase),
            (b"strrchr", FindTailFromEnd),
            (b"stripslashes", Unescape),
            (b"fdiv", DivideFloat),
            (b"intval", ToInteger),
            (b"basename", Basename),
            (b"dirname", Dirname),
            (b"ini_parse_quantity", IniQuantity),
            (b"min", Minimum),
            (b"max", Maximum),
        ]
    }

    pub(crate) fn named(name: &[u8]) -> Option<Self> {
        let entries = Self::entries();
        entries
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, op)| *op)
    }
    pub(super) fn signature(self) -> Option<(&'static [u8], &'static [Option<ArgumentType>])> {
        use ArgumentType::*;
        Some(match self {
            Self::ReverseString => (b"strrev", &[Some(Text)]),
            Self::Explode => (b"explode", &[Some(Text), Some(Text), Some(Integer)]),
            Self::Find => (b"strpos", &[Some(Text), Some(Text), Some(Integer)]),
            Self::FindIgnoringCase => (b"stripos", &[Some(Text), Some(Text), Some(Integer)]),
            Self::ContainsValue => (b"in_array", &[None, Some(Array), Some(Boolean)]),
            Self::SearchValue => (b"array_search", &[None, Some(Array), Some(Boolean)]),
            Self::FindTail => (b"strstr", &[Some(Text), Some(Text), Some(Boolean)]),
            Self::FindTailAlias => (b"strchr", &[Some(Text), Some(Text), Some(Boolean)]),
            Self::FindTailIgnoringCase => (b"stristr", &[Some(Text), Some(Text), Some(Boolean)]),
            Self::FindTailFromEnd => (b"strrchr", &[Some(Text), Some(Text), Some(Boolean)]),
            Self::Unescape => (b"stripslashes", &[Some(Text)]),
            Self::DivideFloat => (b"fdiv", &[Some(Float), Some(Float)]),
            Self::ToInteger => (b"intval", &[None, Some(Integer)]),
            Self::Basename => (b"basename", &[Some(Text), Some(Text)]),
            Self::Dirname => (b"dirname", &[Some(Text), Some(Integer)]),
            Self::IniQuantity => (b"ini_parse_quantity", &[Some(Text)]),
            _ => return None,
        })
    }

    pub(super) fn invalid_value(self, args: &[Value]) -> Result<Option<&'static [u8]>, Error> {
        Ok(match self {
            Self::Dirname if args.get(1).map(int).transpose()?.unwrap_or(1) < 1 => {
                Some(b"(): Argument #2 ($levels) must be greater than or equal to 1")
            }
            Self::Explode if bytes(&args[0])?.is_empty() => {
                Some(b"(): Argument #1 ($separator) must not be empty")
            }
            Self::Find | Self::FindIgnoringCase
                if args.len() == 3
                    && int(&args[2])?.unsigned_abs() > bytes(&args[0])?.len() as u64 =>
            {
                Some(b"(): Argument #3 ($offset) must be contained in argument #1 ($haystack)")
            }
            _ => None,
        })
    }

    pub(crate) fn parameter_names(self) -> Option<&'static [Option<&'static [u8]>]> {
        match self {
            Self::ReverseString | Self::Unescape => Some(&[Some(b"string")]),
            Self::DivideFloat => Some(&[Some(b"num1"), Some(b"num2")]),
            Self::ToInteger => Some(&[Some(b"value"), Some(b"base")]),
            Self::Basename => Some(&[Some(b"path"), Some(b"suffix")]),
            Self::Dirname => Some(&[Some(b"path"), Some(b"levels")]),
            Self::IniQuantity => Some(&[Some(b"shorthand")]),
            Self::FindTail
            | Self::FindTailAlias
            | Self::FindTailIgnoringCase
            | Self::FindTailFromEnd => {
                Some(&[Some(b"haystack"), Some(b"needle"), Some(b"before_needle")])
            }
            Self::Explode => Some(&[Some(b"separator"), Some(b"string"), Some(b"limit")]),
            Self::Find | Self::FindIgnoringCase => {
                Some(&[Some(b"haystack"), Some(b"needle"), Some(b"offset")])
            }
            Self::ContainsValue | Self::SearchValue => {
                Some(&[Some(b"needle"), Some(b"haystack"), Some(b"strict")])
            }
            _ => None,
        }
    }
    pub(crate) fn required_parameters(self) -> usize {
        if matches!(
            self,
            Self::ReverseString
                | Self::Unescape
                | Self::ToInteger
                | Self::Basename
                | Self::Dirname
                | Self::IniQuantity
        ) {
            1
        } else {
            2
        }
    }
    pub(super) fn searches_values(self) -> bool {
        matches!(self, Self::ContainsValue | Self::SearchValue)
    }
    pub(crate) fn moves_cursor(self) -> bool {
        matches!(self, Self::Next | Self::Prev | Self::Reset | Self::End)
    }
    pub(crate) fn mutates(self) -> bool {
        self.moves_cursor()
            || matches!(self, Self::Pop | Self::Shift | Self::Unshift | Self::Splice)
    }
    pub(crate) fn accepts(self, argc: usize) -> bool {
        use Sequence::*;
        match self {
            Diff | Intersect => argc <= MAX_ARGS,
            Fill | Replace => argc == 3,
            Combine | RepeatKeys | DivideFloat => argc == 2,
            Slice | Splice => (2..=4).contains(&argc),
            Reverse | Join | ToInteger | Basename | Dirname => (1..=2).contains(&argc),
            IniQuantity | Minimum | Maximum => argc == 1,
            Substr => (1..=3).contains(&argc),
            Unshift => (1..=MAX_ARGS).contains(&argc),
            Next | Prev | End | Reset => (1..=2).contains(&argc),
            Pop | Shift | ReverseString | Unescape => argc == 1,
            Explode | Find | FindIgnoringCase | ContainsValue | SearchValue | FindTail
            | FindTailAlias | FindTailIgnoringCase | FindTailFromEnd => (2..=3).contains(&argc),
        }
    }
}
fn int(v: &Value) -> Result<i64, Error> {
    if let Value::Int(n) = v {
        Ok(*n)
    } else {
        Err(Error::UnsupportedOperands)
    }
}
fn float(value: &Value) -> Result<f64, Error> {
    match value {
        Value::Int(number) => Ok(*number as f64),
        Value::Float(number) => Ok(*number),
        _ => Err(Error::UnsupportedOperands),
    }
}

fn integer_with_base(input: &[u8], requested_base: i64) -> i64 {
    let mut digits = input.trim_ascii_start();
    let negative = digits.first() == Some(&b'-');
    if matches!(digits.first(), Some(b'+' | b'-')) {
        digits = &digits[1..];
    }
    let mut base = requested_base as u64;
    if base == 0 {
        base = match digits {
            [b'0', b'x' | b'X', ..] => 16,
            [b'0', b'b' | b'B', ..] => 2,
            [b'0', ..] => 8,
            _ => 10,
        }
    }
    if !matches!(base, 2..=36) {
        return 0;
    }
    if matches!(
        (base, digits),
        (16, [b'0', b'x' | b'X', ..]) | (2, [b'0', b'b' | b'B', ..])
    ) {
        digits = &digits[2..];
    }
    let cap = i64::MAX as u64 + u64::from(negative);
    let mut magnitude = 0u64;
    for &digit in digits {
        let Some(digit) = char::from(digit).to_digit(base as u32) else {
            break;
        };
        magnitude = magnitude
            .saturating_mul(base)
            .saturating_add(u64::from(digit))
            .min(cap);
    }
    if negative {
        (magnitude as i64).wrapping_neg()
    } else {
        magnitude as i64
    }
}

fn bytes(v: &Value) -> Result<&[u8], Error> {
    if let Value::Bytes(s) = v {
        Ok(s.as_bytes())
    } else {
        Err(Error::UnsupportedOperands)
    }
}
fn array(v: &Value) -> Result<&PhpArray, Error> {
    if let Value::Array(a) = v {
        Ok(a)
    } else {
        Err(Error::UnsupportedOperands)
    }
}
pub(super) fn window(n: usize, start: i64, len: Option<&Value>) -> Result<std::ops::Range<usize>, Error> {
    let lo = if start < 0 {
        n.saturating_sub(start.unsigned_abs() as usize)
    } else {
        n.min(start as usize)
    };
    let hi = match len {
        None | Some(Value::Null) => n,
        Some(v) => {
            let m = int(v)?;
            if m < 0 {
                n.saturating_sub(m.unsigned_abs() as usize)
            } else {
                lo.saturating_add(m as usize).min(n)
            }
        }
    };
    Ok(lo..hi.max(lo))
}
fn put(out: &mut PhpArray, key: Option<ArrayKey>, v: &Value) -> Result<(), Error> {
    if let Some(k) = key {
        out.set(k, v.share()).map_err(|(e, _)| e)?;
    } else {
        out.append(v.share()).map_err(|(e, _)| e)?;
    }
    Ok(())
}
fn charge(work: &mut usize, n: usize) -> Result<(), Error> {
    *work = work.checked_sub(n).ok_or(Error::ResourceLimit)?;
    Ok(())
}
fn text(v: &Value, limit: usize, work: &mut usize) -> Result<ByteString, Error> {
    let Value::Bytes(b) = scalar_cast::apply(CastKind::String, v, limit, work)? else {
        return Err(Error::UnsupportedOperands);
    };
    Ok(b)
}
fn replace(
    v: &Value,
    find: &[u8],
    by: &[u8],
    limit: usize,
    work: &mut usize,
) -> Result<Value, Error> {
    let s = text(v, limit, work)?;
    let mut rest = s.as_bytes();
    if find.is_empty() {
        return Ok(Value::Bytes(s));
    }
    let mut buf = Vec::new();
    while rest.len() >= find.len() {
        charge(work, find.len())?;
        let take = if rest.starts_with(find) {
            charge(work, by.len())?;
            append_output(&mut buf, by, limit)?;
            find.len()
        } else {
            append_output(&mut buf, &rest[..1], limit)?;
            1
        };
        rest = &rest[take..];
    }
    append_output(&mut buf, rest, limit)?;
    Ok(Value::Bytes(ByteString::from_bytes(&buf, limit)?))
}
fn find_bytes(
    haystack: &[u8],
    needle: &[u8],
    folded: bool,
    work: &mut usize,
) -> Result<Option<usize>, Error> {
    if needle.is_empty() {
        return Ok(Some(0));
    }
    for (offset, window) in haystack.windows(needle.len()).enumerate() {
        charge(work, needle.len())?;
        if if folded {
            window.eq_ignore_ascii_case(needle)
        } else {
            window == needle
        } {
            return Ok(Some(offset));
        }
    }
    Ok(None)
}

fn split(
    separator: &[u8],
    value: &[u8],
    count: i64,
    out: &mut PhpArray,
    limit: usize,
    work: &mut usize,
) -> Result<(), Error> {
    if separator.is_empty() {
        return Err(Error::UnsupportedOperands);
    }
    // Negative limits omit the last N fields. Count delimiters without
    // allocating the unwanted fields, then materialize the retained prefix.
    let skip = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
    let max_parts = if count < 0 {
        let mut rest = value;
        let mut total = 1usize;
        while let Some(index) = find_bytes(rest, separator, false, work)? {
            total += 1;
            rest = &rest[index + separator.len()..];
        }
        total.saturating_sub(skip)
    } else {
        skip.max(1)
    };
    let mut rest = value;
    for part in 0..max_parts {
        let found = if count < 0 || part + 1 < max_parts {
            find_bytes(rest, separator, false, work)?
        } else {
            None
        };
        let field = &rest[..found.unwrap_or(rest.len())];
        charge(work, 1 + field.len())?;
        out.append(Value::Bytes(ByteString::from_bytes(field, limit)?))
            .map_err(|(error, _)| error)?;
        let Some(index) = found else { break };
        rest = &rest[index + separator.len()..];
    }
    Ok(())
}

fn search(
    needle: &Value,
    haystack: &PhpArray,
    strict: bool,
    key: bool,
    heap: &Heap,
    limit: usize,
    work: &mut usize,
) -> Result<Value, Error> {
    let op = if strict { Op::StrictEq } else { Op::LooseEq };
    for position in 0..haystack.len() {
        let (index, candidate) = haystack.entry(position).ok_or(Error::InvalidProgram)?;
        let candidate = heap.dereference(candidate)?;
        let cost = |value: &Value| {
            if let Value::Bytes(s) = value {
                s.len()
            } else {
                0
            }
        };
        charge(work, 1 + cost(needle) + cost(candidate))?;
        let eq = if array_compare::applies_with_heap(op, needle, candidate) {
            array_compare::compare_with_heap(op, needle, candidate, work, limit, heap)?
        } else if strict_array::applies(op, needle, candidate) {
            strict_array::compare(op, needle, candidate, work)?
        } else {
            binary(op, needle, candidate, limit)?
        };
        if matches!(eq, Value::Bool(true)) {
            return if !key {
                Ok(Value::Bool(true))
            } else if let Some(index) = index.as_int() {
                Ok(Value::Int(index))
            } else {
                let bytes = index.as_bytes().ok_or(Error::InvalidProgram)?;
                charge(work, bytes.len())?;
                Ok(Value::Bytes(ByteString::from_bytes(bytes, limit)?))
            };
        }
    }
    Ok(Value::Bool(false))
}
fn strip_trailing_slashes(path: &[u8]) -> &[u8] {
    let end = path
        .iter()
        .rposition(|&byte| byte != b'/')
        .map_or(0, |index| index + 1);
    &path[..end]
}

fn dirname(mut path: &[u8], mut levels: i64) -> &[u8] {
    while levels > 0 {
        if path.is_empty() {
            return path;
        }
        let trimmed = strip_trailing_slashes(path);
        if trimmed.is_empty() {
            return b"/";
        }
        let Some(last_separator) = trimmed.iter().rposition(|&byte| byte == b'/') else {
            return b".";
        };
        path = strip_trailing_slashes(&trimmed[..last_separator]);
        if path.is_empty() {
            return b"/";
        }
        levels -= 1;
    }
    path
}

pub(super) fn apply(
    op: Sequence,
    args: &[Value],
    mode: ArrayMode,
    limit: usize,
    work: &mut usize,
    heap: &Heap,
) -> Result<(Value, Option<Value>), Error> {
    use Sequence::*;
    let mut out = empty_array(mode);
    let first = args.first().ok_or(Error::ArgumentCount)?;
    match op {
        ReverseString => {
            let value = bytes(first)?;
            charge(work, value.len())?;
            let mut reversed = Vec::new();
            crate::memory::reserve(&mut reversed, value.len(), limit)?;
            reversed.extend(value.iter().rev().copied());
            return Ok((
                Value::Bytes(ByteString::from_bytes(&reversed, limit)?),
                None,
            ));
        }
        Unescape => {
            let value = bytes(first)?;
            charge(work, value.len())?;
            let mut result = Vec::new();
            crate::memory::reserve(&mut result, value.len(), limit)?;
            let mut input = value.iter().copied();
            while let Some(byte) = input.next() {
                if byte == b'\\' {
                    if let Some(escaped) = input.next() {
                        result.push(if escaped == b'0' { 0 } else { escaped });
                    }
                } else {
                    result.push(byte);
                }
            }
            return Ok((Value::Bytes(ByteString::from_bytes(&result, limit)?), None));
        }
        DivideFloat => {
            return Ok((Value::Float(float(first)? / float(&args[1])?), None));
        }
        ToInteger => {
            let base = args.get(1).map(int).transpose()?.unwrap_or(10);
            if let Value::Bytes(text) = first {
                if base != 10 {
                    let raw = text.as_bytes();
                    charge(work, raw.len())?;
                    return Ok((Value::Int(integer_with_base(raw, base)), None));
                }
            }
            return Ok((scalar_cast::apply(CastKind::Int, first, limit, work)?, None));
        }
        Basename | Dirname => {
            let path = bytes(first)?;
            charge(work, path.len().checked_add(1).ok_or(Error::ResourceLimit)?)?;
            let path = if op == Basename {
                let mut name = strip_trailing_slashes(path);
                name = name.rsplit(|&byte| byte == b'/').next().unwrap_or_default();
                let suffix = args.get(1).map(bytes).transpose()?.unwrap_or_default();
                charge(work, suffix.len())?;
                if suffix.len() < name.len() {
                    name = name.strip_suffix(suffix).unwrap_or(name);
                }
                name
            } else {
                let levels = args.get(1).map(int).transpose()?.unwrap_or(1);
                dirname(path, levels)
            };
            return Ok((Value::Bytes(ByteString::from_bytes(path, limit)?), None));
        }
        Minimum | Maximum => {
            let values = array(first)?;
            let values = if values.len() == 1 {
                let (_, value) = values.entry(0).ok_or(Error::InvalidProgram)?;
                array(heap.dereference(value)?)?
            } else {
                values
            };
            let (_, first) = values.entry(0).ok_or(Error::ArgumentCount)?;
            let mut best = heap.dereference(first)?;
            for index in 1..values.len() {
                let (_, value) = values.entry(index).ok_or(Error::InvalidProgram)?;
                let value = heap.dereference(value)?;
                let both_numbers = matches!(value, Value::Int(_) | Value::Float(_))
                    && matches!(best, Value::Int(_) | Value::Float(_));
                let unordered = both_numbers
                    && [best, value]
                        .iter()
                        .any(|v| matches!(v, Value::Float(f) if f.is_nan()));
                let Value::Int(order) = array_compare::compare_with_heap(
                    Op::Spaceship,
                    best,
                    value,
                    work,
                    limit,
                    heap,
                )?
                else {
                    return Err(Error::InvalidProgram);
                };
                if unordered || if op == Minimum { order >= 0 } else { order < 0 } {
                    best = value;
                }
            }
            return Ok((best.share(), None));
        }
        IniQuantity => return Err(Error::InvalidProgram),
        FindTail | FindTailAlias | FindTailIgnoringCase | FindTailFromEnd => {
            let haystack = bytes(first)?;
            let needle = bytes(&args[1])?;
            let before = args.get(2).map(truth).transpose()?.unwrap_or(false);
            let position = if op == FindTailFromEnd {
                charge(work, haystack.len())?;
                let byte = needle.first().copied().unwrap_or(0);
                haystack.iter().rposition(|&candidate| candidate == byte)
            } else {
                find_bytes(haystack, needle, op == FindTailIgnoringCase, work)?
            };
            let Some(position) = position else {
                return Ok((Value::Bool(false), None));
            };
            let tail = if before {
                &haystack[..position]
            } else {
                &haystack[position..]
            };
            charge(work, tail.len())?;
            return Ok((Value::Bytes(ByteString::from_bytes(tail, limit)?), None));
        }
        Explode => {
            let count = args.get(2).map(int).transpose()?.unwrap_or(i64::MAX);
            split(
                bytes(first)?,
                bytes(&args[1])?,
                count,
                &mut out,
                limit,
                work,
            )?;
            return Ok((Value::Array(out), None));
        }
        Find | FindIgnoringCase => {
            let (haystack, needle) = (bytes(first)?, bytes(&args[1])?);
            let offset = args.get(2).map(int).transpose()?.unwrap_or_default();
            let magnitude =
                usize::try_from(offset.unsigned_abs()).map_err(|_| Error::UnsupportedOperands)?;
            if magnitude > haystack.len() {
                return Err(Error::UnsupportedOperands);
            }
            let from = if offset < 0 {
                haystack.len() - magnitude
            } else {
                magnitude
            };
            let value = match find_bytes(&haystack[from..], needle, op == FindIgnoringCase, work)? {
                Some(pos) => Value::Int((from + pos) as i64),
                None => Value::Bool(false),
            };
            return Ok((value, None));
        }
        ContainsValue | SearchValue => {
            let strict = args.get(2).map(truth).transpose()?.unwrap_or(false);
            let result = search(
                first,
                array(&args[1])?,
                strict,
                op == SearchValue,
                heap,
                limit,
                work,
            )?;
            return Ok((result, None));
        }
        Next | Prev | End | Reset => {
            let root = array(first)?;
            let key = args.get(1).map(array_key).transpose()?;
            let mut target = match &key {
                None => root.share(),
                Some(k) => {
                    // Updating a child may separate the containing array.
                    charge(work, root.len())?;
                    array(root.get(k).ok_or(Error::MissingArrayKey)?)?.share()
                }
            };
            let len = target.len();
            let old = target.cursor();
            let pos = match op {
                Next => old.saturating_add(1),
                Prev if old < len => old.checked_sub(1).unwrap_or(len),
                Prev => len,
                End => len.saturating_sub(1),
                Reset => 0,
                _ => return Err(Error::InvalidProgram),
            };
            target.seek(pos);
            let result = match target.value_at(target.cursor()) {
                None => Value::Bool(false),
                Some(v) => v.share(),
            };
            let replacement = if let Some(k) = key {
                let mut copy = root.share();
                copy.set(k, Value::Array(target)).map_err(|(e, _)| e)?;
                copy
            } else {
                target
            };
            return Ok((result, Some(Value::Array(replacement))));
        }
        Diff | Intersect => {
            let a = array(first)?;
            for other in &args[1..] {
                array(other)?;
            }
            for i in 0..a.len() {
                let (key, v) = a.entry(i).ok_or(Error::InvalidProgram)?;
                let needle = text(v, limit, work)?;
                charge(work, 1 + key.as_bytes().map_or(0, |b| b.len()))?;
                let mut keep = true;
                for other in &args[1..] {
                    let other = array(other)?;
                    let mut found = false;
                    for j in 0..other.len() {
                        let candidate =
                            text(other.entry(j).ok_or(Error::InvalidProgram)?.1, limit, work)?;
                        charge(work, 1 + candidate.len().min(needle.len()))?;
                        if candidate.as_bytes() == needle.as_bytes() {
                            found = true;
                            break;
                        }
                    }
                    if found != (op == Intersect) {
                        keep = false;
                        break;
                    }
                }
                if keep {
                    put(&mut out, Some(key), v)?;
                }
            }
        }
        Fill => {
            let start = int(first)?;
            let count = usize::try_from(int(&args[1])?).map_err(|_| Error::UnsupportedOperands)?;
            if count > ARRAY_ENTRIES {
                return Err(Error::ResourceLimit);
            }
            charge(work, count)?;
            for i in 0..count {
                let key = start.checked_add(i as i64).ok_or(Error::ResourceLimit)?;
                put(&mut out, Some(ArrayKey::int(key)), &args[2])?;
            }
        }
        Substr => {
            let s = bytes(first)?;
            let r = window(
                s.len(),
                int(args.get(1).ok_or(Error::ArgumentCount)?)?,
                args.get(2),
            )?;
            charge(work, r.len())?;
            return Ok((Value::Bytes(ByteString::from_bytes(&s[r], limit)?), None));
        }
        Join => {
            let a = array(args.last().ok_or(Error::ArgumentCount)?)?;
            let sep = if args.len() == 2 { bytes(first)? } else { b"" };
            let mut buf = Vec::new();
            for i in 0..a.len() {
                let (_, v) = a.entry(i).ok_or(Error::InvalidProgram)?;
                let b = text(v, limit, work)?;
                charge(work, 1 + b.len())?;
                if i > 0 {
                    charge(work, sep.len())?;
                    append_output(&mut buf, sep, limit)?;
                }
                append_output(&mut buf, b.as_bytes(), limit)?;
            }
            return Ok((Value::Bytes(ByteString::from_bytes(&buf, limit)?), None));
        }
        Replace => {
            let search = bytes(first)?;
            let by = bytes(&args[1])?;
            if let Value::Array(a) = &args[2] {
                charge(work, a.len())?;
                for i in 0..a.len() {
                    let (key, v) = a.entry(i).ok_or(Error::InvalidProgram)?;
                    let result = replace(v, search, by, limit, work)?;
                    put(&mut out, Some(key), &result)?;
                }
            } else {
                return Ok((replace(&args[2], search, by, limit, work)?, None));
            }
        }
        Combine | RepeatKeys => {
            let keys = array(first)?;
            let vals = if op == Combine {
                let a = array(&args[1])?;
                if a.len() != keys.len() {
                    return Err(Error::UnsupportedOperands);
                }
                Some(a)
            } else {
                None
            };
            charge(work, keys.len())?;
            for i in 0..keys.len() {
                let (_, v) = keys.entry(i).ok_or(Error::InvalidProgram)?;
                let key = if let Value::Int(n) = v {
                    ArrayKey::int(*n)
                } else {
                    let s = text(v, limit, work)?;
                    charge(work, s.len())?;
                    ArrayKey::bytes(s.as_bytes())
                };
                let value = if let Some(a) = vals {
                    a.entry(i).ok_or(Error::InvalidProgram)?.1
                } else {
                    &args[1]
                };
                put(&mut out, Some(key), value)?;
            }
        }
        _ => {
            let a = array(first)?;
            let n = a.len();
            charge(work, n)?;
            if op == Pop {
                let mut copy = a.share();
                let last = copy.pop_last()?;
                return Ok((last, Some(Value::Array(copy))));
            }
            let mut removed = empty_array(mode);
            let mut value = Value::Null;
            let range = match op {
                Slice | Splice => window(n, int(&args[1])?, args.get(2))?,
                Shift => 0..1,
                _ => 0..0,
            };
            let preserve = match op {
                Slice => args.get(3),
                Reverse => args.get(1),
                _ => None,
            };
            let keep = match preserve {
                None => false,
                Some(Value::Bool(b)) => *b,
                _ => return Err(Error::UnsupportedOperands),
            };
            if op == Unshift {
                for v in &args[1..] {
                    put(&mut out, None, v)?;
                }
            }
            for pos in 0..=n {
                if op == Splice && pos == range.start {
                    if let Some(rep) = args.get(3) {
                        match rep {
                            Value::Array(r) => {
                                charge(work, r.len())?;
                                for j in 0..r.len() {
                                    put(
                                        &mut out,
                                        None,
                                        r.entry(j).ok_or(Error::InvalidProgram)?.1,
                                    )?;
                                }
                            }
                            Value::Null => {}
                            v => put(&mut out, None, v)?,
                        }
                    }
                }
                if pos == n {
                    break;
                }
                let i = if op == Reverse { n - 1 - pos } else { pos };
                let (k, v) = a.entry(i).ok_or(Error::InvalidProgram)?;
                if let Some(b) = k.as_bytes() {
                    charge(work, b.len())?;
                }
                let key = (keep || k.as_int().is_none()).then_some(k);
                if range.contains(&i) && op.mutates() {
                    if op == Splice {
                        put(&mut removed, key, v)?;
                    } else {
                        value = v.share();
                    }
                } else if op != Slice || range.contains(&i) {
                    put(&mut out, key, v)?;
                }
            }
            if op.mutates() {
                if op == Unshift {
                    value = Value::Int(out.len() as i64)
                }
                if op == Splice {
                    value = Value::Array(removed)
                }
                return Ok((value, Some(Value::Array(out))));
            }
        }
    }
    Ok((Value::Array(out), None))
}
