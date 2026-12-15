//! Complete ASCII decimal tokens in PHP strings, not source-language literals.
//! Arithmetic can request a leading decimal token. Other callers require a complete string.
#[derive(Clone, Copy, Debug)]
pub(super) enum NumericString { Int(i64), Float { value: f64, overflow: i8 } }
impl NumericString {
    pub(super) fn float(self) -> f64 { match self { Self::Int(x) => x as f64, Self::Float { value, .. } => value } }
}
fn whitespace(b: u8) -> bool { matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) }
fn digits(s: &[u8], mut i: usize) -> usize {
    while s.get(i).is_some_and(u8::is_ascii_digit) { i += 1; }
    i
}
pub(super) fn classify(raw: &[u8]) -> Option<NumericString> {
    scan(raw, false).map(|(number, _)| number)
}

pub(super) fn classify_arithmetic(raw: &[u8]) -> Option<(NumericString, bool)> {
    scan(raw, true)
}

fn scan(raw: &[u8], allow_prefix: bool) -> Option<(NumericString, bool)> {
    let start = raw.iter().position(|b| !whitespace(*b))?;
    let end = raw.iter().rposition(|b| !whitespace(*b))? + 1;
    let s = &raw[start..end];
    let negative = s.first() == Some(&b'-');
    let begin = if matches!(s.first(), Some(b'+' | b'-')) { 1 } else { 0 };
    let integer_end = digits(s, begin);
    let significant = s[begin..integer_end].iter().skip_while(|&&b| b == b'0').count();
    let mut i = integer_end;
    let mut decimal = false;
    if s.get(i) == Some(&b'.') {
        decimal = true;
        i += 1;
        let after_dot = i;
        i = digits(s, i);
        if integer_end == begin && i == after_dot { return None; }
    } else if integer_end == begin { return None; }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        let marker = i;
        i += 1;
        if matches!(s.get(i), Some(b'+' | b'-')) { i += 1; }
        let exponent = i;
        i = digits(s, i);
        if i == exponent {
            i = marker;
        } else {
            decimal = true;
        }
    }
    let trailing = i != s.len();
    if trailing && !allow_prefix { return None; }
    let text = std::str::from_utf8(&s[..i]).ok()?;
    if !decimal {
        if let Ok(n) = text.parse::<i64>() {
            // Zend's signed minimum check includes trailing whitespace in its
            // lexical boundary check; retain the observed 8.4 64-bit behavior.
            if n != i64::MIN || (end == raw.len() && !trailing) { return Some((NumericString::Int(n), trailing)); }
        }
    }
    let overflow = if !decimal || significant >= 20 { if negative { -1 } else { 1 } } else { 0 };
    Some((NumericString::Float { value: text.parse::<f64>().ok()?, overflow }, trailing))
}
