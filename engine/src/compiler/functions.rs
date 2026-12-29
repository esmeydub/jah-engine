use super::*;

impl<'a> Parser<'a> {
    pub(super) fn call(&mut self,name:&'a [u8],d:usize,site:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        if name.eq_ignore_ascii_case(b"is_a") || name.eq_ignore_ascii_case(b"is_subclass_of"){
            let strict=name.eq_ignore_ascii_case(b"is_subclass_of");
            self.expect(K::Lp)?;
            let src=self.slot()?;
            let value=self.expr(0,d+1)?;
            self.emit(I::Copy{dst:src,src:value})?;
            self.expect(K::Comma)?;
            let rhs=self.expr(0,d+1)?;
            let allow_string=if self.eat(K::Comma){match self.take().k{K::True=>true,K::False=>false,_=>return Err(self.error("expected boolean allow_string"))}}else{strict};
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::Relation{dst,src,rhs,strict,allow_string,dynamic:false},site,2)?;
            self.emit(I::Clear{slot:src})?;
            return Ok(dst);
        }
        if self.php_diagnostics && name.eq_ignore_ascii_case(b"get_parent_class") {
            self.expect(K::Lp)?;
            let [src, ..]=self.bind_arguments(&[Some(b"object_or_class")],0,None,d)?;
            let handled=src.is_none()&&self.handlers.is_some();
            if handled {
                let msg=ByteString::from_bytes(b"Calling get_parent_class() without arguments is deprecated",self.limits.string_bytes)
                    .map_err(|_|self.error("diagnostic message capacity"))?;
                let msg=self.constant(Value::Bytes(msg))?;
                self.diagnostic_event(execution::DiagnosticEvent::BuiltinDeprecation,msg,None,site)?;
            }
            let dst=self.slot()?;
            self.emit_at(I::ParentClass{dst,src,handled},site,usize::from(src.is_some()))?;
            if let Some(slot)=src{self.emit(I::Clear{slot})?;}
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"get_called_class") {
            self.expect(K::Lp)?;self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::CalledClass{dst},site,0)?;
            return Ok(dst);
        }
        let count=name.eq_ignore_ascii_case(b"func_num_args");
        let single=name.eq_ignore_ascii_case(b"func_get_arg");
        if count || single || name.eq_ignore_ascii_case(b"func_get_args") {
            self.expect(K::Lp)?;
            let index=if single {Some(self.expr(0,d+1)?)}else{None};
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::FrameArgs{dst,index,count},site,0)?;
            return Ok(dst);
        }
        if self.request.is_some() {
            if let Some(dst)=self.request_builtin(name,d,site)? {return Ok(dst)}
        }
        if self.handlers.is_some() {
            if let Some(dst)=self.handler_builtin(name,d,site)? {return Ok(dst)}
        }
        if self.linking && (name.eq_ignore_ascii_case(b"exit")||name.eq_ignore_ascii_case(b"die")){
            self.expect(K::Lp)?;
            let args=self.bind_arguments(&[Some(b"status".as_slice())],0,None,d)?;
            let src=match args[0]{Some(s)=>s,None=>self.constant(Value::Int(0))?};
            self.emit_at(I::Terminate{src},site,usize::from(args[0].is_some()))?;
            return self.constant(Value::Null)
        }
        if name.eq_ignore_ascii_case(b"dirname") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Name(v) if v.eq_ignore_ascii_case(b"__FILE__")))
            && self.ts.get(self.at+2).is_some_and(|t|t.k==K::Rp){
            self.expect(K::Lp)?;self.take();self.expect(K::Rp)?;
            let path=self.source_constant(SourceConstant::Directory,site)?;
            return self.constant(path)
        }
        if (name.eq_ignore_ascii_case(b"get_required_files")||name.eq_ignore_ascii_case(b"get_included_files"))&&!self.in_method {
            // Single-unit case. File linking lowers the multi-file registry at each top-level call.
            self.expect(K::Lp)?;self.expect(K::Rp)?;
            let file=self.source_constant(SourceConstant::File,site)?;
            let src=self.constant(file)?;
            let dst=self.slot()?;
            self.emit(I::ArrayNew{dst})?;
            self.emit(I::ArraySet{array:dst,key:None,src})?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"debug_print_backtrace") || name.eq_ignore_ascii_case(b"debug_backtrace"){
            self.expect(K::Lp)?;
            let args=self.bind_arguments(&[Some(b"options".as_slice()),Some(b"limit".as_slice())],0,None,d)?;
            let dst=self.slot()?;
            self.emit_at(I::PrintTrace{table:name.eq_ignore_ascii_case(b"debug_backtrace"),dst,options:args[0],limit:args[1]},site,args.iter().flatten().count())?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"ini_set") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Str(b"zend.enable_gc",_))){
            self.expect(K::Lp)?;
            self.take();
            self.expect(K::Comma)?;
            let enable=match self.take().k {
                K::Str(b"0",_)|K::Num(b"0")=>Some(false),
                K::Str(b"1",_)|K::Num(b"1")=>Some(true),
                _=>return Err(self.error("unsupported GC setting"))
            };
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::GcControl{dst,enable,ini:true},site,2)?;
            return Ok(dst)
        }
        let ini=name.eq_ignore_ascii_case(b"ini_get") && self.ts.get(self.at+1).is_some_and(|t|matches!(t.k,K::Str(b"zend.enable_gc",_)));
        if ini || [b"gc_enable".as_slice(),b"gc_disable",b"gc_enabled"].iter().any(|n|name.eq_ignore_ascii_case(n)){
            self.expect(K::Lp)?;
            if ini{self.take();}
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            let enable=if ini || name.eq_ignore_ascii_case(b"gc_enabled"){None}else{Some(name.eq_ignore_ascii_case(b"gc_enable"))};
            self.emit_at(I::GcControl{dst,enable,ini},site,usize::from(ini))?;
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"min") || name.eq_ignore_ascii_case(b"max") {
            self.expect(K::Lp)?;
            let values = self.slot()?;
            self.emit(I::ArrayNew { dst: values })?;
            let mut supplied = 0;
            while !self.eat(K::Rp) {
                // Keep one bounded argument table rather than requiring a
                // function frame with one slot per variadic parameter.
                let value = self.expr(0, d + 1)?;
                self.emit(I::ArraySet { array: values, key: None, src: value })?;
                if !self.vars.iter().any(|&(_, slot)| slot == value) {
                    self.emit(I::Clear { slot: value })?;
                }
                supplied += 1;
                if !self.eat(K::Comma) {
                    self.expect(K::Rp)?;
                    break;
                }
            }
            let dst = self.slot()?;
            let op = if name.eq_ignore_ascii_case(b"min") {
                execution::Sequence::Minimum
            } else {
                execution::Sequence::Maximum
            };
            let mut args = Vec::new();
            crate::memory::reserve(&mut args, 1, MAX_ARGS).map_err(|_| self.error("argument capacity"))?;
            args.push(values);
            self.emit_at(I::Sequence { dst, op, args }, site, supplied)?;
            self.emit(I::Clear { slot: values })?;
            return Ok(dst);
        }
        if let Some(op)=execution::Sequence::named(name).filter(|op| !op.moves_cursor() ||
            self.ts.get(self.at+1).is_some_and(|t| matches!(t.k,K::Var(_))) &&
            self.ts.get(self.at+2).is_some_and(|t| matches!(t.k,K::Rp|K::Ls|K::Comma))) {
            self.expect(K::Lp)?;
            let mut args=Vec::new();
            if op.mutates(){
                let root=self.named_slot()?;
                if op.moves_cursor(){
                    crate::memory::reserve(&mut args,2,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
                    args.push(root);
                    if self.eat(K::Ls){
                        let key=self.expr(0,d+1)?;
                        self.expect(K::Rs)?;
                        let saved=self.slot()?;
                        self.emit(I::Copy{dst:saved,src:key})?;
                        args.push(saved);
                    }
                    self.eat(K::Comma);
                    self.expect(K::Rp)?;
                }else if self.eat(K::Comma){args=self.positional_method_args(root,MAX_ARGS-1,d)?;}
                else{self.expect(K::Rp)?;crate::memory::reserve(&mut args,1,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;args.push(root);}
            }else{
                let names=op.parameter_names();
                let bound=self.bind_arguments(names.unwrap_or(&[None;MAX_ARGS]),0,None,d)?;
                if let Some(names)=names {
                    let required=op.required_parameters();
                    if names.len()<required || bound[..required].iter().any(Option::is_none){
                        return Err(self.error("missing required argument"));
                    }
                }
                crate::memory::reserve(&mut args,MAX_ARGS,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
                args.extend(bound.into_iter().flatten());
            }
            let argc=args.len();
            if !op.accepts(argc){return Err(self.error("unsupported argument count"));}
            let dst=self.slot()?;
            let mut cleanup=[0;MAX_ARGS];
            cleanup[..argc].copy_from_slice(&args);
            self.emit_at(I::Sequence{dst,op,args},site,argc)?;
            for &slot in &cleanup[usize::from(op.mutates())..argc]{self.emit(I::Clear{slot})?;}
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"array_push"){
            self.expect(K::Lp)?;
            let array=self.named_slot()?;
            let args=if self.eat(K::Comma){self.positional_method_args(array,MAX_ARGS-1,d)?}
                else{self.expect(K::Rp)?;Vec::new()};
            let dst=self.slot()?;
            self.emit_at(I::ArrayCount{dst,array},site,args.len())?;
            for &src in args.iter().skip(1){
                self.emit_at(I::ArraySet{array,key:None,src},site,args.len())?;
                self.emit(I::Clear{slot:src})?;
            }
            if args.len()>1{self.emit(I::ArrayCount{dst,array})?;}
            return Ok(dst)
        }
        if name.eq_ignore_ascii_case(b"get_object_vars") {
            self.expect(K::Lp)?;
            let src=self.expr(0,d+1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst=self.slot()?;
            self.emit_at(I::ObjectVars{dst,src},site,1)?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"call_user_func_array") {
            self.callback_dispatch = true;
            // Preserve evaluation order and capture the callable before evaluating
            // the argument table. Named top-level arguments may only name the
            // respective native parameters, not forwarded user parameters.
            self.expect(K::Lp)?;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if label != b"callback" { return Err(self.error("unknown callback argument label")); }
                    self.take(); self.expect(K::Colon)?;
                }
            }
            let callback = self.expr(0, d + 1)?;
            let captured = self.slot()?;
            self.emit(I::Copy { dst: captured, src: callback })?;
            self.expect(K::Comma)?;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if label != b"args" { return Err(self.error("unknown args argument label")); }
                    self.take(); self.expect(K::Colon)?;
                }
            }
            let values = self.expr(0, d + 1)?;
            let captured_values = self.slot()?;
            self.emit(I::Copy { dst: captured_values, src: values })?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::DynamicArrayCall { dst, callable: captured, arguments: captured_values }, site, 2)?;
            self.emit(I::Clear { slot: captured })?;
            self.emit(I::Clear { slot: captured_values })?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"call_user_func") {
            self.callback_dispatch = true;
            self.expect(K::Lp)?;
            if self.eat(K::Rp) { return Err(self.error("callback argument required")); }
            let mut named = false;
            if let K::Name(label) = self.cur().k {
                if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon) {
                    if label != b"callback" { return Err(self.error("unknown callback argument label")); }
                    self.take(); self.expect(K::Colon)?;
                    named = true;
                }
            }
            let callback = self.expr(0,d+1)?;
            if named && self.cur().k != K::Rp {
                // A positional argument after a named callback is invalid PHP.
                // Named forwarding remains a separate, unverified contract.
                return Err(self.error("positional argument after named argument"));
            }
            return self.callback_tail(callback,d,site);
        }
        self.expect(K::Lp)?;
        if [b"array_merge".as_slice(),b"array_keys",b"array_values",b"array_map"].iter().any(|n|name.eq_ignore_ascii_case(n)){
            return self.array_builtin(name,d,site)
        }
        if name.eq_ignore_ascii_case(b"printf") || name.eq_ignore_ascii_case(b"sprintf") {
            return self.formatted(name.eq_ignore_ascii_case(b"printf"),d);
        }
        if name.eq_ignore_ascii_case(b"error_reporting"){
            let bound=self.bind_arguments(&[Some(b"error_level".as_slice())],0,None,d)?;
            let src=match bound[0]{Some(slot)=>slot,None=>self.constant(Value::Null)?};
            let dst=self.slot()?;
            self.emit(I::ErrorReporting{dst,src})?;
            return Ok(dst)
        }
        if global_constants::builtin(name) { return self.global_constant_call(name, d, site); }
        if name.eq_ignore_ascii_case(b"var_dump") { return self.var_dump(d,site); }
        if name.eq_ignore_ascii_case(b"print_r") {
            let names = [Some(b"value".as_slice()), Some(b"return".as_slice())];
            let [value, return_flag, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = value.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::PrintR { dst, src, return_flag }, site, 1 + usize::from(return_flag.is_some()))?;
            for slot in [Some(src), return_flag].into_iter().flatten() { self.emit(I::Clear { slot })?; }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"method_exists") {
            let names: &[Option<&[u8]>] = &[Some(b"object_or_class"), Some(b"method")];
            let bound = self.bind_arguments(names, 0, None, d)?;
            let receiver = bound[0].ok_or_else(|| self.error("missing required argument"))?;
            let member = bound[1].ok_or_else(|| self.error("missing required argument"))?;
            let input = self.slot()?;
            self.emit(I::ArrayNew { dst: input })?;
            self.emit(I::ArraySet { array: input, key: None, src: receiver })?;
            self.emit(I::ArraySet { array: input, key: None, src: member })?;
            let dst = self.slot()?;
            self.emit_at(I::TypeInspect { dst, src: input, op: execution::TypeOperation::MethodExists }, site, 2)?;
            self.emit(I::Clear { slot: input })?;
            for slot in [receiver, member] { self.emit(I::Clear { slot })?; }
            return Ok(dst);
        }
        if let Some(op) = execution::TypeOperation::named(name) {
            // Ordered static defaults and declaration scopes require the unit interpreter.
            if matches!(op, execution::TypeOperation::ClassVars) {
                self.class_defaults = true;
            }
            // Pair-shaped native predicates borrow two PHP-owned operands in
            // source evaluation order, including references and object edges.
            if matches!(op, execution::TypeOperation::ArrayKeyExists | execution::TypeOperation::PropertyExists
                | execution::TypeOperation::StrContains | execution::TypeOperation::StrStartsWith | execution::TypeOperation::StrEndsWith)
            {
                let names: &[Option<&[u8]>] = match op {
                    execution::TypeOperation::ArrayKeyExists => &[Some(b"key"), Some(b"array")],
                    execution::TypeOperation::PropertyExists => &[Some(b"object_or_class"), Some(b"property")],
                    _ => &[Some(b"haystack"), Some(b"needle")],
                };
                let bound = self.bind_arguments(names, 0, None, d)?;
                let first = bound[0].ok_or_else(|| self.error("missing required argument"))?;
                let second = bound[1].ok_or_else(|| self.error("missing required argument"))?;
                let input = self.slot()?;
                self.emit(I::ArrayNew { dst: input })?;
                self.emit(I::ArraySet { array: input, key: None, src: first })?;
                self.emit(I::ArraySet { array: input, key: None, src: second })?;
                let dst = self.slot()?;
                self.emit_at(I::TypeInspect { dst, src: input, op }, site, 2)?;
                self.emit(I::Clear { slot: input })?;
                self.emit(I::Clear { slot: first })?;
                self.emit(I::Clear { slot: second })?;
                return Ok(dst);
            }
            if matches!(op, execution::TypeOperation::ClassExists | execution::TypeOperation::InterfaceExists | execution::TypeOperation::FunctionExists) {
                let names: &[Option<&[u8]>] = if op == execution::TypeOperation::FunctionExists {
                    &[Some(b"function")]
                } else {
                    if op == execution::TypeOperation::InterfaceExists {
                        &[Some(b"interface"), Some(b"autoload")]
                    } else {
                        &[Some(b"class"), Some(b"autoload")]
                    }
                };
                let bound = self.bind_arguments(names, 0, None, d)?;
                let src = bound[0].ok_or_else(|| self.error("missing required argument"))?;
                let supplied = bound.iter().take(names.len()).filter(|value| value.is_some()).count();
                let dst = self.slot()?;
                self.emit_at(I::TypeInspect { dst, src, op }, site, supplied)?;
                // Evaluate optional autoload in the original argument order.
                // The VM currently has no registered autoload handlers.
                for slot in bound.iter().take(names.len()).flatten() {
                    self.emit(I::Clear { slot: *slot })?;
                }
                return Ok(dst);
            }
            // One argument, no later argument effects to snapshot. Borrow its
            // resolved value directly, avoiding an extra array/object owner.
            let native_parameter: &[u8] = match op {
                execution::TypeOperation::Chr => b"codepoint",
                execution::TypeOperation::Ord => b"character",
                execution::TypeOperation::IsNan | execution::TypeOperation::IsFinite
                    | execution::TypeOperation::IsInfinite => b"num",
                execution::TypeOperation::ArrayIsList => b"array",
                _ => b"value",
            };
            if let K::Name(parameter) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if parameter != native_parameter { return Err(self.error("unknown named argument")); }
                    self.take();
                    self.expect(K::Colon)?;
                }
            }
            let src = self.expr(0, d + 1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            self.emit_at(I::TypeInspect { dst, src, op }, site, 1)?;
            if !self.vars.iter().any(|(_, slot)| *slot == src) {
                self.emit(I::Clear { slot: src })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"get_class") {
            if let Some(owner)=self.lexical_class.filter(|_|self.cur().k==K::Rp){
                self.expect(K::Rp)?;
                let dst=self.slot()?;
                self.emit_at(I::LexicalClass{dst,owner},site,0)?;
                return Ok(dst);
            }
            let names = [Some(b"object".as_slice())];
            let [src, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("get_class requires an explicit object"))?;
            let dst = self.slot()?;
            self.emit_at(I::GetClass { dst, src }, site, 1)?;
            self.emit(I::Clear { slot: src })?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"bin2hex") {
            let names = [Some(b"string".as_slice())];
            let [src, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::Bin2Hex { dst, src }, site, 1)?;
            self.emit(I::Clear { slot: src })?;
            return Ok(dst);
        }
        if let Some((bounded, ignore_case)) = string_comparison_options(name) {
            let names = [Some(b"string1".as_slice()), Some(b"string2".as_slice()), Some(b"length".as_slice())];
            let count = if bounded { 3 } else { 2 };
            let [left, right, length, ..] = self.bind_arguments(&names[..count], 0, None, d)?;
            let left = left.ok_or_else(|| self.error("missing required argument"))?;
            let right = right.ok_or_else(|| self.error("missing required argument"))?;
            if bounded && length.is_none() { return Err(self.error("missing required argument")); }
            let dst = self.slot()?;
            self.emit_at(I::StringCompare { dst, left, right, length, ignore_case }, site, count)?;
            for slot in [Some(left), Some(right), length].into_iter().flatten() {
                self.emit(I::Clear { slot })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"strlen") {
            if let K::Name(parameter) = self.cur().k {
                if self.ts.get(self.at + 1).is_some_and(|token| token.k == K::Colon) {
                    if parameter != b"string" { return Err(self.error("unknown strlen argument")); }
                    self.take();
                    self.expect(K::Colon)?;
                }
            }
            let src = self.expr(0, d + 1)?;
            self.eat(K::Comma);
            self.expect(K::Rp)?;
            let dst = self.slot()?;
            let src=if self.handlers.is_some()&&!self.in_method {
                self.diagnostic_event(execution::DiagnosticEvent::Length,src,None,site)?
            }else{src};
            self.emit_at(I::StringLength { dst, src },site,1)?;
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"range") {
            let names = [Some(b"start".as_slice()), Some(b"end".as_slice()), Some(b"step".as_slice())];
            let [start, end, step, ..] = self.bind_arguments(&names, 0, None, d)?;
            let start = start.ok_or_else(|| self.error("missing required argument"))?;
            let end = end.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::IntegerRange { dst, start, end, step }, site, if step.is_some() { 3 } else { 2 })?;
            for slot in [Some(start), Some(end), step].into_iter().flatten() {
                self.emit(I::Clear { slot })?;
            }
            return Ok(dst);
        }
        if name.eq_ignore_ascii_case(b"str_repeat") {
            let names = [Some(b"string".as_slice()), Some(b"times".as_slice())];
            let [src, times, ..] = self.bind_arguments(&names, 0, None, d)?;
            let src = src.ok_or_else(|| self.error("missing required argument"))?;
            let times = times.ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::StringRepeat { dst, src, times }, site, 2)?;
            self.emit(I::Clear { slot: src })?;
            self.emit(I::Clear { slot: times })?;
            return Ok(dst);
        }
        let intdiv = name.eq_ignore_ascii_case(b"intdiv");
        let (mask, defaults, names, count, variadic) = if intdiv {
            let mut names = [None; MAX_ARGS];
            names[0] = Some(b"num1".as_slice());
            names[1] = Some(b"num2".as_slice());
            (0, [None; MAX_ARGS], names, 2, false)
        } else {
            self.signatures.iter().find(|signature| signature.name.eq_ignore_ascii_case(name))
                .map(|s| (s.mask, s.defaults, s.names, s.count, s.variadic))
                .ok_or_else(|| self.error("unknown function"))?
        };
        // Parse and snapshot in source order, independently of parameter order.
        let fixed=if variadic {count-1}else{count};
        let rest=if variadic {let dst=self.slot()?;self.emit(I::ArrayNew{dst})?;Some(dst)}else{None};
        let bound = self.bind_arguments(&names[..fixed], mask, rest, d)?;
        if intdiv {
            let left = bound[0].ok_or_else(|| self.error("missing required argument"))?;
            let right = bound[1].ok_or_else(|| self.error("missing required argument"))?;
            let dst = self.slot()?;
            self.emit_at(I::IntDiv { dst, left, right }, site, 2)?;
            self.emit(I::Clear { slot: left })?;
            self.emit(I::Clear { slot: right })?;
            return Ok(dst);
        }
        // Let the runtime bind an incomplete positional call so that a
        // surrounding catch sees the same error as a dynamic invocation.
        let passed=bound[..fixed].iter().take_while(|a|a.is_some()).count();
        if self.php_diagnostics && mask==0 && !variadic && passed<fixed &&
           defaults[passed].is_none() && bound[passed..fixed].iter().all(Option::is_none) {
            let callable=self.constant(Value::Bytes(self.class_identifier(name,false)?))?;
            let mut args=Vec::new();
            crate::memory::reserve(&mut args,passed,MAX_ARGS).map_err(|_|self.error("argument capacity"))?;
            args.extend(bound[..passed].iter().flatten().copied());
            let dst=self.slot()?;
            self.emit_at(I::DynamicCall{dst,callable,args},site,passed)?;
            return Ok(dst);
        }
        // Fill only missing parameters, then pass slots in declaration order.
        let (mut args, supplied) = self.fill_defaults(&bound[..fixed], &defaults, None)?;
        if let Some(rest)=rest{
            crate::memory::reserve(&mut args,1,MAX_ARGS).map_err(|_| self.error("argument capacity"))?;
            args.push(rest);
        }
        let function=self.symbol(name)?; let dst=self.slot()?;
        let mut clear=Vec::new(); clear.try_reserve_exact(args.len()).map_err(|_|self.error("argument cleanup reservation"))?;
        clear.extend_from_slice(&args);
        self.emit_at(I::Call{dst,function,args}, site, supplied)?;
        for slot in clear {self.emit(I::Clear{slot})?;} Ok(dst)
    }
    pub(super) fn fill_defaults(
        &mut self, bound: &[Option<usize>], defaults: &[Option<usize>; MAX_ARGS], receiver: Option<usize>,
    ) -> Result<(Vec<usize>, usize), CompileError> {
        let supplied = bound.iter().rposition(Option::is_some).map_or(0, |index| index + 1);
        let mut args = Vec::new();
        crate::memory::reserve(&mut args, bound.len() + usize::from(receiver.is_some()), MAX_ARGS)
            .map_err(|_| self.error("argument capacity"))?;
        args.extend(receiver);
        for (index, argument) in bound.iter().enumerate() {
            let slot = if let Some(slot) = argument {
                *slot
            } else {
                let token = defaults[index].ok_or_else(|| self.error(if index < supplied {
                    "missing argument before a supplied parameter"
                } else {
                    "missing required argument"
                }))?;
                let value = self.declared_default(token)?;
                self.constant(value)?
            };
            args.push(slot);
        }
        Ok((args, supplied))
    }
    // A constructor-free allocation has a unique compiler-owned temporary.
    // Once the argument slot owns it there is no additional receiver root.
    pub(super) fn capture_argument(&mut self,dst:usize,src:usize)->Result<(),CompileError>{
        let fresh=matches!(self.code.last(),Some(I::ClassNew{dst,..}|I::CloneObject{dst,..}) if *dst==src) || matches!(self.code.get(self.code.len().saturating_sub(2)),Some(I::CloneCall{args,..}) if args.first()==Some(&src));
        self.emit(I::Copy{dst,src})?;
        if fresh {self.emit(I::Clear{slot:src})?;}
        Ok(())
    }
    pub(super) fn bind_arguments(
        &mut self, names: &[Option<&[u8]>], mask: u32, rest: Option<usize>, d: usize,
    ) -> Result<[Option<usize>; MAX_ARGS], CompileError> {
        let fixed = names.len();
        let mut extra_names=[None;MAX_ARGS];let mut supplied=0;let mut unpacked=false;
        let mut bound=[None;MAX_ARGS]; let mut positional=0; let mut named=false;
        if !self.eat(K::Rp){loop{
            let label=match self.cur().k {
                K::Name(n) if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon)=>Some(n),
                // PHP allows this keyword as a named argument label (print_r).
                K::Return if self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon)
                    && names.contains(&Some(b"return".as_slice())) => Some(b"return".as_slice()),
                _=>None,
            };
            if supplied>=MAX_ARGS{return Err(self.error("unsupported argument count"));}
            supplied+=1;
            let index=if let Some(label)=label {
                self.take();self.expect(K::Colon)?;named=true;
                match names.iter().position(|n|*n==Some(label)) {
                    Some(i)=>i,None if rest.is_some()=>fixed,None=>return Err(self.error("unknown named argument")),
                }
            }else{
                if named{return Err(self.error("positional argument after named argument"));}
                let index=positional;positional+=1;index
            };
            if index>=fixed {
                let array=rest.ok_or_else(||self.error("unsupported argument count"))?;
                // The PHP frontend can raise catchable duplicate-name and ordering errors.
                if self.php_diagnostics && fixed==0 && label.is_none() && self.eat(K::Ellipsis){
                    unpacked=true;
                    let site=self.cur().pos;
                    let src=self.expr(0,d+1)?;
                    self.spread=true; self.collect_array(array,src,link::Collect::Spread,site)?;
                    if self.eat(K::Rp){break;}self.expect(K::Comma)?;if self.eat(K::Rp){break;}continue;
                }
                if unpacked && label.is_none(){return Err(self.error("positional argument after unpacking"));}
                let key=if let Some(label)=label {
                    if extra_names.contains(&Some(label)){return Err(self.error("duplicate variadic named argument"));}
                    extra_names[supplied-1]=Some(label);
                    let bytes=ByteString::from_bytes(label,self.limits.string_bytes).map_err(|_|self.error("argument name capacity"))?;
                    Some(self.constant(Value::Bytes(bytes))?)
                }else{None};
                let src=self.expr(0,d+1)?;
                if unpacked{if let Some(key)=key{self.emit(I::SpreadCheck{array,key})?;}}
                self.emit(I::ArraySet{array,key,src})?;
                if self.eat(K::Rp){break;}self.expect(K::Comma)?;if self.eat(K::Rp){break;}continue;
            }
            if bound[index].is_some(){return Err(self.error("duplicate argument"));}
            let by_ref=mask & (1u32 << index) != 0;
            let temp=self.slot()?;
            if by_ref {
                self.reference_source(temp,d+1)?;
                if !matches!(self.cur().k,K::Comma|K::Rp){return Err(self.error("reference argument must be a simple variable, property or element"));}
            } else {let arg=self.expr(0,d+1)?;self.capture_argument(temp,arg)?;}
            bound[index]=Some(temp);
            if self.eat(K::Rp){break;} self.expect(K::Comma)?; if self.eat(K::Rp){break;}
        }}
        Ok(bound)
    }


    // A closure has its own formals, including an optional final rest register,
    // but uses the existing entry and
    // return contracts. Its lexical type scope is not method access authority.
}
