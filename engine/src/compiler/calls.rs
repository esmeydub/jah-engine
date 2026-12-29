use super::*;

impl<'a> Parser<'a> {
    pub(super) fn var_dump(&mut self, depth: usize, site: usize) -> Result<usize, CompileError> {
        if self.cur().k == K::Rp { return Err(self.error("var_dump requires at least one argument")); }
        let mut args = Vec::new();
        loop {
            crate::memory::reserve(&mut args, 1, MAX_ARGS)
                .map_err(|_| self.error("var_dump argument capacity"))?;
            let first=self.code.len();
            let src = self.expr(0, depth + 1)?;
            // The receiver stays rooted by this frame. Borrow it for a single
            // argument, without copying an object into a scalar temporary.
            if self.linking && self.in_method && src==0 && self.immutable_this(src)
                && args.is_empty() && self.eat(K::Rp) {
                args.push(src);
                self.emit(I::VarDump {args})?;
                return self.constant(Value::Null)
            }
            let dst = self.slot()?;
            // Capture the value now. A fresh call result has no later
            // consumer once this snapshot owns it. Never clear a named CV.
            let ephemeral=(self.code[first..].iter().any(|i|matches!(i,I::ClassNew{dst,..}|I::ObjectNew{dst}|I::Cast{dst,kind:CastKind::Object,..} if *dst==src))
                || matches!(self.code.last(),Some(I::CloneObject{dst,..}) if *dst==src) || matches!(self.code.last(),Some(I::CloneCall{args,..}) if args.first()==Some(&src)) || self.linking && matches!(self.code.last(),Some(I::Call{dst,..}) if *dst==src)
                || self.code.iter().rev().skip_while(|i|matches!(i,I::Clear{..})).next()
                    .is_some_and(|i|matches!(i,I::MethodCall{dst,..}|I::MethodNamedCall{dst,..} if *dst==src)))
                && !self.vars.iter().any(|(_,s)|*s==src);
            self.emit(I::Copy { dst, src })?;
            if ephemeral {self.emit(I::Clear{slot:src})?;}
            args.push(dst);
            if self.eat(K::Rp) { break; }
            self.expect(K::Comma)?;
            if self.eat(K::Rp) { break; }
        }
        let mut captured = [0; MAX_ARGS];
        captured[..args.len()].copy_from_slice(&args);
        let count = args.len();
        // Capture all arguments before invoking user code. Resolve each hook
        // against its actual receiver, including inherited overrides.
        if self.linking && !self.in_method && self.class_plans.iter().any(|class|
            class.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__debugInfo"))) {
            let dst = self.slot()?;
            for src in args {
                let mut one = Vec::new();
                crate::memory::reserve(&mut one,1,1).map_err(|_|self.error("debug receiver capacity"))?;
                one.push(src);
                self.emit_at(I::DebugCall {dst,args:one},site,0)?;
            }
        } else {
            self.emit(I::VarDump { args })?;
        }
        for &slot in &captured[..count] {
            self.emit(I::Clear { slot })?;
        }
        self.constant(Value::Null)
    }
    pub(super) fn static_call(&mut self, name: &'a [u8], depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let token = self.take();
        if self.php_diagnostics && self.linking && name.eq_ignore_ascii_case(b"Closure") && matches!(token.k,K::Name(n) if n.eq_ignore_ascii_case(b"bind")){
            self.expect(K::Lp)?;
            let src=self.expr(0,depth+1)?;
            let closure=self.slot()?;
            self.capture_argument(closure,src)?;
            self.expect(K::Comma)?;
            let args=self.positional_method_args(closure,2,depth)?;
            if args.len()<2{return Err(self.error("missing closure receiver"))}
            let dst=self.slot()?;
            self.emit_at(I::BindClosure{dst,closure,object:args[1],scope:args.get(2).copied(),invoke:false},site,args.len())?;
            for slot in args{self.emit(I::Clear{slot})?;}
            return Ok(dst)
        }
        let class = if self.linking && self.in_method && (name.eq_ignore_ascii_case(b"self")||name.eq_ignore_ascii_case(b"parent")||name.eq_ignore_ascii_case(b"static")){
            let scope=self.lexical_class.ok_or_else(||err(site,"class scope missing"))?;
            if name.eq_ignore_ascii_case(b"parent"){self.class_plans[scope].parent.ok_or_else(||err(site,"parent missing"))?}else{scope}
        }else{
            if let Some(owner)=self.class_plans.iter().position(|plan|plan.name.eq_ignore_ascii_case(name)){owner}
            else if self.linking && self.php_diagnostics && matches!(token.k,K::Name(_)) && self.cur().k!=K::Lp && !name.eq_ignore_ascii_case(b"self") && !name.eq_ignore_ascii_case(b"parent"){
                let message=ByteString::from_slices(&[br#"Class ""#,name,br#"" not found"#],self.limits.string_bytes,self.limits.string_bytes).map_err(|_|err(site,"class name capacity"))?;
                self.emit_at(I::StaticConstructorFault{message:Some(message)},site,0)?;
                return self.constant(Value::Null)
            }else{return Err(err(site,"unknown explicit static class"))}
        };
        let member = match token.k {
            K::Name(member) => member,
            K::Var(variable) => {
                let src = self.variable(variable)?;
                return self.dynamic_static_call(class, src, token.pos, depth);
            },
            K::Lb if self.linking && matches!(self.cur().k,K::Str(_,_))=>{
                let key=self.expr(0,depth+1)?;
                self.expect(K::Rb)?;
                return self.dynamic_static_call(class,key,token.pos,depth);
            },
            K::Lb if matches!(self.cur().k, K::Var(_)) => {
                let start = self.cur().pos;
                let src = self.expr(0, depth + 1)?;
                self.expect(K::Rb)?;
                return self.dynamic_static_call(class, src, start, depth);
            },
            K::Lb => return Err(err(token.pos, "braced method name needs a runtime variable expression")),
            _ => return Err(err(token.pos, "expected static method name")),
        };
        // self:: and parent:: retain the active object, but choose the
        // implementation from the explicitly named class. Late static binding
        // instead needs the ordinary virtual receiver lookup.
        let mut compatible = false;
        if self.php_diagnostics && self.linking && self.in_method {
            let mut cursor = self.lexical_class;
            while let Some(index) = cursor {
                if index == class { compatible = true; break; }
                cursor = self.class_plans[index].parent;
            }
        }
        if member.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME) && !compatible {
            return self.static_constructor_fault(class, token.pos, depth);
        }
        let Some((owner, method)) = classes::resolve_method(&self.class_plans, class, member) else {
            if self.linking && self.in_method && classes::resolve_method(&self.class_plans,class,b"__call").is_some_and(|(_,m)|!m.is_static && m.params==2){
                let mut cursor=self.lexical_class;
                while let Some(index)=cursor{
                    if index==class{return self.missing_method(0,member,token.pos,depth);}
                    cursor=self.class_plans[index].parent;
                }
            }
            let (owner, handler) = classes::resolve_method(&self.class_plans, class, classes::CALL_STATIC)
                .ok_or_else(|| err(token.pos, "unknown static method"))?;
            if handler.is_abstract && self.php_diagnostics {
                return self.invalid_scoped_call(owner, member, true, token.pos, depth);
            }
            let function = self.symbol_in(handler.name, Some(owner))?;
            return self.call_static_fallback(function, member, token.pos, depth);
        };
        if self.linking && self.in_method && !method.is_static && method.visibility==execution::class_authority::Visibility::Private
            && self.lexical_class.is_some_and(|c|self.class_plans[c].parent==Some(class))
            && classes::resolve_method(&self.class_plans,class,b"__call").is_some(){
            return self.missing_method(0,member,token.pos,depth);
        }
        if compatible && !method.is_static && !method.is_abstract {
            if name.eq_ignore_ascii_case(b"static") {
                return self.method_call(0, member, depth);
            }
            let count = method.params;
            let names = method.names;
            let defaults = method.defaults;
            let refs = method.ref_mask;
            let function = self.symbol_in(method.name, Some(owner))?;
            self.expect(K::Lp)?;
            let bound = self.bind_arguments(&names[..count], refs >> 1, None, depth)?;
            let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, Some(0))?;
            let mut clear = [0; MAX_ARGS];
            clear[..args.len()].copy_from_slice(&args);
            let end = args.len();
            let dst = self.slot()?;
            self.emit_at(I::MethodCall {dst, class, function, args}, token.pos, supplied)?;
            for &slot in &clear[1..end] { self.emit(I::Clear {slot})?; }
            return Ok(dst);
        }
        if !method.is_static || method.is_abstract {
            if self.php_diagnostics && self.linking && method.visibility == execution::class_authority::Visibility::Public {
                return self.invalid_scoped_call(owner, method.name, method.is_abstract, token.pos, depth);
            }
            return Err(err(token.pos, "static method must have a concrete body"));
        }
        let authority_check=method.visibility!=execution::class_authority::Visibility::Public;
        let count = method.params;
        let names = method.names;
        let defaults = method.defaults;
        let function = self.symbol_in(method.name, Some(owner))?;
        if authority_check { self.emit_at(I::StaticMethodAccess { function },token.pos,0)?; }
        self.expect(K::Lp)?;
        let bound = self.bind_arguments(&names[..count], 0, None, depth)?;
        let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, None)?;
        let mut captured = [0; MAX_ARGS];
        captured[..count].copy_from_slice(&args);
        let dst = self.slot()?;
        // The class and member were resolved at compile time. A static
        // call has the same frame contract as an ordinary receiverless call.
        self.emit_at(I::Call { dst, function, args }, token.pos, supplied)?;
        self.sites.last_mut().ok_or_else(||err(site,"missing static call site"))?.called_class=Some(class as u8);
        for &slot in &captured[..count] { self.emit(I::Clear { slot })?; }
        Ok(dst)
    }
    pub(super) fn invalid_scoped_call(
        &mut self, owner: usize, member: &[u8], abstract_method: bool, site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        let (prefix, suffix): (&[u8], &[u8]) = if abstract_method {
            (b"Cannot call abstract method ", b"()")
        } else {
            (b"Non-static method ", b"() cannot be called statically")
        };
        let message = ByteString::from_slices(
            &[prefix, self.class_plans[owner].name, b"::", member, suffix],
            self.limits.string_bytes, self.limits.string_bytes,
        ).map_err(|_| err(site, "method error message capacity"))?;
        self.scoped_fault(Some(message), site, depth)
    }

    pub(super) fn static_constructor_fault(
        &mut self, class: usize, site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        if self.in_method {
            return Err(err(site, "scoped constructor call unsupported"));
        }
        let message = if let Some((owner, constructor)) =
            classes::resolve_method(&self.class_plans, class, execution::classes::CONSTRUCTOR_NAME)
        {
            let plan = &self.class_plans[owner];
            let parts: [&[u8]; 5] = [
                b"Non-static method ", plan.name, b"::", constructor.name, b"() cannot be called statically",
            ];
            let len = parts.iter().map(|part| part.len()).sum();
            let mut bytes = Vec::new();
            crate::memory::reserve(&mut bytes, len, self.limits.string_bytes)
                .map_err(|_| err(site, "constructor error message capacity"))?;
            for part in parts {
                bytes.extend_from_slice(part);
            }
            Some(ByteString::from_bytes(&bytes, self.limits.string_bytes)
                .map_err(|_| err(site, "constructor error message capacity"))?)
        } else {
            None
        };
        self.scoped_fault(message, site, depth)
    }
    pub(super) fn scoped_fault(&mut self, message: Option<ByteString>, site: usize, depth: usize) -> Result<usize, CompileError> {
        self.expect(K::Lp)?;
        self.emit_at(I::StaticConstructorFault { message }, site, 0)?;
        // Parse each operand, but a failed resolution throws before evaluation.
        if self.cur().k != K::Rp {
            let arguments = self.slot()?;
            self.emit(I::ArrayNew { dst: arguments })?;
            self.bind_arguments(&[], 0, Some(arguments), depth)?;
        } else {
            self.expect(K::Rp)?;
        }
        self.constant(Value::Null)
    }

    pub(super) fn call_static_fallback(
        &mut self, function: usize, member: &[u8], site: usize, depth: usize,
    ) -> Result<usize, CompileError> {
        self.expect(K::Lp)?;
        let array = self.slot()?;
        self.emit(I::ArrayNew { dst: array })?;
        self.bind_arguments(&[], 0, Some(array), depth)?;
        let method = ByteString::from_bytes(member, self.limits.string_bytes)
            .map_err(|_| err(site, "static method name capacity"))?;
        let name = self.constant(Value::Bytes(method))?;
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, 2, MAX_ARGS)
            .map_err(|_| err(site, "static fallback argument capacity"))?;
        args.extend([name, array]);
        let dst = self.slot()?;
        self.emit_at(I::Call { dst, function, args }, site, 2)?;
        for slot in [name, array] {
            self.emit(I::Clear { slot })?;
        }
        Ok(dst)
    }

    // A single bounded lowering for string callbacks and variable-function calls.
    // Snapshot the callable before evaluating arguments; source-defined functions
    // are resolved at the VM call boundary, not speculatively during parsing.
    pub(super) fn dynamic_function_call(&mut self, callable: usize, depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let captured = self.slot()?;
        self.emit(I::Copy { dst: captured, src: callable })?;
        self.expect(K::Lp)?;
        let mut args = Vec::new();
        if !self.eat(K::Rp) {
            loop {
                if args.len() == MAX_ARGS { return Err(self.error("dynamic call argument limit")); }
                if matches!(self.cur().k, K::Name(_)) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                    return Err(self.error("dynamic named arguments not yet verified"));
                }
                let source = self.expr(0,depth+1)?;
                let slot = self.slot()?;
                self.emit(I::Copy { dst: slot, src: source })?;
                crate::memory::reserve(&mut args,1,MAX_ARGS)
                    .map_err(|_|self.error("dynamic call arguments capacity"))?;
                args.push(slot);
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        let result = self.slot()?;
        let supplied = args.len();
        let mut cleanup = [0usize; MAX_ARGS];
        cleanup[..supplied].copy_from_slice(&args);
        self.emit_at(I::DynamicCall { dst: result, callable: captured, args }, site, supplied)?;
        self.sites.last_mut().ok_or_else(||err(site,"missing dynamic call site"))?.direct=true;
        for slot in cleanup[..supplied].iter().copied() { self.emit(I::Clear {slot})?; }
        self.emit(I::Clear {slot: captured})?;
        Ok(result)
    }

    pub(super) fn callback_tail(&mut self, callback: usize, depth: usize, site: usize) -> Result<usize, CompileError> {
        self.depth(depth)?;
        let captured = self.slot()?;
        self.emit(I::Copy { dst: captured, src: callback })?;
        let mut args = Vec::new();
        if !self.eat(K::Rp) {
            self.expect(K::Comma)?;
            if !self.eat(K::Rp) {
                loop {
                    if args.len() == MAX_ARGS { return Err(self.error("callback argument limit")); }
                    if matches!(self.cur().k, K::Name(_)) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                        return Err(self.error("callback named arguments not yet verified"));
                    }
                    let source = self.expr(0,depth+1)?;
                    let slot = self.slot()?;
                    self.emit(I::Copy { dst: slot, src: source })?;
                    crate::memory::reserve(&mut args,1,MAX_ARGS)
                        .map_err(|_|self.error("callback argument capacity"))?;
                    args.push(slot);
                    if self.eat(K::Rp) { break; }
                    self.expect(K::Comma)?;
                    if self.eat(K::Rp) { break; }
                }
            }
        }
        let dst = self.slot()?;
        let supplied = args.len();
        let mut cleanup = [0usize; MAX_ARGS];
        cleanup[..supplied].copy_from_slice(&args);
        self.emit_at(I::DynamicCall { dst, callable: captured, args },site,supplied)?;
        for slot in cleanup[..supplied].iter().copied() { self.emit(I::Clear {slot})?; }
        self.emit(I::Clear {slot: captured})?;
        Ok(dst)
    }

}
