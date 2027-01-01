use super::*;

impl<'a> Parser<'a> {
    pub(super) fn symbol(&mut self,name:&'a [u8])->Result<usize,CompileError>{self.symbol_in(name,None)}
    pub(super) fn symbol_in(&mut self,name:&'a [u8],class:Option<usize>)->Result<usize,CompileError>{
        if let Some(i)=self.symbols.iter().position(|s|s.class==class&&s.name.eq_ignore_ascii_case(name)){return Ok(i);}
        crate::memory::reserve(&mut self.symbols,1,MAX_FUNCTIONS).map_err(|_|self.error("function capacity"))?;
        let i=self.symbols.len(); self.symbols.push(Symbol{declaration_line:0,closure_variadic:false,closure_identity:None,parameter_defaults:Vec::new(),return_type:None,name,source_name:name,sites:Vec::new(),class,function:None,variables:Vec::new()}); Ok(i)
    }
    pub(super) fn new_object(&mut self, depth: usize) -> Result<usize, CompileError> {
        let global = self.eat(K::NamespaceSeparator);
        let token = self.take();
        let K::Name(name) = token.k else {
            return Err(err(token.pos, "expected static class name"));
        };
        if name.eq_ignore_ascii_case(b"Closure") && self.php_diagnostics {
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(b"Instantiation of class Closure is not allowed",self.limits.string_bytes).map_err(|_|self.error("message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null)
        }
        if name == b"\0FiberError" && self.linking {
            return self.new_throwable(execution::ThrowableClass::FiberError,depth,token.pos);
        }
        if name.eq_ignore_ascii_case(b"FiberError"){
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(br#"The "FiberError" class is reserved for internal use and cannot be manually instantiated"#,self.limits.string_bytes).map_err(|_|err(token.pos,"constructor message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null)
        }
        if name.eq_ignore_ascii_case(b"Generator") && self.php_diagnostics {
            if self.eat(K::Lp){self.expect(K::Rp)?;}
            let message=ByteString::from_bytes(b"The \"Generator\" class is reserved for internal use and cannot be manually instantiated",self.limits.string_bytes).map_err(|_|err(token.pos,"constructor message capacity"))?;
            self.emit_at(I::StaticConstructorFault{message:Some(message)},token.pos,0)?;
            return self.constant(Value::Null);
        }
        if let Some(class) = execution::ThrowableClass::named(name) {
            return self.new_throwable(class, depth, token.pos);
        }
        if global { return Err(err(token.pos, "qualified construction unsupported")); }
        if name.eq_ignore_ascii_case(b"stdClass") {
            if self.eat(K::Lp) {
                if self.linking {
                    let args=self.bind_arguments(&[None;MAX_ARGS],0,None,depth)?;
                    for slot in args.into_iter().flatten(){ self.emit(I::Clear { slot })?; }
                } else {
                    self.expect(K::Rp)?;
                }
            } else if matches!(self.cur().k, K::Member | K::NullsafeMember | K::Ls) {
                return Err(self.error("unparenthesized new followed by access unsupported"));
            }
            let dst = self.slot()?;
            self.emit(I::ObjectNew { dst })?;
            return Ok(dst);
        }

        let class = self.class_plans.iter().position(|class| class.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| err(token.pos, "unknown class"))?;
        let noninstantiable=matches!(self.class_plans[class].kind,execution::class_authority::Kind::Interface|execution::class_authority::Kind::Abstract);
        let constructor = classes::resolve_method(&self.class_plans, class, execution::classes::CONSTRUCTOR_NAME)
            .map(|(owner, method)| (owner, method.name, method.params, method.ref_mask, method.names, method.defaults));
        let parenthesized = self.eat(K::Lp);
        if !parenthesized && matches!(self.cur().k, K::Member | K::NullsafeMember | K::Ls) {
            return Err(self.error("unparenthesized new followed by access unsupported"));
        }
        let instance = self.slot()?;
        self.emit(I::ClassNew { dst: instance, class })?;
        if noninstantiable {
            if parenthesized && !self.eat(K::Rp) {
                let arguments=self.slot()?; self.emit(I::ArrayNew {dst:arguments})?;
                self.bind_arguments(&[],0,Some(arguments),depth)?;
            }
        } else if let Some((owner, name, count, ref_mask, names, defaults)) = constructor {
            let bound = if parenthesized {
                self.bind_arguments(&names[..count], ref_mask >> 1, None, depth)?
            } else {
                [None; MAX_ARGS]
            };
            let (args, supplied) = self.fill_defaults(&bound[..count], &defaults, Some(instance))?;
            let mut clear = [0; MAX_ARGS];
            clear[..args.len()].copy_from_slice(&args);
            let arg_count = args.len();
            let function = self.symbol_in(name, Some(owner))?;
            // The instance stays in the caller's temporary, which the VM
            // traces while arguments or the constructor execute nested calls.
            let ignored = self.slot()?;
            self.emit_at(I::MethodCall { dst: ignored, class, function, args }, token.pos, supplied)?;
            self.emit(I::Clear { slot: ignored })?;
            for &slot in &clear[1..arg_count] {
                self.emit(I::Clear { slot })?;
            }
        } else if parenthesized {
            self.expect(K::Rp)?;
        }
        if self.destructors && classes::resolve_method(&self.class_plans,class,b"__destruct").is_some(){
            // Construction failure bypasses this point.
            self.emit(I::TrackDestructor{src:instance})?;
        }
        Ok(instance)
    }

    pub(super) fn positional_method_args(
        &mut self,
        receiver: usize,
        max_count: usize,
        depth: usize,
    ) -> Result<Vec<usize>, CompileError> {
        let mut args = Vec::new();
        args.try_reserve_exact(max_count + 1).map_err(|_| self.error("method argument reservation"))?;
        args.push(receiver);
        if !self.eat(K::Rp) {
            loop {
                if args.len() > max_count { return Err(self.error("method argument count")); }
                let src = self.expr(0, depth + 1)?;
                let dst = self.slot()?;
                self.capture_argument(dst,src)?;
                args.push(dst);
                if self.eat(K::Rp) { break; }
                self.expect(K::Comma)?;
                if self.eat(K::Rp) { break; }
            }
        }
        Ok(args)
    }

    // Capture the actual object before argument side effects. MethodNamedCall
    // reuses the normal visibility, frame, and result checks for __call.
    pub(super) fn missing_method(&mut self,receiver:usize,member:&[u8],site:usize,depth:usize)->Result<usize,CompileError>{
        self.expect(K::Lp)?;
        let object=if self.in_method && receiver==0{0}else{self.slot()?};
        let name=self.class_identifier(b"__call",true)?;
        self.emit(I::MethodNamedReceiver{dst:object,src:receiver,name:name.share()})?;
        let key=ByteString::from_bytes(member,self.limits.string_bytes).map_err(|_|err(site,"method name capacity"))?;
        let key=self.constant(Value::Bytes(key))?;
        let table=self.slot()?;
        self.emit(I::ArrayNew{dst:table})?;
        self.bind_arguments(&[],0,Some(table),depth)?;
        let mut args=Vec::new();
        crate::memory::reserve(&mut args,3,MAX_ARGS).map_err(|_|err(site,"magic arguments"))?;
        args.extend([object,key,table]);
        let dst=self.slot()?;
        self.emit_at(I::MethodNamedCall{dst,name,args},site,2)?;
        for slot in [object,key,table]{
            if slot!=receiver{self.emit(I::Clear{slot})?;}
        }
        Ok(dst)
    }
    pub(super) fn closure_binding(&mut self, receiver:usize, invoke:bool, depth:usize, site:usize)->Result<usize,CompileError>{
        let captured=self.slot()?;
        self.emit(I::Copy{dst:captured,src:receiver})?;
        self.expect(K::Lp)?;
        let mut args=self.positional_method_args(captured,if invoke{MAX_ARGS-1}else{2},depth)?;
        if args.len()<2{return Err(self.error("missing closure receiver"))}
        let bound=self.slot()?;
        let object=args[1];
        let scope=if invoke{None}else{args.get(2).copied()};
        self.emit_at(I::BindClosure{dst:bound,closure:captured,object,scope,invoke},site,args.len()-1)?;
        for slot in [Some(captured),Some(object),scope].into_iter().flatten(){self.emit(I::Clear{slot})?;}
        if !invoke{return Ok(bound)}
        args.drain(..2);
        let result=self.constant(Value::Null)?;
        let guard=self.emit(I::JumpIfFalse{src:bound,target:0})?;
        let supplied=args.len();
        self.emit_at(I::DynamicCall{dst:result,callable:bound,args},site,supplied)?;
        self.patch(guard)?;
        self.emit(I::Clear{slot:bound})?;
        Ok(result)
    }
    pub(super) fn method_call(&mut self,receiver:usize,name:&[u8],d:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        let site = self.ts[self.at.saturating_sub(1)].pos;
        if self.php_diagnostics && name.eq_ignore_ascii_case(b"__invoke") && self.ts.windows(2).any(|w|w[0].k==K::Function && w[1].k==K::Lp){
            return self.dynamic_function_call(receiver,d+1,site);
        }
        if name.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME) &&
            !(self.linking && self.class_plans.len()==1 && matches!(self.class_plans[0].name,b"Deprecated"|b"Fiber")) {
            return Err(self.error("direct constructor call unsupported"));
        }
        // A static homonym of a private instance method must not accidentally resolve to
        // the old inherited instance descriptor. Receiver types are not inferred
        // here, so keep this object-call name outside the module's domain.
        let static_private_homonym = self.class_plans.iter().any(|plan| {
            plan.methods.iter().any(|method| {
                method.is_static && method.name.eq_ignore_ascii_case(name)
                    && plan.parent.is_some_and(|parent| {
                        classes::resolve_method(&self.class_plans, parent, name)
                            .is_some_and(|(_, inherited)| !inherited.is_static
                                && inherited.visibility == execution::class_authority::Visibility::Private)
                    })
            })
        });
        if static_private_homonym {
            return Err(self.error("static method via object with inherited private homonym unsupported"));
        }
        let mut accepted_counts = [false; MAX_ARGS];
        let mut matches = self.class_plans.iter().enumerate()
            .flat_map(|(class, plan)| plan.methods.iter().map(move |method| (class, method)))
            .filter(|(_, method)| !method.is_static && !method.is_abstract && method.name.eq_ignore_ascii_case(name))
            .map(|(class, method)| (class, method.name, method.required, method.params, method.names, method.defaults));
        let throwable_method = execution::classes::ThrowableMethod::named(name).is_some();
        let first = matches.next();
        if first.is_none() && !throwable_method {
            // A public static method can be reached through an object. Use
            // the runtime callable resolver so the receiver selects the class.
            if self.linking && self.php_diagnostics && self.class_plans.iter().any(|plan|
                plan.methods.iter().any(|m|m.is_static && !m.is_abstract &&
                    m.visibility==execution::class_authority::Visibility::Public && m.name.eq_ignore_ascii_case(name))){
                let target=self.slot()?;
                let member=self.constant(Value::Bytes(self.class_identifier(name,false)?))?;
                self.emit(I::ArrayNew{dst:target})?;
                self.emit(I::ArraySet{array:target,key:None,src:receiver})?;
                self.emit(I::ArraySet{array:target,key:None,src:member})?;
                let dst=self.dynamic_function_call(target,d+1,site)?;
                self.emit(I::Clear{slot:target})?;
                return Ok(dst)
            }
            if self.linking && self.class_plans.iter().any(|p|p.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__call") && !m.is_static && m.params==2)){
                return self.missing_method(receiver,name,site,d);
            }
            // A missing method is a runtime failure. The nullsafe guard
            // must be able to skip both the lookup and all operand effects.
            if self.php_diagnostics && self.linking {
                if name.eq_ignore_ascii_case(b"bindTo")||name.eq_ignore_ascii_case(b"call"){
                    return self.closure_binding(receiver,name.eq_ignore_ascii_case(b"call"),d,site);
                }
                if name.eq_ignore_ascii_case(b"__invoke") && self.ts.iter().any(|t|matches!(t.k,K::Function|K::Fn)){
                    return self.dynamic_function_call(receiver,d+1,site);
                }
                let key=self.class_identifier(name,false)?;
                self.expect(K::Lp)?;
                self.emit_at(I::MissingMethod{receiver,name:key},site,0)?;
                if !self.eat(K::Rp){
                    let array=self.slot()?;
                    self.emit(I::ArrayNew{dst:array})?;
                    self.bind_arguments(&[],0,Some(array),d)?;
                }
                return self.constant(Value::Null);
            }
            return Err(self.error("unknown static instance method"));
        }
        accepted_counts[0] = throwable_method;
        let mut max_count = 0;
        let restricted=self.class_plans.iter().flat_map(|p|p.methods.iter()).any(|m|m.name.eq_ignore_ascii_case(name) && m.visibility!=execution::class_authority::Visibility::Public);
        let mut shared_name = throwable_method || restricted;
        if let Some((_, _, required, params, _, _)) = first {
            accepted_counts[required..=params].fill(true);
            max_count = params;
        }
        for (_, _, required, params, _, _) in matches {
            accepted_counts[required..=params].fill(true);
            max_count = max_count.max(params);
            shared_name = true;
        }
        let scoped=self.in_method && (!self.linking || receiver==0);
        if scoped && receiver!=0 { return Err(self.error("method receiver outside immutable this domain")); }
        if scoped || (self.php_diagnostics && first.is_some_and(|f|f.2>0) && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Rp)) { shared_name=true; }
        let object=if scoped {receiver}else{self.slot()?};
        // Resolve and retain the receiver before evaluating arguments.
        let named = if shared_name || self.in_method {
            let name = self.class_identifier(name, true)?;
            self.emit(I::MethodNamedReceiver { dst: object, src: receiver, name: name.share() })?;
            Some(name)
        } else {
            let (class, _, _, _, _, _) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            self.emit(I::MethodReceiver { dst: object, src: receiver, class })?;
            None
        };
        self.expect(K::Lp)?;
        let (args, supplied) = if named.is_some() {
            let args = self.positional_method_args(object, max_count, d)?;
            let supplied = args.len() - 1;
            if !accepted_counts[supplied] && !(self.php_diagnostics && supplied==0 && !throwable_method) { return Err(self.error("method argument count")); }
            (args, supplied)
        } else {
            let (_, _, _, count, names, defaults) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            let bound = self.bind_arguments(&names[..count], 0, None, d)?;
            self.fill_defaults(&bound[..count], &defaults, Some(object))?
        };
        let mut clear = [0; MAX_ARGS];
        clear[..args.len()].copy_from_slice(&args);
        let arg_count = args.len();
        let dst = self.slot()?;
        if let Some(name) = named {
            self.emit_at(I::MethodNamedCall { dst, name, args }, site, supplied)?;
        } else {
            let (class, declared_name, _, _, _, _) = first.ok_or_else(|| self.error("unknown static instance method"))?;
            let function = self.symbol_in(declared_name, Some(class))?;
            self.emit_at(I::MethodCall { dst, class, function, args }, site, supplied)?;
        }
        for &slot in &clear[usize::from(scoped)..arg_count] { self.emit(I::Clear { slot })?; }
        Ok(dst)
    }
    pub(super) fn class_metadata(&mut self,cost:usize)->Result<(),CompileError>{
        self.class_metadata_left=self.class_metadata_left.checked_sub(cost).ok_or_else(||self.error("class metadata limit"))?;Ok(())
    }
    pub(super) fn class_identifier(&self,n:&[u8],lower:bool)->Result<ByteString,CompileError>{
        if n.len()>execution::MAX_CLASS_NAME||n.len()>self.limits.string_bytes||!execution::classes::identifier(n){return Err(self.error("class member name limit"));}
        ByteString::from_byte_fn(n.len(),self.limits.string_bytes,|i|if lower{n[i].to_ascii_lowercase()}else{n[i]}).map_err(|_|self.error("class name reservation"))
    }
    pub(super) fn qualified_class_identifier(&self,n:&[u8],lower:bool)->Result<ByteString,CompileError>{
        if n.len()>execution::MAX_CLASS_NAME||n.len()>self.limits.string_bytes||!execution::classes::qualified_identifier(n){return Err(self.error("class name limit"));}
        ByteString::from_byte_fn(n.len(),self.limits.string_bytes,|i|if lower{n[i].to_ascii_lowercase()}else{n[i]}).map_err(|_|self.error("class name reservation"))
    }
    pub(super) fn class_declaration(&mut self)->Result<(),CompileError>{
        use execution::class_authority::{Field, Kind, TypeInfo, Visibility};
        self.eat(K::Readonly);
        let kind = if self.eat(K::Abstract) { self.eat(K::Readonly); self.expect(K::Class)?; Kind::Abstract }
            else if self.eat(K::Final) { self.eat(K::Readonly); self.expect(K::Class)?; Kind::Final }
            else if self.eat(K::Interface) { Kind::Interface }
            else { self.expect(K::Class)?; Kind::Concrete };
        let t=self.take();let K::Name(n)=t.k else{return Err(err(t.pos,"expected class name"));};
        let class=self.classes.len();
        if !self.class_plans.get(class).is_some_and(|p|p.name==n){return Err(err(t.pos,"class predeclaration mismatch"));}
        let name=self.qualified_class_identifier(n,true)?;
        self.class_metadata(execution::classes::class_name_cost(&name,self.limits).map_err(|_|self.error("class name metadata"))?)?;
        let mut descriptor = execution::Class { name, properties: Vec::new(), methods: Vec::new() };
        let plan=&self.class_plans[class];
        if plan.kind!=kind || plan.opening<self.at { return Err(err(t.pos,"class declaration plan mismatch")); }
        let parent=plan.parent;
        let readonly_class=plan.readonly;
        if parent.is_some_and(|i|self.class_plans[i].readonly!=readonly_class){return Err(err(t.pos,"readonly inheritance mismatch"));}
        let dynamic=plan.dynamic || parent.is_some_and(|i|self.type_infos[i].dynamic);
        if dynamic && readonly_class{return Err(err(t.pos,"dynamic readonly class"));}
        let interfaces=plan.interfaces;
        let constructor=classes::resolve_method(&self.class_plans,class,execution::classes::CONSTRUCTOR_NAME).filter(|(_,m)|!m.is_abstract).map(|(owner,m)|(owner,m.visibility));
        self.at=plan.opening; // Header grammar, names and graph have been verified by plans().
        self.expect(K::Lb)?;
        let mut fields=Vec::new();
        if let Some(parent) = parent {
            let inherited = &self.classes[parent];
            crate::memory::reserve(&mut fields,inherited.properties.len(),execution::MAX_CLASS_PROPERTIES).map_err(|_|self.error("inherited field metadata capacity"))?;
            for (i,_) in inherited.properties.iter().enumerate() {
                fields.push(self.type_infos[parent].fields.get(i).copied().unwrap_or(Field {slot:i as u8,readonly:false,owner:parent,prototype_owner:parent,visibility:Visibility::Public,setter:None,contract:None}));
            }
            let mut cost = 0usize;
            for (key, value) in &inherited.properties {
                cost = cost.checked_add(execution::classes::linked_property_cost(key, value, self.limits,true)
                    .map_err(|_| self.error("inherited property metadata"))?)
                    .ok_or_else(|| self.error("class metadata limit"))?;
                crate::memory::reserve(&mut descriptor.properties, 1, execution::MAX_CLASS_PROPERTIES)
                    .map_err(|_| self.error("inherited property capacity"))?;
                descriptor.properties.push((key.share(), value.share()));
            }
            // The method table stores body indices. Each body is still owned by
            // its declaring class and is shared by every inheriting descriptor.
            for (key, method) in inherited.methods.iter().map(|method| (&method.name, method)) {
                cost = cost.checked_add(execution::classes::name_cost(key, self.limits)
                    .map_err(|_| self.error("inherited method metadata"))?)
                    .ok_or_else(|| self.error("class metadata limit"))?;
                crate::memory::reserve(&mut descriptor.methods, 1, execution::MAX_CLASS_METHODS)
                    .map_err(|_| self.error("inherited method capacity"))?;
                descriptor.methods.push(execution::Method { name: key.share(), function: method.function });
            }
            self.class_metadata(cost)?;
        }
        let mut declared_properties = Vec::new();
        while !self.eat(K::Rb){
            let mut modifiers=classes::Modifiers::default();
            loop {
                match modifiers.setter(&self.ts,self.at) {
                    Ok(true)=>{self.at+=classes::SETTER_WIDTH;continue},
                    Err(error)=>return Err(classes::modifier_error(error,self.php_diagnostics,&mut self.declaration)),
                    Ok(false)=>{}
                }
                match modifiers.add(self.cur().k,self.cur().pos) {
                    Ok(true)=>{self.take();},
                    Ok(false)=>break,
                    Err(error)=>return Err(classes::modifier_error(error,self.php_diagnostics,&mut self.declaration)),
                }
            }
            let visibility=modifiers.visibility.unwrap_or(Visibility::Public);
            let is_static=modifiers.is_static;
            if modifiers.setter.is_some() && self.cur().k==K::Function {return Err(self.error("setter visibility requires a property"));}
            if self.cur().k==K::Function{
                let Some(Token{k:K::Name(n),..})=self.ts.get(self.at+1).copied() else{return Err(self.error("expected method name"));};
                let method=self.class_plans[class].methods.iter().find(|m|m.declaration==self.at).ok_or_else(||self.error("method predeclaration mismatch"))?;
                if method.is_static!=is_static || method.visibility!=visibility || method.is_final!=modifiers.is_final
                    || method.is_abstract!=(modifiers.is_abstract || kind==Kind::Interface) { return Err(self.error("method modifier mismatch")); }
                if method.is_abstract {
                    let end=method.signature_end;
                    let signature_cost=32usize+method.name.len()+method.params*32+end-method.return_type_start();
                    let defaults=method.defaults;
                    let params=method.params;
                    self.class_metadata(signature_cost)?;
                    for token in defaults[..params].iter().flatten() {
                        self.declared_default(*token)?;
                    }
                    // The declaration linker parsed every type contract once,
                    // independently of any executable scalar method frame.
                    self.at=end; self.expect(K::Semi)?;
                    continue;
                }
                let name=self.class_identifier(n,true)?;
                self.class_metadata(execution::classes::name_cost(&name,self.limits).map_err(|_|self.error("method metadata"))?)?;
                let function=self.declaration_inner(Some(class), is_static)?;
                if !is_static {
                    if let Some(inherited) = descriptor.methods.iter_mut().find(|m| m.name.as_bytes() == name.as_bytes()) {
                        inherited.function = function;
                    } else {
                        crate::memory::reserve(&mut descriptor.methods, 1, execution::MAX_CLASS_METHODS)
                            .map_err(|_| self.error("class method capacity"))?;
                        descriptor.methods.push(execution::Method { name, function });
                    }
                }
                continue;
            }
            if is_static { return Err(self.error("static properties unsupported")); }
            if kind==Kind::Interface || modifiers.is_abstract || modifiers.is_final || (!modifiers.readonly && modifiers.visibility.is_none() && modifiers.setter.is_none()) { return Err(self.error("invalid property declaration modifiers")); }
            let contract=parameters::property_prefix(&self.ts,self.at).map(|(c,next)|{self.at=next;c});
            let readonly=readonly_class || modifiers.readonly;
            if readonly {
                if contract.is_none() || self.ts.get(self.at+1).is_some_and(|t|t.k==K::Assign){return Err(self.error("invalid readonly declaration"));}
                if visibility==Visibility::Public && modifiers.setter.is_none(){modifiers.setter=Some(Visibility::Protected);}
            }
            if modifiers.setter.is_some_and(|set|contract.is_none() || set.rank()>visibility.rank()) {return Err(self.error("invalid property set visibility"));}
            if contract.is_some_and(|c|c.kind==execution::ParameterKind::Null) { return Err(self.error("unsupported property type")); }
            loop{
                let t=self.take();let K::Var(n)=t.k else{return Err(err(t.pos,"expected untyped public property"));};
                let name=self.class_identifier(n,false)?;
                if declared_properties.contains(&n) { return Err(err(t.pos, "duplicate property")); }
                crate::memory::reserve(&mut declared_properties, 1, execution::MAX_CLASS_PROPERTIES)
                    .map_err(|_| self.error("declared property capacity"))?;
                declared_properties.push(n);
                if readonly && self.cur().k==K::Assign{return Err(self.error("readonly default"));}
                let mut value = if self.eat(K::Assign) {
                    if self.php_diagnostics {
                        let (value, end, work) = constant_expression::evaluate_property(self)?;
                        self.at = end;
                        self.default_work = work;
                        value
                    } else {
                        self.default_value()?
                    }
                } else if contract.is_some() {
                    Value::Undefined
                } else {
                    Value::Null
                };
                if let Some(ty)=contract {
                    if !matches!(value,Value::Undefined) && !ty.accepts_default(&value) {
                        if matches!(value,Value::Null) {
                            return Err(self.declaration_error(t.pos,false,&[b"Default value for property of type ",ty.name(),b" may not be null. Use the nullable type ?",ty.name(),b" to allow null default value"]));
                        }
                        return Err(self.declaration_error(t.pos,false,&[b"Cannot use ",parameters::default_kind(&value),b" as default value for property ",self.class_plans[class].name,b"::$",n,b" of type ",ty.name()]));
                    }
                    if ty.kind==execution::ParameterKind::Float { if let Value::Int(n)=value { value=Value::Float(n as f64); } }
                }
                self.class_metadata(execution::classes::linked_property_cost(&name,&value,self.limits,true).map_err(|_|self.error("property metadata"))?)?;
                let mut field=Field {slot:fields.len() as u8,readonly,owner:class,prototype_owner:class,visibility,setter:modifiers.setter,contract};
                // Private properties belong to the declaring scope. Preserve the
                // inherited slot and allocate a new one for the same spelling.
                let inherited = descriptor.properties.iter().rposition(|(key, _)| key.as_bytes() == n);
                if let Some(index) = inherited.filter(|&i| !self.php_diagnostics || fields[i].visibility != Visibility::Private) {
                    let previous=fields[index];
                    field.slot=previous.slot;
                    if previous.readonly!=readonly{return Err(err(t.pos,"readonly mismatch"));}
                    let at=self.ts[self.class_plans[class].declaration].pos;
                    let parent_name=self.class_plans[previous.owner].name;
                    if previous.setter==Some(Visibility::Private) && previous.visibility!=Visibility::Private {
                        return Err(self.declaration_error(at,false,&[b"Cannot override final property ",parent_name,b"::$",n]));
                    }
                    if previous.visibility==Visibility::Private { return Err(self.error("private property shadowing needs distinct owner slots")); }
                    let class_pos=self.ts[self.class_plans[class].declaration].pos;
                    if visibility.rank()<previous.visibility.rank() {
                        return Err(self.declaration_error(class_pos,false,&[b"Access level to ",self.class_plans[class].name,b"::$",n,b" must be ",previous.visibility.label(),b" (as in class ",self.class_plans[previous.owner].name,b")",if previous.visibility==Visibility::Protected {b" or weaker".as_slice()}else{b""}]));
                    }
                    if modifiers.setter.unwrap_or(visibility).rank()<previous.setter.unwrap_or(previous.visibility).rank() {
                        let protected=previous.setter==Some(Visibility::Protected);
                        return Err(self.declaration_error(at,false,&[b"Set access level of ",self.class_plans[class].name,b"::$",n,b" must be ",
                            if protected {b"protected(set)"}else{b"omitted"},b" (as in class ",parent_name,b")",if protected{b" or weaker"}else{b""}]));
                    }
                    if previous.contract.map(execution::ParameterType::name)!=contract.map(execution::ParameterType::name) {
                        return Err(if let Some(previous_type)=previous.contract {
                            self.declaration_error(class_pos,false,&[b"Type of ",self.class_plans[class].name,b"::$",n,b" must be ",previous_type.name(),b" (as in class ",self.class_plans[previous.owner].name,b")"])
                        } else {
                            self.declaration_error(class_pos,false,&[b"Type of ",self.class_plans[class].name,b"::$",n,b" must not be defined (as in class ",self.class_plans[previous.owner].name,b")"])
                        });
                    }
                    field.prototype_owner=previous.prototype_owner;
                    descriptor.properties[index].1=value;
                    fields[index]=field;
                } else {
                    crate::memory::reserve(&mut descriptor.properties, 1, execution::MAX_CLASS_PROPERTIES)
                        .map_err(|_| self.error("class property capacity"))?;
                    crate::memory::reserve(&mut fields,1,execution::MAX_CLASS_PROPERTIES).map_err(|_|self.error("field metadata capacity"))?;
                    descriptor.properties.push((name, value)); fields.push(field);
                }
                if !self.eat(K::Comma){break;}
            }
            self.expect(K::Semi)?;
        }
        crate::memory::reserve(&mut self.classes,1,execution::MAX_CLASSES).map_err(|_|self.error("class capacity"))?;
        descriptor.methods.sort_unstable_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        // Ordinary public, untyped modules retain their original lookup cost.
        if fields.iter().all(|f| f.visibility == Visibility::Public && f.contract.is_none())
            && descriptor.properties.iter().all(|(_, value)| !matches!(value, Value::Array(_)))
        {
            fields.clear();
        }
        else { self.class_metadata(fields.len().checked_mul(32).ok_or_else(||self.error("field metadata limit"))?)?; }
        crate::memory::reserve(&mut self.type_infos,1,execution::MAX_CLASSES).map_err(|_|self.error("type graph capacity"))?;
        self.type_infos.push(TypeInfo {declared:Vec::new(),readonly_class,dynamic,kind,interfaces,fields,constructor});
        self.classes.push(descriptor);Ok(())
    }
}
