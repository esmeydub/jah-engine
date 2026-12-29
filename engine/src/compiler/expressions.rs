use super::*;

impl<'a> Parser<'a> {
    pub(super) fn prefix(&mut self,d:usize) -> Result<usize,CompileError> {
        self.depth(d)?; let t=self.take();
        let v=match t.k {
            K::Cast(kind)=>{let src=self.expr(70,d+1)?;let dst=self.slot()?;self.emit(I::Cast{dst,kind,src})?;return Ok(dst);},
            K::BoolCast=>{let src=self.expr(70,d+1)?;let dst=self.slot()?;self.emit(I::Truth{dst,src,negate:false})?;return Ok(dst);},
            K::Silence=>{
                self.emit_at(I::Silence{begin:true},t.pos,0)?;
                let src=self.expr(70,d+1)?;
                // A plain variable otherwise stays unread until its consumer.
                let dst=self.slot()?;
                self.emit_at(I::Copy{dst,src},t.pos,0)?;
                self.emit_at(I::Silence{begin:false},t.pos,0)?;
                return Ok(dst)
            },
            K::Not=>{let src=self.expr(60,d+1)?;let dst=self.slot()?;self.emit(I::Truth{dst,src,negate:true})?;return Ok(dst);},
            K::Var(n)=>{
                let target=self.variable(n)?;
                if self.cur().k == K::Lp {
                    let target=self.handler_read(target,t.pos)?;
                    return self.dynamic_function_call(target,d+1,t.pos);
                }
                if matches!(self.cur().k,K::Inc|K::Dec){
                    let op=self.take().k;
                    if self.cur().k==K::NullsafeMember {return Err(self.error("nullsafe operator in write context"));}
                    return self.update_expression(target,op,false);
                }
                if self.path_update_ahead(){return self.compound_update(target,None,d);}
                return self.handler_read(target,t.pos);
            },
            K::Inc|K::Dec=>{
                let target=self.named_slot()?;
                if self.cur().k==K::NullsafeMember {return Err(self.error("nullsafe operator in write context"));}
                if matches!(self.cur().k,K::Ls|K::Member){return self.compound_update(target,Some(t.k),d);}
                return self.update_expression(target,t.k,true);
            },
            K::FoldedName(name) => {
                let lower=ByteString::from_byte_fn(name.len(),self.limits.string_bytes,|i|name[i].to_ascii_lowercase()).map_err(|_|self.error("alias capacity"))?;
                return self.constant(Value::Bytes(lower));
            },
            K::NameLiteral(name) => {
                let value = ByteString::from_bytes(name, self.limits.string_bytes).map_err(|_| err(t.pos, "name literal capacity"))?;
                return self.constant(Value::Bytes(value));
            },
            K::ConstantName(name, fallback) => return self.read_global_constant(name, fallback, t.pos),
            K::Name(name) => {
                if self.linking && name.eq_ignore_ascii_case(b"clone") {
                    if self.destructors {return Err(err(t.pos,"clone with destructor tracking"));}
                    let start=self.code.len();
                    let first=self.slots;
                    let src=self.expr(90,d+1)?;
                    // A receiver allocated only to evaluate this operand can
                    // die before the copy. Never drop named variables or a
                    // receiver borrowed from the surrounding expression.
                    let end=self.code.len();
                    for pc in start..end {
                        if let I::ClassNew{dst:temp,..}|I::ObjectNew{dst:temp}=self.code[pc] {
                            if temp!=src && temp>=first && !self.vars.iter().any(|(_,s)|*s==temp){
                                self.emit(I::Clear{slot:temp})?;
                            }
                        }
                    }
                    let temporary=src>=first && !self.vars.iter().any(|(_,s)|*s==src)
                        && self.code[start..end].iter().any(|i|matches!(i,
                            I::ClassNew{dst,..}|I::ObjectNew{dst}|I::MethodCall{dst,..}|
                            I::MethodNamedCall{dst,..}|I::PropertyGet{dst,..} if *dst==src));
                    let dst=self.slot()?;
                    self.emit_at(I::CloneObject{dst,src,temporary},t.pos,0)?;
                    if self.class_plans.iter().any(|p|p.methods.iter().any(|m|m.name.eq_ignore_ascii_case(b"__clone"))){
                        let mut args=Vec::new();
                        crate::memory::reserve(&mut args,1,1).map_err(|_|self.error("clone receiver capacity"))?;
                        args.push(dst);
                        let ignored=self.slot()?;
                        self.emit_at(I::CloneCall{dst:ignored,args},t.pos,0)?;
                    }
                    return Ok(dst);
                }
                if self.eat(K::Scope) { return self.static_call(name, d + 1, t.pos); }
                if self.cur().k != K::Lp {
                    if name == b"PHP_EOL" { return self.platform_eol(t.pos); }
                    if let Some(kind) = SourceConstant::named(name) {
                        let value = self.source_constant(kind, t.pos)?;
                        return self.constant(value);
                    }
                    if let Some(value) = integer_constant(name) {
                        return self.constant(Value::Int(value));
                    }
                    return self.read_global_constant(name, None, t.pos);
                }
                return self.call(name, d + 1, t.pos);
            },
            K::NamespaceSeparator => {
                let member = self.take();
                if let K::Name(name) = member.k {
                    if self.cur().k != K::Lp && self.cur().k != K::Scope {
                        if name == b"PHP_EOL" { return self.platform_eol(t.pos); }
                        if let Some(value) = integer_constant(name) {
                            return self.constant(Value::Int(value));
                        }
                    }
                }
                return Err(err(t.pos, "expected supported expression"));
            },
            K::Function=>return self.anonymous_function(d+1,t.pos,false),
            K::Fn=>return self.arrow_function(d+1,t.pos,false),
            K::Static if self.linking && self.cur().k==K::Scope && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Class)=>{
                self.take();self.take();
                let dst=self.slot()?;
                self.emit_at(I::CalledClass{dst},t.pos,0)?;
                return Ok(dst)
            },
            K::Static if self.linking && self.in_method && self.eat(K::Scope)=>return self.static_call(b"static",d+1,t.pos),
            K::Static=>{
                // At global scope a static Closure has no `$this` binding,
                // the same explicit restriction already enforced on ordinary
                // Closures by this compiler. Static class scopes remain closed.
                let kind=self.take();
                match kind.k {
                    K::Function=>return self.anonymous_function(d+1,t.pos,true),
                    K::Fn=>return self.arrow_function(d+1,t.pos,true),
                    _=>return Err(err(t.pos,"static expression not supported")),
                }
            },
            K::Match=>return self.match_expression(d+1,t.pos),
            K::Isset=>return self.isset_expression(d+1),
            K::Empty=>{self.expect(K::Lp)?;let start=self.code.len();let mut chain=Chain::default();let src=self.expr_pending(0,d+1,&mut chain)?;self.expect(K::Rp)?;self.quietify(start,src,&chain,QuietMode::Empty);self.finish_nullsafe(src,&mut chain)?;let dst=self.slot()?;self.emit(I::Presence{dst,src,empty:true})?;return Ok(dst);},
            K::New=>return self.new_object(d),
            K::Throw => {
                // Throw binds below assignment and word logic. Its operand
                // runs first and this instruction has no normal successor.
                let src = self.expr(0, d + 1)?;
                self.emit(I::Throw { src })?;
                return self.slot();
            },
            K::Print => {
                // Assignment binds above print. The word operators and/xor/or bind below it.
                let src = self.expr(prec::ASSIGN, d + 1)?;
                self.emit(I::Emit { src })?;
                return self.constant(Value::Int(1));
            },
            K::Ls | K::Array => {
                let end = if t.k == K::Array {
                    self.expect(K::Lp)?;
                    K::Rp
                } else {
                    K::Rs
                };
                let dst = self.slot()?;
                self.emit(I::ArrayNew { dst })?;
                if !self.eat(end) {
                    loop {
                        if self.eat(K::Ellipsis) {
                            let site=self.cur().pos;
                            if matches!(self.cur().k,K::Num(raw) if raw.iter().all(u8::is_ascii_digit) && raw.len()<19)
                                && self.ts.get(self.at+1).is_some_and(|t|t.k==end||t.k==K::Comma) {
                                return Err(self.declaration_error(site,false,&[b"Only arrays and Traversables can be unpacked, int given"]));
                            }
                            let input=self.expr(0,d+1)?;
                            self.spread=true; self.collect_array(dst,input,link::Collect::ArrayUnpack,site)?;
                            if self.eat(end){break}
                            self.expect(K::Comma)?;
                            if self.eat(end){break}
                            continue
                        }
                        let first = self.expr(0, d + 1)?;
                        let (key, src) = if self.eat(K::Arrow) {
                            (Some(first), self.expr(0, d + 1)?)
                        } else {
                            (None, first)
                        };
                        self.emit(I::ArraySet { array: dst, key, src })?;
                        if self.eat(end) { break; }
                        self.expect(K::Comma)?;
                        if self.eat(end) { break; }
                    }
                }
                return Ok(dst);
            },
            K::Count=>{self.expect(K::Lp)?;let array=self.expr(0,d+1)?;self.expect(K::Rp)?;let dst=self.slot()?;self.emit(I::ArrayCount{dst,array})?;return Ok(dst);},

            K::Num(n)=>self.number(n,false,t.pos)?,
            K::Sub|K::Add|K::BitNot=>{
                // Retain the established literal lowering, including signed zero.
                if t.k!=K::BitNot {
                    if let K::Num(raw)=self.cur().k {
                        if !self.ts.get(self.at+1).is_some_and(|n|matches!(n.k,K::Ls|K::Member|K::NullsafeMember|K::Pow)) {
                            let n=self.take();return self.constant(self.number(raw,t.k==K::Sub,n.pos)?);
                        }
                    }
                }
                let op=match t.k {K::Sub=>UnaryOp::Minus,K::Add=>UnaryOp::Plus,_=>UnaryOp::BitNot};
                let src=self.expr(70,d+1)?;let dst=self.slot()?;
                self.emit(I::Unary{dst,op,src})?;return Ok(dst);
            },
            K::True=>Value::Bool(true),K::False=>Value::Bool(false),K::Null=>Value::Null,
            K::Interpolated(raw, origin, kind) => return self.interpolated_string(raw, origin, kind),
            K::Str(raw,double)=>Value::Bytes(string_literal::decode(raw,double,self.limits.string_bytes,t.pos)?), _=>return Err(err(t.pos,"expected supported expression")),
        }; self.constant(v)
    }
    pub(super) fn interpolated_string(&mut self, raw: &'a [u8], origin: usize, kind: LiteralKind) -> Result<usize, CompileError> {
        let mut cursor = 0;
        let mut parts = Vec::new();
        while cursor < raw.len() {
            let offset = origin + cursor;
            let (literal, interpolation) = string_literal::next_fragment(raw, &mut cursor, origin)?;
            crate::memory::reserve(&mut parts, usize::from(!literal.is_empty()) + usize::from(interpolation.is_some()), execution::MAX_INTERPOLATION_PARTS)
                .map_err(|_| err(offset, "interpolation part limit"))?;
            if !literal.is_empty() {
                let value = string_literal::decode(literal, kind, self.limits.string_bytes, offset)?;
                parts.push(self.constant(Value::Bytes(value))?);
            }
            if let Some(interpolation) = interpolation {
                let array = self.variable(interpolation.name)?;
                let array=self.handler_read(array,offset)?;
                let part = if let string_literal::Access::Property(property) = interpolation.access {
                    let name = ByteString::from_bytes(property, self.limits.string_bytes)
                        .map_err(|_| err(offset, "property name capacity"))?;
                    let dst = self.slot()?;
                    self.emit(I::PropertyGet { dst, object: array, name })?;
                    dst
                } else if let string_literal::Access::Offset(raw_key) = interpolation.access {
                    let value = match crate::ArrayKey::bytes(raw_key).as_int() {
                        Some(index) => Value::Int(index),
                        None => Value::Bytes(ByteString::from_bytes(raw_key, self.limits.string_bytes)
                            .map_err(|_| err(offset, "interpolation key capacity"))?),
                    };
                    let key = self.constant(value)?;
                    let dst = self.slot()?;
                    self.emit(I::ArrayGet { dst, array, key })?;
                    dst
                } else {
                    array
                };
                let part=if self.handlers.is_some()&&!self.in_method{
                    self.diagnostic_event(execution::DiagnosticEvent::Interpolation,part,None,offset)?
                }else{part};
                parts.push(part);
            }
        }
        let dst = self.slot()?;
        self.emit(I::Interpolate { dst, parts })?;
        Ok(dst)
    }
    // Compile a lazy, ordered dispatch. The subject expression is emitted
    // once. A simple variable remains a live register, as in Zend's match.
    pub(super) fn match_expression(&mut self,d:usize,site:usize)->Result<usize,CompileError>{
        self.depth(d)?;self.expect(K::Lp)?;
        let subject=self.expr(0,d+1)?;self.expect(K::Rp)?;self.expect(K::Lb)?;
        let dst=self.slot()?;
        let mut exits=Vec::new();let mut fallback=None;
        while !self.eat(K::Rb){
            if self.eat(K::Default){
                if fallback.is_some(){return Err(self.error("duplicate match default"));}
                self.eat(K::Comma);
                self.expect(K::Arrow)?;
                // Default is considered only after all ordinary conditions.
                let skip=self.emit(I::Jump{target:0})?;
                fallback=Some(self.code.len());
                let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;
                let exit=self.emit(I::Jump{target:0})?;
                crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("match exit capacity"))?;exits.push(exit);
                self.patch(skip)?;
            }else{
                let mut hits=Vec::new();
                loop{
                    let right=self.expr(0,d+1)?;let test=self.slot()?;
                    self.emit(I::Binary{dst:test,op:Op::StrictEq,left:subject,right})?;
                    let miss=self.emit(I::JumpIfFalse{src:test,target:0})?;
                    let hit=self.emit(I::Jump{target:0})?;
                    crate::memory::reserve(&mut hits,1,self.limits.instructions).map_err(|_|self.error("match arm capacity"))?;hits.push(hit);
                    self.patch(miss)?;
                    if !self.eat(K::Comma)||self.cur().k==K::Arrow{break;}
                }
                self.expect(K::Arrow)?;
                let skip=self.emit(I::Jump{target:0})?;
                for hit in hits{self.patch(hit)?;}
                let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;
                let exit=self.emit(I::Jump{target:0})?;
                crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("match exit capacity"))?;exits.push(exit);
                self.patch(skip)?;
            }
            if self.eat(K::Rb){break;}
            self.expect(K::Comma)?;
        }
        if let Some(target)=fallback{self.emit(I::Jump{target})?;}
        else{self.emit_at(I::MatchFailure { subject }, site, 0)?;}
        for exit in exits{self.patch(exit)?;}
        Ok(dst)
    }
    pub(super) fn property_name(&mut self)->Result<ByteString,CompileError>{
        let t=self.take();let K::Name(n)=t.k else{return Err(err(t.pos,"expected static property name"));};
        ByteString::from_bytes(n,self.limits.string_bytes).map_err(|_|err(t.pos,"property name capacity"))
    }
    // Only rewrite the producer chain of the final value. Index expressions
    // and other computations retain their ordinary (non-quiet) semantics.
    pub(super) fn quietify(&mut self,start:usize,mut wanted:usize,chain:&Chain,mode:QuietMode){
        let terminal = wanted;
        let property_mode = |slot| match (mode,slot==terminal) {
            (QuietMode::Isset,true) => execution::QuietPropertyMode::Isset,
            (QuietMode::Empty,true) => execution::QuietPropertyMode::Empty,
            _ => execution::QuietPropertyMode::Value,
        };
        let quiet_variable_chain = mode != QuietMode::Coalesce
            && matches!(chain.last, AccessKind::Property | AccessKind::Dimension);
        let mut guards = chain.guards.iter().rev().peekable();
        for (pc,i) in self.code[start..].iter_mut().enumerate().rev(){
            let pc = start + pc;
            if guards.peek().is_some_and(|guard|guard.pc == pc) {
                let Some(guard)=guards.next() else { continue; };
                // A quiet fetch follows the read path, not argument expressions.
                // A nullsafe method guard on a direct CV can also participate
                // when the call feeds coalesce or a terminal quiet property.
                if let I::NullsafeCheck{dst,src}=i {
                    if *src==wanted || (guard.named_receiver && quiet_variable_chain)
                        || (guard.method && guard.named_receiver && guard.result==wanted
                            && (mode!=QuietMode::Empty || wanted!=terminal)) {
                        *i=I::Presence{dst:*dst,src:*src,empty:false};
                    }
                }
                continue;
            }
            let next=match i {
                I::DiagnosticPrepare{base,event,..} if *base==wanted && matches!(event,execution::DiagnosticEvent::Read)=>{
                    *event=execution::DiagnosticEvent::Quiet;
                    None
                }
                I::ElementPathGet{dst,array,parent,key,..} if *dst==wanted=>Some((I::ElementPathGet{dst:*dst,array:*array,parent:*parent,key:*key,quiet:true},*array)),
                I::ArrayGet{dst,array,key} if *dst==wanted=>Some((I::QuietArrayGet{dst:*dst,array:*array,key:*key},*array)),
                I::PropertyGet{dst,object,name} if *dst==wanted=>Some((I::QuietPropertyGet{dst:*dst,object:*object,name:name.share(),mode:property_mode(*dst)},*object)),
                I::ComputedRead{dst,object,key,..} if *dst==wanted&&self.php_diagnostics=>Some((I::ComputedRead{dst:*dst,object:*object,key:*key,quiet:Some(property_mode(*dst))},*object)),
                _=>None,
            };
            if let Some((instruction,base))=next{*i=instruction;wanted=base;}
        }
    }
    pub(super) fn isset_expression(&mut self,d:usize)->Result<usize,CompileError>{
        self.depth(d)?;self.expect(K::Lp)?;let dst=self.slot()?;let mut exits=Vec::new();
        loop {
            let start=self.code.len();
            let mut chain=Chain::default();
            let (src,last)=self.isset_operand(d+1,&mut chain)?;
            if last==AccessKind::Method{return Err(self.error("isset requires a variable or property"));}
            self.quietify(start,src,&chain,QuietMode::Isset);
            self.finish_nullsafe(src,&mut chain)?;
            self.emit(I::Presence{dst,src,empty:false})?;
            if !self.eat(K::Comma){break;}
            let exit=self.emit(I::JumpIfFalse{src:dst,target:0})?;
            crate::memory::reserve(&mut exits,1,self.limits.instructions).map_err(|_|self.error("isset capacity"))?;exits.push(exit);
        }
        self.expect(K::Rp)?;for exit in exits{self.patch(exit)?;}Ok(dst)
    }
    pub(super) fn isset_operand(&mut self,d:usize,chain:&mut Chain)->Result<(usize,AccessKind),CompileError>{
        self.depth(d)?;
        let (root,inner)=if self.eat(K::Lp){
            let inner=self.isset_operand(d+1,chain)?;
            self.expect(K::Rp)?;
            inner
        }else{(self.named_slot()?,AccessKind::Base)};
        let (value,last)=self.postfix_access(root,d,chain,true)?;
        Ok((value,if last==AccessKind::Base{inner}else{last}))
    }
    pub(super) fn instance_type(&mut self) -> Result<execution::InstanceType, CompileError> {
        use execution::InstanceType;
        self.eat(K::NamespaceSeparator);
        let token = self.take();
        let K::Name(name) = token.k else {
            return Err(err(token.pos, "instanceof requires a literal class name"));
        };
        if name.eq_ignore_ascii_case(b"self") || name.eq_ignore_ascii_case(b"parent")
            || self.cur().k == K::NamespaceSeparator
        {
            return Err(err(token.pos, "instanceof scope or namespace unsupported"));
        }
        if name.eq_ignore_ascii_case(b"stdClass") { return Ok(InstanceType::StdClass); }
        if self.linking && [b"Generator".as_slice(),b"Iterator",b"Traversable"].iter().any(|s|name.eq_ignore_ascii_case(s))
            && !self.class_plans.iter().any(|c|c.name.eq_ignore_ascii_case(name)){return Ok(InstanceType::Generator)}
        let builtin = execution::CatchTypes::for_class(name);
        if builtin != execution::CatchTypes::default() {
            return Ok(InstanceType::Throwable(builtin));
        }
        Ok(self.class_plans.iter().position(|plan| plan.name.eq_ignore_ascii_case(name))
            .map_or(InstanceType::Absent, InstanceType::User))
    }

    pub(super) fn expr(&mut self,min:u8,d:usize)->Result<usize,CompileError>{
        let mut chain=Chain::default();
        let value=self.expr_pending(min,d,&mut chain)?;
        self.finish_nullsafe(value,&mut chain)?;
        Ok(value)
    }
    // A transparent parenthesized postfix expression shares its pending null
    // exits. Every value-consuming expression closes its own chain first.
    pub(super) fn expr_pending(&mut self,min:u8,d:usize,chain:&mut Chain)->Result<usize,CompileError>{
        self.depth(d)?;
        let start=self.code.len();
        // PHP admits assignment as a prefix operand even inside a tighter
        // infix RHS (e.g. $a + $b = 3). Its own RHS stops at word logic.
        let assignment=matches!(self.cur().k,K::Var(_)) && self.assignment_ahead(self.at+1);
        let pattern=self.destructure_ahead()?;
        let mut left=if let Some(end)=pattern {
            self.destructure_assignment(end,d+1)?
        } else if assignment {
            let root=self.named_slot()?;self.assignment_expression(root,d+1)?
        } else if self.eat(K::Lp) {
            let value=self.expr_pending(0,d+1,chain)?;
            self.expect(K::Rp)?;
            value
        } else {self.prefix(d)?};
        if !assignment && pattern.is_none() {
            (left,_)=self.postfix_access(left,d+1,chain,false)?;
        }
        let mut last_nonassoc=0;
        loop {
            let k=self.cur().k;
            if k == K::InstanceOf {
                let power = prec::INSTANCE_OF;
                if power < min { break; }
                if last_nonassoc == power { return Err(self.error("chained instanceof requires parentheses")); }
                self.finish_nullsafe(left,chain)?;
                self.take();
                let dst = self.slot()?;
                if matches!(self.cur().k,K::Var(_)) {
                    let rhs=self.named_slot()?;
                    self.emit(I::Relation{dst,src:left,rhs,strict:false,allow_string:false,dynamic:true})?;
                }else{
                    let target = self.instance_type()?;
                    self.emit(I::InstanceOf { dst, src: left, target })?;
                }
                left = dst;
                last_nonassoc = power;
                continue;
            }
            // PHP 8 full ternary is non-associative; explicit parentheses may nest it.
            // Short ternary also uses the original value, not its truth conversion.
            if k==K::Coalesce {
                let p=prec::COALESCE;if p<min{break;}
                self.take();self.quietify(start,left,chain,QuietMode::Coalesce);self.finish_nullsafe(left,chain)?;let dst=self.slot()?;let test=self.slot()?;
                self.emit(I::Presence{dst:test,src:left,empty:false})?;
                let fallback=self.emit(I::JumpIfFalse{src:test,target:0})?;
                self.emit(I::Copy{dst,src:left})?;let end=self.emit(I::Jump{target:0})?;self.patch(fallback)?;
                let right=self.expr(p,d+1)?;self.emit(I::Copy{dst,src:right})?;self.patch(end)?;
                left=dst;last_nonassoc=0;continue;
            }
            if k==K::Question {
                let p=prec::TERNARY;if p<min {break;}
                let short=self.ts.get(self.at+1).is_some_and(|t|t.k==K::Colon);
                if last_nonassoc==p || (last_nonassoc==prec::SHORT_TERNARY && !short) {return Err(self.error("chained ternary requires parentheses"));}
                self.finish_nullsafe(left,chain)?;
                self.take();let dst=self.slot()?;
                let no=self.emit(I::JumpIfFalse{src:left,target:0})?;
                let yes=if self.cur().k==K::Colon {left}else{self.expr(0,d+1)?};
                self.expect(K::Colon)?;
                self.emit(I::Copy{dst,src:yes})?;
                let end=self.emit(I::Jump{target:0})?;self.patch(no)?;
                let other=self.expr(p+1,d+1)?;
                self.emit(I::Copy{dst,src:other})?;self.patch(end)?;
                left=dst;last_nonassoc=if short {prec::SHORT_TERNARY}else{p};continue;
            }
            // Logical operators compile to branches, never eager evaluation.
            if k==K::WordXor {
                let p=prec::WORD_XOR;if p<min{break;}
                self.finish_nullsafe(left,chain)?;
                self.take();let right=self.expr(p+1,d+1)?;
                // Unlike &&/||, xor evaluates both operands. A live variable
                // is read after RHS side effects, just like other binary ops.
                let a=self.slot()?;let b=self.slot()?;let dst=self.slot()?;
                self.emit(I::Truth{dst:a,src:left,negate:false})?;
                self.emit(I::Truth{dst:b,src:right,negate:false})?;
                self.emit(I::Binary{dst,op:Op::StrictNe,left:a,right:b})?;
                left=dst;last_nonassoc=0;continue;
            }
            if matches!(k,K::And|K::Or|K::WordAnd|K::WordOr) {
                let p=prec::logical(k); if p<min {break;}
                self.finish_nullsafe(left,chain)?;
                self.take(); let dst=self.slot()?;
                self.emit(I::Truth{dst,src:left,negate:false})?;
                let branch=self.emit(I::JumpIfFalse{src:dst,target:0})?;
                let skip=if matches!(k,K::Or|K::WordOr) {let j=self.emit(I::Jump{target:0})?;self.patch(branch)?;Some(j)}else{None};
                let right=self.expr(p+1,d+1)?;
                self.emit(I::Truth{dst,src:right,negate:false})?;
                self.patch(skip.unwrap_or(branch))?;
                left=dst; last_nonassoc=0; continue;
            }
            let Some((op,p))=prec::binary(k) else{break;};
            if p<min {break;}
            if matches!(p,prec::EQUALITY|prec::RELATIONAL) && last_nonassoc==p {return Err(self.error("chained comparison unsupported"));}
            last_nonassoc=if matches!(p,prec::EQUALITY|prec::RELATIONAL) {p}else{0};
            self.finish_nullsafe(left,chain)?;
            self.take();let right=self.expr(if k==K::Pow {p}else{p+1},d+1)?;let dst=self.slot()?;
            self.emit(I::Binary{dst,op,left,right})?;left=dst;
        } Ok(left)
    }
}
