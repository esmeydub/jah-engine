use super::*;

impl<'a> Parser<'a> {
    pub(super) fn closure_parameters(&mut self, site: usize) -> Result<(usize, Vec<Value>, bool), CompileError> {
        self.expect(K::Lp)?;
        let mut params = 0usize;
        let mut defaults = Vec::new();
        let mut variadic = false;
        if !self.eat(K::Rp) {
            loop {
                let typed = if let Some(end) = parameters::scan_prefix(&self.ts, self.at) {
                    let (contract, _) = return_types::parse_parameter(self, site)?;
                    if self.at != end { return Err(self.error("Closure parameter type signature mismatch")); }
                    Some(contract)
                } else { None };
                if params >= MAX_ARGS || self.cur().k == K::Amp {
                    return Err(self.error("Closure parameter form not yet supported"));
                }
                let rest = self.eat(K::Ellipsis);
                let token = self.take();
                let K::Var(name) = token.k else { return Err(err(token.pos, "expected Closure parameter")); };
                if name == b"this" {
                    return Err(self.declaration_error(token.pos, false, &[b"Cannot use $this as parameter"]));
                }
                if self.vars.iter().any(|(prior, _)| *prior == name) {
                    return Err(self.declaration_error(token.pos, false, &[b"Redefinition of parameter $", name]));
                }
                let slot = self.variable(name)?;
                params += 1;
                if self.eat(K::Assign) {
                    if rest { return Err(self.error("variadic parameter cannot have a default")); }
                    let value = self.default_value()?;
                    if let Some(contract) = &typed {
                        parameters::validate_default(self, contract, &value, name, site, token.pos)?;
                    }
                    self.retain_parameter_default(&mut defaults, value)?;
                } else if !rest && !defaults.is_empty() {
                    return Err(self.error("required parameter after optional unsupported"));
                }
                if let Some(contract) = typed {
                    let label = ByteString::from_bytes(name, self.limits.string_bytes)
                        .map_err(|_| err(token.pos, "parameter name capacity"))?;
                    if let Some(contract) = parameters::scalar(&contract) {
                        self.emit_at(I::VerifyParameter { slot, name: label, contract, variadic: rest, by_ref: false }, site, 0)?;
                    } else {
                        self.class_metadata(parameters::metadata_cost(&contract, 0, token.pos)?)?;
                        self.emit_at(I::VerifyGeneralParameter { slot, name: label,
                            contract: execution::GeneralParameterType { contract }, variadic: rest }, site, 0)?;
                    }
                }
                if rest {
                    variadic = true;
                    self.eat(K::Comma);
                    self.expect(K::Rp)?;
                    break;
                }
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        Ok((params, defaults, variadic))
    }

    pub(super) fn closure_return_contract(&mut self) -> Result<(), CompileError> {
        if self.eat(K::Colon) {
            let pos = self.cur().pos;
            let contract = return_types::parse(self)?;
            self.class_metadata(parameters::metadata_cost(&contract, 0, pos)?)?;
            self.return_type = Some(contract);
        }
        Ok(())
    }

    pub(super) fn closure_identity(&mut self, site: usize, bound_this: bool) -> Result<ClosureIdentity, CompileError> {
        let line = self.line(site);
        crate::memory::reserve(&mut self.closure_lines, 1, DEPTH)
            .map_err(|_| err(site, "Closure diagnostic nesting capacity"))?;
        self.closure_lines.push(line);
        let root = if let Some((owner, name)) = self.named_callable {
            let (class, separator): (&[u8], &[u8]) = owner.map_or((b"".as_slice(), b"".as_slice()), |index| (self.class_plans[index].name, b"::".as_slice()));
            Some(ByteString::from_slices(&[class, separator, name, b"()"], SOURCE_LIMIT, self.limits.string_bytes)
                .map_err(|_| err(site, "Closure diagnostic name capacity"))?)
        } else { None };
        let cost = std::mem::size_of::<ClosureIdentity>()
            .checked_add(self.closure_lines.len() * std::mem::size_of::<u32>())
            .and_then(|n| n.checked_add(root.as_ref().map_or(0, ByteString::len)))
            .ok_or_else(|| err(site, "Closure diagnostic metadata limit"))?;
        self.class_metadata(cost)?;
        let mut lines = Vec::new();
        crate::memory::reserve(&mut lines, self.closure_lines.len(), DEPTH)
            .map_err(|_| err(site, "Closure diagnostic lines capacity"))?;
        lines.extend_from_slice(&self.closure_lines);
        Ok(ClosureIdentity { source_offset: site, root, lines, lexical_class: self.closure_type_scope, bound_this, is_static:false,receiver:None,uses_this:false })
    }

    /// Anonymous function expressions have a distinct frame, lexical variables
    /// and a bounded by-value environment. No reference forwarding is inferred.
    pub(super) fn anonymous_function(&mut self, depth: usize, site: usize, static_binding: bool) -> Result<usize, CompileError> {
        self.depth(depth)?;
        // Capture the original immutable object identity, never an alias to a
        // stack frame. A static Closure cannot inherit `$this`.
        let enclosing_method = self.in_method;
        let enclosing_method_body = self.method_body;
        let enclosing_class = self.lexical_class;
        let enclosing_this = self.closure_this;
        let outer_optional=std::mem::take(&mut self.optional_receiver);
        let outer_type_scope = self.closure_type_scope;
        self.closure_type_scope = enclosing_class.or(outer_type_scope);
        let bind_this = !static_binding && (enclosing_method || enclosing_this);
        if self.cur().k == K::Amp {
            return Err(self.error("reference return Closure not yet supported"));
        }
        // An explicit-use Closure is an independent lexical frame. Suspend
        // any enclosing arrow scope so its parameters are not misclassified
        // as implicit captures while compiling this function's formals.
        let mut parent_arrow = self.arrow_capture.take();
        let mut outer_vars = std::mem::take(&mut self.vars);
        self.in_method = false;
        self.method_body = false;
        self.lexical_class = self.closure_type_scope;
        self.closure_this = bind_this;
        let outer_code = std::mem::take(&mut self.code);
        let mut outer_slots = std::mem::take(&mut self.slots);
        let outer_sites = std::mem::take(&mut self.sites);
        let outer_return = self.return_type.take();
        let mut identity = self.closure_identity(site, bind_this)?;
        identity.is_static=static_binding;
        // A Closure cannot inherit loop or exception lexical regions from its
        // creator. Its frame is a new independent control-flow boundary.
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_protected = std::mem::replace(&mut self.protected_depth, 0);
        let outer_finally = std::mem::replace(&mut self.finally_depth, 0);
        let (params, parameter_defaults, closure_variadic) = self.closure_parameters(site)?;
        let mut captures = Vec::new();
        if bind_this {
            let from = outer_vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, index)| *index)
                .ok_or_else(|| err(site, "missing lexical method receiver"))?;
            let target = self.variable(b"this")?;
            crate::memory::reserve(&mut captures, 1, MAX_ARGS)
                .map_err(|_| err(site, "Closure capture capacity"))?;
            captures.push((from, target, false));
        }
        if self.eat(K::Use) {
            self.expect(K::Lp)?;
            if !self.eat(K::Rp) {
                loop {
                    // Reserve an undefined outer register. Creation reads it
                    // by value (warning), or upgrades it to a null reference.
                    let by_reference = self.eat(K::Amp);
                    let token = self.take();
                    let K::Var(name) = token.k else { return Err(err(token.pos, "expected Closure capture")); };
                    if name == b"this" || self.vars.iter().any(|(prior, _)| *prior == name) {
                        return Err(err(token.pos, "duplicate Closure capture"));
                    }
                    let from = match outer_vars.iter().find(|(outer, _)| *outer == name) {
                        Some((_, slot)) => *slot,
                        None if parent_arrow.is_some() => self.hoist_into_arrow_parent(
                            name, token.pos, &mut outer_vars, &mut outer_slots, &mut parent_arrow,
                        )?,
                        None if self.php_diagnostics && outer_slots<self.limits.slots=>{
                            crate::memory::reserve(&mut outer_vars,1,self.limits.slots).map_err(|_|err(token.pos,"Closure capture capacity"))?;
                            outer_vars.push((name,outer_slots));
                            outer_slots+=1;
                            outer_slots-1
                        }
                        None => return Err(err(token.pos, "Closure capture requires a lexical variable")),
                    };
                    if captures.len() >= MAX_ARGS { return Err(err(token.pos, "Closure capture capacity")); }
                    let target = self.variable(name)?;
                    crate::memory::reserve(&mut captures, 1, MAX_ARGS)
                        .map_err(|_| err(token.pos, "Closure capture capacity"))?;
                    captures.push((from, target, by_reference));
                    if self.eat(K::Rp) { break; }
                    self.expect(K::Comma)?;
                    if self.eat(K::Rp) { break; }
                }
            }
        }
        self.closure_return_contract()?;
        self.lexical_class = None;
        let outer_labels=std::mem::take(&mut self.labels);
        let start=self.at;
        // For an unbound lambda the receiver slot may be supplied later by
        // bindTo or call. It is never an alias of the creating frame.
        if !static_binding && !bind_this && self.linking && self.php_diagnostics &&
           self.ts.windows(2).any(|w|matches!((w[0].k,w[1].k),(K::Member,K::Name(n)) if n.eq_ignore_ascii_case(b"bindTo")||n.eq_ignore_ascii_case(b"call"))||matches!((w[0].k,w[1].k),(K::Scope,K::Name(n)) if n.eq_ignore_ascii_case(b"bind"))){
            self.closure_this=true;
            self.variable(b"this")?;
            self.optional_receiver=true;
        }
        self.block(depth + 1)?;
        identity.receiver=self.vars.iter().find(|(n,_)|*n==b"this").map(|v|v.1);
        identity.uses_this=self.ts[start..self.at].iter().any(|t|t.k==K::Var(b"this"));
        self.resolve_labels()?;self.labels=outer_labels;
        let end = self.ts[self.at - 1].pos;
        self.emit_return(None, end)?;
        let extra = temporary_lifetime::lower_all(&mut self.code, self.slots,
            &self.vars, self.limits.instructions - self.emitted, site, &mut self.sites)?;
        self.emitted += extra;
        if identity.receiver.is_some() {
            let receiver = self.vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, slot)| *slot).ok_or_else(|| err(site, "missing Closure receiver"))?;
            if !temporary_lifetime::immutable_receiver(&self.code, receiver) {
                return Err(err(site, "cannot modify or alias this"));
            }
        }
        let code = std::mem::replace(&mut self.code, outer_code);
        let slots = std::mem::replace(&mut self.slots, outer_slots);
        let variables = std::mem::replace(&mut self.vars, outer_vars);
        let sites = std::mem::replace(&mut self.sites, outer_sites);
        self.arrow_capture = parent_arrow;
        self.in_method = enclosing_method;
        self.method_body = enclosing_method_body;
        self.lexical_class = enclosing_class;
        self.closure_this = enclosing_this;
        self.optional_receiver=outer_optional;
        let return_type = self.return_type.take();
        self.return_type = outer_return;
        self.closure_type_scope = outer_type_scope;
        let _ = self.closure_lines.pop();
        self.loops = outer_loops;
        self.protected_depth = outer_protected;
        self.finally_depth = outer_finally;
        crate::memory::reserve(&mut self.symbols, 1, MAX_FUNCTIONS)
            .map_err(|_| err(site, "Closure function capacity"))?;
        let function = self.symbols.len();
        self.symbols.push(Symbol {
            declaration_line:self.line(site),name: b"{closure}", source_name: b"{closure}", class: None,
            function: Some(Function { code, slots, params, ref_mask: 0 }),
            variables, sites, parameter_defaults, return_type, closure_variadic, closure_identity: Some(identity),
        });
        let dst = self.slot()?;
        self.emit_at(I::CreateClosure { dst, function, captures }, site, 0)?;
        Ok(dst)
    }

    /// PHP arrow functions capture the *used* enclosing variables by value
    /// at creation. The expression executes in an independent frame, with a
    /// fresh copy of each captured value at every invocation.
    ///
    /// Nested arrow functions propagate free variables through all parent
    /// arrow scopes, including an immutable `$this` receiver from a method.
    pub(super) fn arrow_function(&mut self, depth: usize, site: usize, static_binding: bool) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let enclosing_method = self.in_method;
        let enclosing_method_body = self.method_body;
        let enclosing_class = self.lexical_class;
        let enclosing_this = self.closure_this;
        let outer_optional=std::mem::take(&mut self.optional_receiver);
        let outer_type_scope = self.closure_type_scope;
        self.closure_type_scope = enclosing_class.or(outer_type_scope);
        let bind_this = !static_binding && (enclosing_method || enclosing_this);
        let mut parent_arrow = self.arrow_capture.take();
        let outer_vars = std::mem::take(&mut self.vars);
        self.in_method = false;
        self.method_body = false;
        self.lexical_class = self.closure_type_scope;
        self.closure_this = bind_this;
        let outer_code = std::mem::take(&mut self.code);
        let mut outer_slots = std::mem::take(&mut self.slots);
        let outer_sites = std::mem::take(&mut self.sites);
        let outer_return = self.return_type.take();
        let mut identity = self.closure_identity(site, bind_this)?;
        identity.is_static=static_binding;
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_protected = std::mem::replace(&mut self.protected_depth, 0);
        let outer_finally = std::mem::replace(&mut self.finally_depth, 0);
        let (params, parameter_defaults, closure_variadic) = self.closure_parameters(site)?;
        self.closure_return_contract()?;
        self.lexical_class = None;
        self.expect(K::Arrow)?;
        // Parameters exist before capture detection. A free variable from a
        // grandparent is *visible*, but cannot be used as a source register
        // until hoisted through the parent arrow's frame. Sibling/parameter
        // spelling always shadows an ancestor of the same name.
        let mut remote_variables = Vec::new();
        if let Some(parent) = parent_arrow.as_ref() {
            for name in parent.outer_variables.iter().map(|(name, _)| *name)
                .chain(parent.remote_variables.iter().copied())
            {
                if !outer_vars.iter().any(|(local, _)| *local == name)
                    && !remote_variables.contains(&name)
                {
                    crate::memory::reserve(&mut remote_variables, 1, self.limits.slots)
                        .map_err(|_| err(site, "arrow scope capacity"))?;
                    remote_variables.push(name);
                }
            }
        }
        self.arrow_capture = Some(ArrowCapture {
            outer_variables: outer_vars,
            remote_variables,
            captures: Vec::new(),
            unresolved: Vec::new(),
        });
        // A method-bound arrow carries its receiver even if its immediate
        // expression only creates another closure which uses that receiver.
        if bind_this { identity.receiver=Some(self.variable(b"this")?); }
        let expression_start=self.at;
        let before = self.code.len();
        let result = self.expr(0,depth+1)?;
        identity.uses_this=self.ts[expression_start..self.at].iter().any(|t|t.k==K::Var(b"this"));
        if self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Void)) {
            let literal_null = matches!(&self.code[before..], [I::Const { value: Value::Null, .. }]);
            let hint = if literal_null { b" (did you mean \"return;\" instead of \"return null;\"?)".as_slice() } else { b"" };
            return Err(self.declaration_error(site, false, &[b"A void function must not return a value", hint]));
        }
        let never = self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Never));
        self.emit_return(if never { None } else { Some(result) }, site)?;
        let extra = temporary_lifetime::lower_all(&mut self.code,self.slots,
            &self.vars,self.limits.instructions-self.emitted,site,&mut self.sites)?;
        self.emitted += extra;
        // Resolve every transitive reference before emitting the closure IR.
        // This also recursively creates pending captures in ancestor arrows
        // without confusing their function-local slot numbering.
        let mut scope = self.arrow_capture.take().ok_or_else(|| err(site, "arrow capture scope lost"))?;
        let mut outer_vars = std::mem::take(&mut scope.outer_variables);
        for (name, index) in std::mem::take(&mut scope.unresolved) {
            let from = self.hoist_into_arrow_parent(
                name, site, &mut outer_vars, &mut outer_slots, &mut parent_arrow,
            )?;
            let capture = scope.captures.get_mut(index)
                .ok_or_else(|| err(site, "invalid transitive arrow capture"))?;
            capture.0 = from;
        }
        if scope.captures.iter().any(|&(from, _, _)| from == usize::MAX) {
            return Err(err(site, "unresolved arrow source register"));
        }
        if bind_this {
            let receiver = self.vars.iter().find(|(name, _)| *name == b"this")
                .map(|(_, slot)| *slot).ok_or_else(|| err(site, "missing Closure receiver"))?;
            if !temporary_lifetime::immutable_receiver(&self.code, receiver) {
                return Err(err(site, "cannot modify or alias this"));
            }
        }
        let code = std::mem::replace(&mut self.code,outer_code);
        let slots = std::mem::replace(&mut self.slots,outer_slots);
        let variables = std::mem::take(&mut self.vars);
        let sites = std::mem::replace(&mut self.sites,outer_sites);
        self.vars = outer_vars;
        self.arrow_capture = parent_arrow;
        self.in_method = enclosing_method;
        self.method_body = enclosing_method_body;
        self.lexical_class = enclosing_class;
        self.closure_this = enclosing_this;
        self.optional_receiver=outer_optional;
        let return_type = self.return_type.take();
        self.return_type = outer_return;
        self.closure_type_scope = outer_type_scope;
        let _ = self.closure_lines.pop();
        self.loops = outer_loops;
        self.protected_depth = outer_protected;
        self.finally_depth = outer_finally;
        crate::memory::reserve(&mut self.symbols,1,MAX_FUNCTIONS)
            .map_err(|_|err(site,"arrow function capacity"))?;
        let function = self.symbols.len();
        self.symbols.push(Symbol {
            declaration_line:self.line(site),name:b"{closure}",source_name:b"{closure}",class:None,
            function:Some(Function {code,slots,params,ref_mask:0}),
            variables,sites,parameter_defaults,return_type,closure_variadic,closure_identity:Some(identity),
        });
        let dst = self.slot()?;
        self.emit_at(I::CreateClosure {dst,function,captures:scope.captures},site,0)?;
        Ok(dst)
    }

}
