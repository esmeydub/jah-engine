//! Resolve property write operands once, then apply PHP's write diagnostics.
use super::array_write_locations::ArrayPropertyReceiver;
use super::expr::Access;
use super::*;

pub(super) enum WriteReceiver {
    Variable(String),
    Temporary(V),
    ArrayElement(ArrayPropertyReceiver),
    Member { receiver: Box<Self>, name: String },
}

impl WriteReceiver {
    pub(super) fn read(&self, request: &mut Request, frame: &mut Frame) -> R<V> {
        self.read_mode(request, frame, Access::Read)
    }

    pub(super) fn read_mode(&self, request: &mut Request, frame: &mut Frame, mode: Access) -> R<V> {
        match self {
            Self::Variable(name) if name == "$this" => request.read_variable(frame, name),
            Self::Variable(name) => request.read_variable_mode(frame, name, mode),
            Self::Temporary(value) => Ok(value.share()),
            Self::ArrayElement(location) => location.read(request, frame),
            Self::Member { receiver, name } => {
                let value = receiver.read_mode(request, frame, mode)?;
                let object = request.property_write_object(value, name, "modify")?;
                request.read_indirect_property(frame, object, name, mode)
            }
        }
    }
}

impl Request {
    pub(super) fn write_receiver(&mut self, frame: &mut Frame, source: &Tokens, static_access: bool) -> R<WriteReceiver> {
        if let [item] = source {
            if item.s().starts_with('$') {
                return self.variable_name(frame, item, false).map(WriteReceiver::Variable);
            }
        }
        if static_access {
            self.target(frame, source).map(WriteReceiver::Temporary)
        } else {
            self.eval(frame, source).map(WriteReceiver::Temporary)
        }
    }

    pub(super) fn property_receiver(
        &mut self, frame: &mut Frame, source: &Tokens,
    ) -> R<WriteReceiver> {
        let mut base = source;
        let mut members = Vec::new();
        while let [parent @ .., operator, member] = base {
            if parent.is_empty() || operator.s() != "->" || matches!(member.s(), "(" | "[") {
                break;
            }
            if members.len() >= 32 {
                return Err("property path depth".into());
            }
            members.push(member);
            base = parent;
        }
        let mut receiver = match self.array_property_receiver(frame, base)? {
            Some(location) => WriteReceiver::ArrayElement(location),
            None => self.write_receiver(frame, base, false)?,
        };
        for member in members.into_iter().rev() {
            let name = self.field_name(frame, member)?;
            receiver = WriteReceiver::Member { receiver: Box::new(receiver), name };
        }
        Ok(receiver)
    }

    pub(super) fn write_property_expression(
        &mut self,
        frame: &mut Frame,
        source: &Tokens,
        member: &T,
        operator: &str,
        rhs: &Tokens,
    ) -> R<V> {
        let receiver = self.property_receiver(frame, source)?;
        let name = self.field_name(frame, member)?;
        let mode = if operator == "=" { Access::Coalesce } else { Access::Read };
        if operator == "=" && s(rhs, 0) == "&" {
            let V::Reference(cell) = self.bind_reference_source(frame, &rhs[1..], true)? else {
                return Err("reference source".into());
            };
            let object = receiver.read_mode(self, frame, mode)?;
            let object = self.property_write_object(object, &name, "modify")?;
            let storage = self.lazy_property_access(object, &name)?;
            return self.assign_property_reference(frame, storage, &name, cell);
        }
        let value = self.eval(frame, rhs)?;
        let object = receiver.read_mode(self, frame, mode)?;
        let object = self.property_write_object(object, &name, "assign")?;
        let value = if operator == "=" {
            value
        } else {
            let current = self.property(frame, object, &name, Access::Read, true)?;
            let current = self.dynamic_return(current)?;
            if operator == ".=" {
                self.concat_values(frame, current, value)?
            } else {
                self.binary_value(frame, operator.trim_end_matches('='), &current, &value)?
            }
        };
        self.write_field(frame, object, &name, value.share())?;
        Ok(value)
    }

    pub(super) fn update_property_number(
        &mut self, frame: &mut Frame, lhs: &Tokens, increment: bool, prefix: bool,
    ) -> R<Option<V>> {
        let [source @ .., operator, member] = lhs else { return Ok(None); };
        if source.is_empty() {
            return Ok(None);
        }
        if operator.s() == "::" {
            let target = self.target(frame, source)?;
            let class = self.static_class(&target)?;
            let name = self.static_field_name(frame, member)?;
            let owner = self.static_owner(frame, &class, &name, false)?;
            let current = self.read_static(&owner, &name, true)?;
            if matches!((&current, increment), (V::Int(i64::MAX), true) | (V::Int(i64::MIN), false)) {
                let cell = self.classes.get(&owner).and_then(|class| class.statics.get(&name))
                    .and_then(|value| if let V::Reference(cell) = value { Some(*cell) } else { None });
                let declaration = super::property_references::Owner::Static { class: owner.clone(), field: name.clone() };
                self.check_property_increment(Some(declaration), cell, &current, increment)?;
            }
            let next = self.update_number(frame, &current, increment)?;
            self.write_static(frame, &owner, &name, next.share())?;
            return Ok(Some(if prefix { next } else { current }));
        }
        if operator.s() != "->" {
            return Ok(None);
        }
        let receiver = self.property_receiver(frame, source)?;
        let name = self.field_name(frame, member)?;
        let object = receiver.read(self, frame)?;
        let object = self.property_write_object(object, &name, "increment/decrement")?;
        let current = self.property(frame, object, &name, Access::Read, true)?;
        let current = self.dynamic_return(current)?;
        if matches!((&current, increment), (V::Int(i64::MAX), true) | (V::Int(i64::MIN), false)) {
            let cell = self.property_reference_id(object, &name);
            let owner = super::property_references::Owner::Object { object, field: name.clone() };
            self.check_property_increment(Some(owner), cell, &current, increment)?;
        }
        let next = self.update_number(frame, &current, increment)?;
        self.write_field(frame, object, &name, next.share())?;
        Ok(Some(if prefix { next } else { current }))
    }

    pub(super) fn property_write_object(
        &mut self, target: V, field: &str, action: &str,
    ) -> R<ObjectId> {
        if let V::Object(object) = target {
            return Ok(object);
        }
        let kind = self.value_type(&target)?;
        self.raise_error(format!("Attempt to {action} property \"{field}\" on {kind}"))
    }
}
