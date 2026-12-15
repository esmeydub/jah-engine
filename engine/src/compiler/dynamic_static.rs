//! Source lowering for dynamic member names on an explicit class.
use super::{classes, err, CompileError, Parser, I, K};
use crate::execution::static_method_name::{MemberName, StaticMethodNames};
use crate::execution::{self, Op, MAX_ARGS, MAX_CLASS_METHODS};
use crate::Value;

impl<'a> Parser<'a> {
    pub(super) fn dynamic_static_call(
        &mut self, class: usize, src: usize, site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        if self.in_method {
            return Err(err(site, "scoped dynamic static call unsupported"));
        }
        self.expect(K::Lp)?;
        let plan = &self.class_plans[class];
        let class_name = self.qualified_class_identifier(plan.name, false)?;
        let methods = || classes::effective_methods(&self.class_plans, class);
        if methods().any(|(_,m)|m.is_abstract || m.visibility!=execution::class_authority::Visibility::Public) { return Err(err(site,"dynamic static access outside public concrete domain")); }
        let count = methods().count();
        let mut members = Vec::new();
        let mut direct = Vec::new();
        let mut fallback = None;
        crate::memory::reserve(&mut members, count, MAX_CLASS_METHODS)
            .map_err(|_| err(site, "dynamic method table capacity"))?;
        crate::memory::reserve(&mut direct, count, MAX_CLASS_METHODS)
            .map_err(|_| err(site, "dynamic method branch capacity"))?;
        for (index, (owner, method)) in methods().enumerate() {
            members.push(MemberName { name: self.class_identifier(method.name, false)?, is_static: method.is_static });
            if method.is_static {
                direct.push((index + 1, owner, method.name, method.required, method.params, method.defaults));
                if method.name.eq_ignore_ascii_case(classes::CALL_STATIC) {
                    fallback = Some((owner, method.name));
                }
            }
        }
        let class_cost = execution::classes::class_name_cost(&class_name, self.limits)
            .map_err(|_| err(site, "dynamic class metadata"))?;
        let cost = members.iter().try_fold(class_cost, |total, member| {
            let cost = execution::classes::name_cost(&member.name, self.limits)
                .map_err(|_| err(site, "dynamic method metadata"))?;
            total.checked_add(cost).ok_or_else(|| err(site, "dynamic method metadata"))
        })?;
        self.class_metadata(cost)?;

        let name = self.slot()?;
        self.emit(I::Copy { dst: name, src })?;
        let target = self.slot()?;
        self.emit_at(I::ResolveStaticMethodName {
            target, name, names: StaticMethodNames { class: class_name, members, has_fallback: fallback.is_some() },
        }, site, 0)?;

        // Capture positional operands once in source order. A branch is
        // selected afterwards and invokes the ordinary receiverless frame.
        let bound = self.bind_arguments(&[None; MAX_ARGS], 0, None, depth)?;
        let count = bound.iter().take_while(|slot| slot.is_some()).count();
        let mut arguments = Vec::new();
        crate::memory::reserve(&mut arguments, count, MAX_ARGS)
            .map_err(|_| err(site, "dynamic method argument capacity"))?;
        arguments.extend(bound.into_iter().flatten());
        let dst = self.slot()?;
        let mut end_jumps = Vec::new();
        crate::memory::reserve(&mut end_jumps, direct.len(), MAX_CLASS_METHODS)
            .map_err(|_| err(site, "dynamic method branch capacity"))?;
        for (branch, &(ordinal, owner, member, required, parameters, defaults)) in direct.iter().enumerate() {
            let next = if branch + 1 == direct.len() {
                if fallback.is_some() {
                    Some(self.emit(I::JumpIfFalse { src: target, target: 0 })?)
                } else {
                    None
                }
            } else {
                let expected = self.constant(Value::Int(ordinal as i64))?;
                let matches = self.slot()?;
                self.emit(I::Binary { dst: matches, op: Op::StrictEq, left: target, right: expected })?;
                Some(self.emit(I::JumpIfFalse { src: matches, target: 0 })?)
            };
            if !(required..=parameters).contains(&count) {
                self.emit(I::StaticCallArityFault)?;
            } else {
                let function = self.symbol_in(member, Some(owner))?;
                let (args, _) = self.fill_defaults(&bound[..parameters], &defaults, None)?;
                let mut filled = [0; MAX_ARGS];
                filled[..parameters].copy_from_slice(&args);
                self.emit_at(I::Call { dst, function, args }, site, count)?;
                for &slot in &filled[count..parameters] { self.emit(I::Clear { slot })?; }
                if next.is_some() {
                    end_jumps.push(self.emit(I::Jump { target: 0 })?);
                }
            }
            if let Some(next) = next {
                self.patch(next)?;
            }
        }
        if let Some((owner, hook)) = fallback {
            let function = self.symbol_in(hook, Some(owner))?;
            let array = self.slot()?;
            self.emit(I::ArrayNew { dst: array })?;
            for &src in &arguments {
                self.emit(I::ArraySet { array, key: None, src })?;
            }
            let mut args = Vec::new();
            crate::memory::reserve(&mut args, 2, MAX_ARGS)
                .map_err(|_| err(site, "dynamic fallback argument capacity"))?;
            args.extend([name, array]);
            self.emit_at(I::Call { dst, function, args }, site, 2)?;
            self.emit(I::Clear { slot: array })?;
        }
        for jump in end_jumps {
            self.patch(jump)?;
        }
        for slot in arguments.into_iter().chain([name, target]) {
            self.emit(I::Clear { slot })?;
        }
        Ok(dst)
    }
}
