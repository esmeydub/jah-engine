//! Retain evaluated operands when a generator suspends inside an expression.
//! Resumption applies only the pending operations and never replays a prefix.
use super::*;

enum Finish {
    Discard,
    Assign(Code),
    Return,
    Echo,
}

enum Callable {
    Named(String, Option<u32>),
    Value(V),
    Method(V, String),
    Construct(String),
}

enum Operation {
    YieldValue(Option<V>),
    YieldKey(Code),
    LogicalRight { op: Logical, right: Code },
    LogicalValue(Logical, bool),
    DelegateValue,
    Call {
        target: Callable,
        prepared: Vec<V>,
        tail: std::vec::IntoIter<Code>,
    },
    BinaryLeft {
        op: String,
        left: V,
    },
    BinaryRight {
        op: String,
        right: Code,
    },
    Array {
        prepared: PhpArray,
        tail: std::vec::IntoIter<Code>,
        entry: ArrayEntry,
    },
}

#[derive(Clone, Copy)]
enum Logical { Or, Xor, And }

impl Logical {
    fn split(tokens: &Tokens) -> Option<(usize, Self)> {
        for (word, operator) in [("or", Self::Or), ("xor", Self::Xor), ("and", Self::And)] {
            if let Some(index) = tokens.iter().rposition(|token| token.s().eq_ignore_ascii_case(word)) {
                if index != 0 && index + 1 < tokens.len()
                    && !matches!(s(tokens, index - 1), "::" | "->" | "?->")
                {
                    return Some((index, operator));
                }
            }
        }
        None
    }

    fn short_circuit(self, left: bool) -> bool {
        matches!((self, left), (Self::Or, true) | (Self::And, false))
    }

    fn value(self, left: bool, right: bool) -> V {
        V::Bool(match self {
            Self::Or => left || right,
            Self::Xor => left != right,
            Self::And => left && right,
        })
    }
}

enum ArrayEntry {
    Append,
    Spread,
    Key(Key),
    ResolveKey(Code),
}

enum ArrayProgress {
    Complete(PhpArray),
    Suspend(Code, Operation),
}

pub(super) struct Resume {
    finish: Finish,
    operations: Vec<Operation>,
}

pub(super) enum Resumed {
    Leaf(Code, Resume),
    Complete,
    Return(V),
    Yield(Option<V>, V, Resume),
    Delegate(V, Resume),
}

impl Resume {
    pub(super) fn roots<'a>(&'a self, roots: &mut Vec<&'a V>) {
        for op in &self.operations {
            match op {
                Operation::BinaryLeft { left, .. } => roots.push(left),
                Operation::Call {
                    target, prepared, ..
                } => {
                    if let Callable::Value(value) | Callable::Method(value, _) = target {
                        roots.push(value);
                    }
                    roots.extend(prepared);
                }
                Operation::Array { prepared, .. } => {
                    roots.extend(
                        (0..prepared.len())
                            .filter_map(|i| prepared.entry(i).map(|(_, value)| value)),
                    );
                }
                Operation::YieldValue(key) => roots.extend(key.iter()),
                Operation::BinaryRight { .. } | Operation::DelegateValue | Operation::YieldKey(_)
                | Operation::LogicalRight { .. } | Operation::LogicalValue(..) => {}
            }
        }
    }
}

fn contains_yield(tokens: &Tokens) -> bool {
    let Some(first) = tokens.first() else { return false };
    let plan = first.plan.get();
    if let Some(yields) = plan.yields(tokens.len()) {
        return yields;
    }
    let result = tokens.iter().enumerate().any(|(index, token)| {
        token.s() == "yield" && !matches!(s(tokens, index.wrapping_sub(1)), "->" | "?->" | "::")
            || matches!(token.s(), "(" | "[") && contains_yield(token.body())
    });
    first.plan.set(first.plan.get().with_yield(tokens.len(), result));
    result
}

// Each unparenthesized yield can claim one arrow at its lexical level.
// An arrow left over at array-entry level separates the key from the value.
pub(super) fn yield_arrow(tokens: &Tokens, depth: usize) -> Option<usize> {
    let mut pending = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token.s() {
            "yield" if s(tokens, index + 1) != "from"
                && !matches!(s(tokens, index.wrapping_sub(1)), "->" | "?->" | "::") => pending += 1,
            "=>" if pending == depth => return Some(index),
            "=>" => pending = pending.saturating_sub(1),
            _ => {}
        }
    }
    None
}

impl Request {
    pub(super) fn prepare_suspended_expression(
        &mut self,
        frame: &mut Frame,
        stmt: &Tokens,
    ) -> R<Option<(Code, Resume)>> {
        if !contains_yield(stmt) {
            return Ok(None);
        }
        let (expr, finish) = match s(stmt, 0) {
            "return" => (&stmt[1..], Finish::Return),
            "echo" | "print" => (&stmt[1..], Finish::Echo),
            "yield" => (stmt, Finish::Discard),
            _ => {
                if let Ok(eq) = seek(stmt, "=") {
                    (&stmt[eq + 1..], Finish::Assign(Rc::from(&stmt[..eq])))
                } else {
                    (stmt, Finish::Discard)
                }
            }
        };
        if s(expr, 0) == "yield" && Logical::split(expr).is_none()
            && !contains_yield(&expr[1..]) && !matches!(finish, Finish::Echo)
        {
            return Ok(None);
        }
        let mut operations = Vec::new();
        let leaf = self.suspended_operand(frame, expr, &mut operations, 0)?;
        Ok(Some((leaf, Resume { finish, operations })))
    }

    fn suspended_operand(
        &mut self,
        frame: &mut Frame,
        expr: &Tokens,
        operations: &mut Vec<Operation>,
        depth: usize,
    ) -> R<Code> {
        if depth >= 32 {
            return Err("suspended expression nesting limit".into());
        }
        self.work = self
            .work
            .checked_sub(expr.len().saturating_add(1))
            .ok_or("suspended expression work limit")?;
        if let Some((index, op)) = Logical::split(expr) {
            let left = &expr[..index];
            if contains_yield(left) {
                operations.push(Operation::LogicalRight { op, right: Rc::from(&expr[index + 1..]) });
                return self.suspended_operand(frame, left, operations, depth + 1);
            }
        }
        if s(expr, 0) == "yield" {
            let tail = &expr[1..];
            if !contains_yield(tail) {
                return Ok(Rc::from(expr));
            }
            if s(tail, 0) == "from" {
                operations.push(Operation::DelegateValue);
                return self.suspended_operand(frame, &tail[1..], operations, depth + 1);
            }
            if let Some(split) = yield_arrow(expr, 1) {
                let (key, value) = (&expr[1..split], &expr[split + 1..]);
                if contains_yield(key) {
                    operations.push(Operation::YieldKey(Rc::from(value)));
                    return self.suspended_operand(frame, key, operations, depth + 1);
                }
                let key = self.eval(frame, key)?;
                operations.push(Operation::YieldValue(Some(key)));
                return self.suspended_operand(frame, value, operations, depth + 1);
            }
            operations.push(Operation::YieldValue(None));
            return self.suspended_operand(frame, tail, operations, depth + 1);
        }
        if let [group] = expr {
            if group.s() == "(" {
                return self.suspended_operand(frame, group.body(), operations, depth + 1);
            }
            if group.s() == "[" {
                let tail = parts(group.body()).map(Rc::from).collect::<Vec<Code>>().into_iter();
                if let ArrayProgress::Suspend(operand, pending) = self.continue_array(frame, self.array(), tail)? {
                    operations.push(pending);
                    return self.suspended_operand(frame, &operand, operations, depth + 1);
                }
            }
        }
        if let Some(index) = mano_amiga::operator(expr) {
            let operator = s(expr, index);
            if matches!(
                operator,
                "+" | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "."
                    | "=="
                    | "!="
                    | "==="
                    | "!=="
                    | "<"
                    | ">"
                    | "<="
                    | ">="
            ) {
                let (left, right) = (&expr[..index], &expr[index + 1..]);
                if contains_yield(left) {
                    operations.push(Operation::BinaryRight {
                        op: operator.to_owned(),
                        right: Rc::from(right),
                    });
                    return self.suspended_operand(frame, left, operations, depth + 1);
                }
                if contains_yield(right) {
                    let left = self.eval(frame, left)?;
                    operations.push(Operation::BinaryLeft {
                        op: operator.to_owned(),
                        left,
                    });
                    return self.suspended_operand(frame, right, operations, depth + 1);
                }
            }
        }
        if let Some((group, head)) = expr.split_last().filter(|(group, _)| group.s() == "(") {
            let target = match head {
                [word] if !word.s().starts_with('$') && word.body().is_empty() => {
                    let name = word.s();
                    if self
                        .function_at(&frame.ctx, name)
                        .is_some_and(|f| f.params.has_ampersand())
                    {
                        return Err("suspended reference argument".into());
                    }
                    Callable::Named(name.into(), word.source_line())
                }
                [keyword, class] if keyword.s() == "new" => {
                    let class = frame.ctx.resolve(class.s());
                    self.ensure(&class)?;
                    if self
                        .method(&class, "__construct")
                        .is_some_and(|f| f.params.has_ampersand())
                    {
                        return Err("suspended reference argument".into());
                    }
                    Callable::Construct(class)
                }
                [place, member, name] if member.s() == "->" && !name.s().starts_with('$') => {
                    let receiver = self.eval(frame, std::slice::from_ref(place))?;
                    let class = self.object_class(&receiver)?;
                    if self
                        .method(&class, name.s())
                        .is_some_and(|f| f.params.has_ampersand())
                    {
                        return Err("suspended reference argument".into());
                    }
                    Callable::Method(receiver, name.s().into())
                }
                [value] if value.s().starts_with('$') || value.s() == "(" => {
                    let value = self.eval(frame, std::slice::from_ref(value))?;
                    Callable::Value(value)
                }
                _ => return Err("unsupported suspended callable".into()),
            };
            let mut prepared = Vec::new();
            let mut items = parts(group.body());
            while let Some(item) = items.next() {
                if matches!(s(item, 0), "..." | "&") || s(item, 1) == ":" {
                    return Err("unsupported suspended argument layout".into());
                }
                if contains_yield(item) {
                    let tail = items.map(Rc::from).collect::<Vec<Code>>().into_iter();
                    operations.push(Operation::Call {
                        target,
                        prepared,
                        tail,
                    });
                    return self.suspended_operand(frame, item, operations, depth + 1);
                }
                prepared.push(self.eval(frame, item)?);
            }
        }
        Err("unsupported suspended expression".into())
    }

    fn array_entry_value(&mut self, frame: &mut Frame, tokens: &Tokens) -> R<V> {
        if s(tokens, 0) == "&" {
            return self.bind_argument(frame, &tokens[1..]);
        }
        self.eval(frame, tokens)
    }

    fn push_array_entry(&mut self, result: &mut PhpArray, entry: ArrayEntry, value: V) -> R<()> {
        match entry {
            ArrayEntry::Append => { result.append(value).map_err(|_| "array append")?; },
            ArrayEntry::Key(index) => { result.set(index, value).map_err(|_| "array field")?; },
            ArrayEntry::Spread => {
                for (index, value) in self.unpack_values(value, "array")? {
                    if let V::Int(_) = index {
                        result.append(value).map_err(|_| "array unpack entry")?;
                    } else {
                        result.set(key(&index)?, value).map_err(|_| "array unpack entry")?;
                    }
                }
            }
            ArrayEntry::ResolveKey(_) => return Err("unresolved array key".into()),
        };
        Ok(())
    }

    fn continue_array(
        &mut self, frame: &mut Frame, mut prepared: PhpArray, mut tail: std::vec::IntoIter<Code>,
    ) -> R<ArrayProgress> {
        while let Some(item) = tail.next() {
            let (entry, expression) = match yield_arrow(&item, 0) {
                Some(arrow) => {
                    let key_expression = &item[..arrow];
                    let values = &item[arrow + 1..];
                    if contains_yield(key_expression) {
                        let entry = ArrayEntry::ResolveKey(Rc::from(values));
                        return Ok(ArrayProgress::Suspend(Rc::from(key_expression), Operation::Array { prepared, tail, entry }));
                    }
                    let index = self.eval(frame, key_expression)?;
                    (ArrayEntry::Key(key(&index)?), values)
                }
                None if s(&item, 0) == "..." => (ArrayEntry::Spread, &item[1..]),
                None => (ArrayEntry::Append, &item[..]),
            };
            if contains_yield(expression) {
                return Ok(ArrayProgress::Suspend(Rc::from(expression), Operation::Array { prepared, tail, entry }));
            }
            let value = self.array_entry_value(frame, expression)?;
            self.push_array_entry(&mut prepared, entry, value)?;
        }
        Ok(ArrayProgress::Complete(prepared))
    }

    fn suspended_binary(&mut self, frame: &mut Frame, operator: &str, left: V, right: V) -> R<V> {
        if matches!(operator, "==" | "!=" | "<" | ">" | "<=" | ">=")
            && (matches!(left, V::Object(_)) || matches!(right, V::Object(_)))
        {
            return self.compare_unit_objects(frame, operator, left, right);
        }
        if operator == "." {
            return self.concat_values(frame, left, right);
        }
        self.binary_value(frame, operator, &left, &right)
    }

    pub(super) fn finish_suspended_expression(
        &mut self,
        frame: &mut Frame,
        mut resume: Resume,
        mut value: V,
    ) -> R<Resumed> {
        while let Some(op) = resume.operations.pop() {
            value = match op {
                Operation::YieldValue(key) => return Ok(Resumed::Yield(key, value, resume)),
                Operation::YieldKey(expression) => {
                    if contains_yield(&expression) {
                        resume.operations.push(Operation::YieldValue(Some(value)));
                        let leaf = self.suspended_operand(frame, &expression, &mut resume.operations, 0)?;
                        return Ok(Resumed::Leaf(leaf, resume));
                    }
                    let yielded = self.eval(frame, &expression)?;
                    return Ok(Resumed::Yield(Some(value), yielded, resume));
                }
                Operation::LogicalRight { op, right } => {
                    let left = yes(&value)?;
                    if op.short_circuit(left) {
                        V::Bool(left)
                    } else if contains_yield(&right) {
                        resume.operations.push(Operation::LogicalValue(op, left));
                        let leaf = self.suspended_operand(frame, &right, &mut resume.operations, 0)?;
                        return Ok(Resumed::Leaf(leaf, resume));
                    } else {
                        let right = self.eval(frame, &right)?;
                        op.value(left, yes(&right)?)
                    }
                }
                Operation::LogicalValue(op, left) => op.value(left, yes(&value)?),
                Operation::DelegateValue => return Ok(Resumed::Delegate(value, resume)),
                Operation::BinaryLeft { op, left } => self.suspended_binary(frame, &op, left, value)?,
                Operation::BinaryRight { op, right } => {
                    if contains_yield(&right) {
                        resume.operations.push(Operation::BinaryLeft { op, left: value });
                        let leaf = self.suspended_operand(frame, &right, &mut resume.operations, 0)?;
                        return Ok(Resumed::Leaf(leaf, resume));
                    }
                    let right = self.eval(frame, &right)?;
                    self.suspended_binary(frame, &op, value, right)?
                }
                Operation::Array { mut prepared, tail, entry } => {
                    match entry {
                        ArrayEntry::ResolveKey(expression) => {
                            let index = key(&value)?;
                            let entry = ArrayEntry::Key(index);
                            if contains_yield(&expression) {
                                resume.operations.push(Operation::Array { prepared, tail, entry });
                                let leaf = self.suspended_operand(frame, &expression, &mut resume.operations, 0)?;
                                return Ok(Resumed::Leaf(leaf, resume));
                            }
                            let value = self.array_entry_value(frame, &expression)?;
                            self.push_array_entry(&mut prepared, entry, value)?;
                        }
                        entry => self.push_array_entry(&mut prepared, entry, value)?,
                    }
                    match self.continue_array(frame, prepared, tail)? {
                        ArrayProgress::Complete(items) => V::Array(items),
                        ArrayProgress::Suspend(operand, pending) => {
                            resume.operations.push(pending);
                            let leaf = self.suspended_operand(frame, &operand, &mut resume.operations, 0)?;
                            return Ok(Resumed::Leaf(leaf, resume));
                        }
                    }
                }
                Operation::Call {
                    target,
                    mut prepared,
                    tail,
                } => {
                    prepared.push(value);
                    let mut items = tail;
                    while let Some(item) = items.next() {
                        if matches!(s(&item, 0), "..." | "&") || s(&item, 1) == ":" {
                            return Err("unsupported suspended argument layout".into());
                        }
                        if contains_yield(&item) {
                            resume.operations.push(Operation::Call { target, prepared, tail: items });
                            let leaf = self.suspended_operand(frame, &item, &mut resume.operations, 0)?;
                            return Ok(Resumed::Leaf(leaf, resume));
                        }
                        prepared.push(self.eval(frame, &item)?);
                    }
                    match target {
                        Callable::Named(name, line) => {
                            self.named_at(frame, &name, prepared, line, false)?
                        }
                        Callable::Value(callback) => self.invoke(&callback, prepared)?,
                        Callable::Method(receiver, name) => {
                            self.dispatch(frame, &receiver, &name, prepared)?
                        }
                        Callable::Construct(class) => self.new_object(&class, prepared)?,
                    }
                }
            };
        }
        match resume.finish {
            Finish::Discard => {}
            Finish::Assign(place) => self.assign(frame, &place, value)?,
            Finish::Echo => self.emit_value(frame, value)?,
            Finish::Return => return Ok(Resumed::Return(value)),
        }
        Ok(Resumed::Complete)
    }
}
