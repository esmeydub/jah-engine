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
    DelegateValue,
    Call {
        target: Callable,
        prepared: Vec<V>,
        tail: Vec<Code>,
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
        tail: Vec<Code>,
    },
}

pub(super) struct Resume {
    finish: Finish,
    operations: Vec<Operation>,
}

pub(super) enum Resumed {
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
                Operation::BinaryRight { .. } | Operation::DelegateValue => {}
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
        if s(expr, 0) == "yield" && !contains_yield(&expr[1..]) && !matches!(finish, Finish::Echo) {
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
        if s(expr, 0) == "yield" {
            let tail = &expr[1..];
            if !contains_yield(tail) {
                return Ok(Rc::from(expr));
            }
            if s(tail, 0) == "from" {
                operations.push(Operation::DelegateValue);
                return self.suspended_operand(frame, &tail[1..], operations, depth + 1);
            }
            if let Ok(split) = seek(tail, "=>") {
                if contains_yield(&tail[..split]) {
                    return Err("suspended yield key".into());
                }
                let key = self.eval(frame, &tail[..split])?;
                operations.push(Operation::YieldValue(Some(key)));
                return self.suspended_operand(frame, &tail[split + 1..], operations, depth + 1);
            }
            operations.push(Operation::YieldValue(None));
            return self.suspended_operand(frame, tail, operations, depth + 1);
        }
        if let [group] = expr {
            if group.s() == "(" {
                return self.suspended_operand(frame, group.body(), operations, depth + 1);
            }
            if group.s() == "[" {
                let mut prepared = self.array();
                let mut items = parts(group.body());
                while let Some(item) = items.next() {
                    if seek(item, "=>").is_ok() || matches!(s(item, 0), "..." | "&") {
                        return Err("suspended keyed array entry".into());
                    }
                    if contains_yield(item) {
                        let tail = items.map(Rc::from).collect();
                        operations.push(Operation::Array { prepared, tail });
                        return self.suspended_operand(frame, item, operations, depth + 1);
                    }
                    prepared
                        .append(self.eval(frame, item)?)
                        .map_err(|_| "suspended array limit")?;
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
                if contains_yield(left) && !contains_yield(right) {
                    operations.push(Operation::BinaryRight {
                        op: operator.to_owned(),
                        right: Rc::from(right),
                    });
                    return self.suspended_operand(frame, left, operations, depth + 1);
                }
                if contains_yield(right) && !contains_yield(left) {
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
                    let tail = items.map(Rc::from).collect();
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

    pub(super) fn finish_suspended_expression(
        &mut self,
        frame: &mut Frame,
        mut resume: Resume,
        mut value: V,
    ) -> R<Resumed> {
        while let Some(op) = resume.operations.pop() {
            value = match op {
                Operation::YieldValue(key) => return Ok(Resumed::Yield(key, value, resume)),
                Operation::DelegateValue => return Ok(Resumed::Delegate(value, resume)),
                Operation::BinaryLeft { op, left } => expr::binary(&op, &left, &value)?,
                Operation::BinaryRight { op, right } => {
                    let right = self.eval(frame, &right)?;
                    expr::binary(&op, &value, &right)?
                }
                Operation::Array { mut prepared, tail } => {
                    prepared
                        .append(value)
                        .map_err(|_| "suspended array limit")?;
                    for item in tail {
                        if seek(&item, "=>").is_ok() || matches!(s(&item, 0), "..." | "&") {
                            return Err("suspended keyed array entry".into());
                        }
                        prepared
                            .append(self.eval(frame, &item)?)
                            .map_err(|_| "suspended array limit")?;
                    }
                    V::Array(prepared)
                }
                Operation::Call {
                    target,
                    mut prepared,
                    tail,
                } => {
                    prepared.push(value);
                    for item in tail {
                        if matches!(s(&item, 0), "..." | "&") || s(&item, 1) == ":" {
                            return Err("unsupported suspended argument layout".into());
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
