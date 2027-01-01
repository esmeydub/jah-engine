use super::*;

impl<'a> Parser<'a> {
    pub(super) fn for_effects(&mut self,d:usize)->Result<(),CompileError>{
        loop {
            let next = self.ts.get(self.at + 1).map(|token| token.k);
            let ends_here = self.ts.get(self.at + 2)
                .is_some_and(|token| matches!(token.k, K::Comma | K::Semi | K::Rp));
            if self.word_logic_ahead() {
                self.discard_expression(d + 1)?;
            } else {
                match (self.cur().k, next) {
                    (K::Inc | K::Dec, Some(K::Var(_))) if ends_here => {
                        let op = self.take().k;
                        let dst = self.named_slot()?;
                        self.increment(dst, op)?;
                    }
                    (K::Var(_), Some(K::Inc | K::Dec)) if ends_here => {
                        let dst = self.named_slot()?;
                        self.simple_assignment(dst, d + 1, false)?;
                    }
                    (K::Var(_), Some(K::Assign | K::Update(_) | K::CoalesceAssign)) => {
                        let dst = self.named_slot()?;
                        self.simple_assignment(dst, d + 1, false)?;
                    }
                    _ => self.discard_expression(d + 1)?,
                }
            }
            if !self.eat(K::Comma){break;}
        } Ok(())
    }
    pub(super) fn if_chain(&mut self,d:usize,allow_alternative:bool)->Result<(),CompileError>{
        self.depth(d)?;
        let src=self.condition(d)?;let j=self.emit(I::JumpIfFalse{src,target:0})?;
        if self.eat(K::Colon) {
            if !allow_alternative { return Err(self.error("mixed if syntax")); }
            return self.alternative_if(d,j);
        }
        self.control_body(d+1)?;
        if self.eat(K::ElseIf){
            let end=self.emit(I::Jump{target:0})?;self.patch(j)?;self.if_chain(d+1,false)?;self.patch(end)?;
        }else if self.eat(K::Else){
            let end=self.emit(I::Jump{target:0})?;self.patch(j)?;
            if self.eat(K::If){self.if_chain(d+1,true)?;}else{self.control_body(d+1)?;}
            self.patch(end)?;
        }else{self.patch(j)?;}
        Ok(())
    }
    // Detect low-precedence word logic at statement level without executing
    // tokens. Parenthesized/index/array/match expressions have their own Pratt
    // call and do not force materialization of a discarded assignment result.
    pub(super) fn word_logic_ahead(&self)->bool {
        if !self.has_word_logic{return false;}
        let mut depth=0usize;
        for t in &self.ts[self.at..] {
            match t.k {
                K::Lp|K::Ls|K::Lb=>depth+=1,
                K::Rp|K::Rs|K::Rb=>{if depth==0{return false;}depth-=1;},
                K::Semi|K::Comma if depth==0=>return false,
                K::WordAnd|K::WordOr|K::WordXor if depth==0=>return true,
                K::Eof=>return false,_=>{},
            }
        }
        false
    }
    pub(super) fn discard_expression(&mut self,d:usize)->Result<(),CompileError>{
        let first_pc = self.code.len();
        let first_slot = self.slots;
        let src = self.expr(0, d)?;
        self.discard_result(src, first_pc, first_slot)
    }
    pub(super) fn discard_result(&mut self, src: usize, first_pc: usize, first_slot: usize) -> Result<(), CompileError> {
        if !self.vars.iter().any(|(_, slot)| *slot == src) {
            let omit = if self.code.len() > first_pc && src >= first_slot {
                match self.code.last() {
                    Some(I::Const { dst, .. }) if *dst == src => 2,
                    Some(I::StringLength { dst, .. } | I::ArrayCount { dst, .. }
                        | I::Truth { dst, .. } | I::Presence { dst, .. }) if *dst == src => 1,
                    _ => 0,
                }
            } else { 0 };
            self.emit(I::Clear { slot: src })?;
            if omit != 0 {
                // Keep the compiler charge. A discarded scalar temporary
                // owns no payload, and loading a discarded constant is pure.
                let len = self.code.len() - omit;
                self.code.truncate(len);
                self.sites.truncate(self.sites.partition_point(|site| site.pc < len));
            }
        }
        Ok(())
    }
    pub(super) fn switch_statement(&mut self,d:usize)->Result<(),CompileError>{
        self.depth(d)?;
        let subject=self.condition(d+1)?;
        let alternative=self.eat(K::Colon);
        let close=if alternative {K::EndSwitch} else {self.expect(K::Lb)?;K::Rb};
        // PHP permits one semicolon immediately after the switch opener,
        // including the implicit semicolon of a closing PHP tag.
        self.eat(K::Semi);
        // A CV stays live across case expressions; computed subjects are
        // evaluated once. Only a temporary may be cleared at switch exit.
        let temp=if self.vars.iter().any(|(_,slot)|*slot==subject){None}else{Some(subject)};
        self.begin_loop(0,None)?;
        let ctx=self.loops.last_mut().ok_or_else(||err(0,"switch context"))?;
        ctx.is_switch=true;ctx.switch_temp=temp;
        let mut pending=self.emit(I::Jump{target:0})?;
        let mut default=None;let mut seen=false;
        while !self.eat(close){
            let fall=if seen{Some(self.emit(I::Jump{target:0})?)}else{None};
            self.patch(pending)?;
            let t=self.take();
            match t.k {
                K::Case=>{
                    let right=self.expr(0,d+1)?;self.switch_label_separator()?;
                    let test=self.slot()?;self.emit(I::Binary{dst:test,op:Op::LooseEq,left:subject,right})?;
                    if !self.vars.iter().any(|(_,slot)|*slot==right){self.emit(I::Clear{slot:right})?;}
                    pending=self.emit(I::JumpIfFalse{src:test,target:0})?;
                },
                K::Default=>{
                    if default.is_some(){return Err(err(t.pos,"duplicate switch default"));}
                    self.switch_label_separator()?;pending=self.emit(I::Jump{target:0})?;
                    default=Some(self.code.len());
                },
                _=>return Err(err(t.pos,"expected switch case or default")),
            }
            if let Some(j)=fall{self.patch(j)?;}
            seen=true;
            while !matches!(self.cur().k,K::Case|K::Default) && self.cur().k!=close{
                if self.cur().k==K::Eof{return Err(self.error("unterminated switch"));}
                self.statement(d+1)?;
            }
        }
        if alternative {self.expect(K::Semi)?;}
        // Fallthrough from the last body must not re-enter the default.
        let end=self.emit(I::Jump{target:0})?;
        self.patch(pending)?;
        if let Some(target)=default{self.emit(I::Jump{target})?;}
        self.patch(end)?;self.end_loop()?;
        if let Some(slot)=temp{self.emit(I::Clear{slot})?;}
        Ok(())
    }
    pub(super) fn statement(&mut self,d:usize)->Result<(),CompileError>{
        let t=self.cur();
        self.statement_inner(d)?;
        if self.destructors && !self.method_body && !self.in_method &&
            matches!(t.k,K::Var(_)|K::New|K::Unset|K::Name(_)|K::Static|K::Lp|K::List|K::Ls){
            self.drain(false,t.pos)?;
        }
        Ok(())
    }
    pub(super) fn statement_inner(&mut self,d:usize)->Result<(),CompileError>{
        self.depth(d)?;
        if let K::AliasConflict(name,interface,previous)=self.cur().k{
            let pos=self.take().pos;
            self.expect(K::Semi)?;
            let name=ByteString::from_bytes(name,self.limits.string_bytes).map_err(|_|err(pos,"alias length"))?;
            return self.emit_at(I::AliasConflict{name,interface,line:self.line(previous)},pos,0).map(|_|());
        }
        if self.linking && matches!(self.cur().k,K::Name(n) if n.eq_ignore_ascii_case(b"exit")||n.eq_ignore_ascii_case(b"die"))
            && self.ts.get(self.at+1).is_some_and(|t|t.k==K::Semi){
            self.take();self.take();let src=self.constant(Value::Int(0))?;
            self.emit(I::Terminate{src})?;return Ok(())
        }
        if self.linking && self.cur().k==K::Lb {return self.block(d+1)}
        if self.linking && self.static_statement(d)? {return Ok(())}
        if self.linking && self.global_statement()? {return Ok(())}
        if self.linking && self.branch()? {return Ok(())}
        let first = self.cur().k;
        let next = self.ts.get(self.at + 1).map(|token| token.k);
        let ends_after_next = self.ts.get(self.at + 2).is_some_and(|token| token.k == K::Semi);
        let expression = match first {
            K::Static if self.linking && self.in_method && next==Some(K::Scope)=>true,
            K::Var(_) => {
                let direct = self.assignment_ahead(self.at + 1)
                    || matches!(next, Some(K::Inc | K::Dec)) && ends_after_next;
                !direct || self.word_logic_ahead()
            },
            K::Inc | K::Dec => {
                let direct = matches!(next, Some(K::Var(_))) && ends_after_next;
                !direct || self.word_logic_ahead()
            },
            K::Name(_) | K::NameLiteral(_) | K::ConstantName(_, _) | K::Match
                | K::Array | K::List | K::Print | K::Throw | K::New | K::Ls | K::Lp | K::Num(_) | K::Str(_, _) | K::Interpolated(_, _, _)
                | K::True | K::False | K::Null | K::Not | K::Silence | K::Isset | K::Empty | K::Count
                | K::Cast(_) | K::BoolCast | K::Add | K::Sub | K::BitNot => true,
            _ => false,
        };
        if expression {
            self.discard_expression(d + 1)?;
            return self.expect(K::Semi);
        }
        let t=self.take();
        match t.k {
            K::Var(n)=>{
                let dst=self.variable(n)?;
                if self.eat(K::Ls){
                    let (parents,key)=self.write_path(d)?;
                    if let K::Update(op)=self.cur().k{
                        self.take();return self.compound_path_assignment(dst,None,parents,key,op,d);
                    }
                    let end=if self.eat(K::CoalesceAssign){
                        if key.is_none(){return Err(self.error("coalesce append unsupported"));}
                        Some(self.coalesce_guard(dst,None,&parents,key)?)
                    }else{self.expect(K::Assign)?;None};
                    if end.is_none() && self.eat(K::Amp){
                        let key=key.ok_or_else(||self.error("reference append unsupported"))?;
                        let from_table=self.php_diagnostics && matches!(self.cur().k,K::Var(_)) &&
                            self.ts.get(self.at+1).is_some_and(|t|t.k==K::Ls);
                        let src=if from_table {
                            let tmp=self.slot()?;
                            self.reference_source(tmp,d+1)?;
                            tmp
                        }else{self.named_slot()?};
                        self.expect(K::Semi)?;
                        match parents.as_slice(){
                            []=>{self.emit(I::ElementBind{array:dst,key,src})?;},
                            [parent]=>{self.emit(I::ElementPathBind{array:dst,parent:*parent,key,src})?;},
                            _=>return Err(self.error("nested reference destination depth unsupported")),
                        }
                        if from_table{self.emit(I::Clear{slot:src})?;}
                        return Ok(());
                    }
                    let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(0,d)?;self.nested_rhs(&parents,start,first,first_names)?;self.expect(K::Semi)?;
                    if let (None,Some(key))=(end,key){
                        self.emit(I::DimensionAssign{root:dst,property:None,parents,key,src,result:None})?;
                    }else{self.assignment_store(dst,None,parents,key,true,src,t.pos)?;}
                    if let Some(end)=end{self.patch(end)?;}
                }else if self.eat(K::Member){
                    let name=self.property_name()?;
                    if self.eat(K::Ls){
                        let (parents,key)=self.write_path(d)?;
                        if let K::Update(op)=self.cur().k{
                            self.take();if key.is_none(){return Err(self.error("compound assignment append unsupported"));}
                            return self.compound_path_assignment(dst,Some(name),parents,key,op,d);
                        }
                        let end=if self.eat(K::CoalesceAssign){
                            if key.is_none(){return Err(self.error("coalesce append unsupported"));}
                            Some(self.coalesce_guard(dst,Some(&name),&parents,key)?)
                        }else{self.expect(K::Assign)?;None};
                        let src=self.expr(0,d)?;self.expect(K::Semi)?;
                        if let (None,Some(key))=(end,key){
                            self.emit(I::DimensionAssign{root:dst,property:Some(name),parents,key,src,result:None})?;
                        }else{self.assignment_store(dst,Some(name),parents,key,true,src,t.pos)?;}
                        if let Some(end)=end{self.patch(end)?;}
                    }else if let K::Update(op)=self.cur().k{
                        self.take();return self.compound_path_assignment(dst,Some(name),Vec::new(),None,op,d);
                    }else if self.eat(K::CoalesceAssign){
                        let end=self.coalesce_guard(dst,Some(&name),&[],None)?;
                        let src=self.expr(0,d)?;self.expect(K::Semi)?;
                        self.emit(I::PropertySet{object:dst,name,src})?;self.patch(end)?;
                    }else{
                    self.expect(K::Assign)?;
                    if self.eat(K::Amp){
                        let src=self.slot()?;self.reference_source(src,d+1)?;self.expect(K::Semi)?;
                        self.emit(I::PropertyBind{object:dst,name,src})?;self.emit(I::Clear{slot:src})?;
                    }else{let src=self.expr(0,d)?;self.expect(K::Semi)?;self.emit(I::PropertySet{object:dst,name,src})?;}
                    }
                }else{
                    self.simple_assignment(dst,d,true)?;self.expect(K::Semi)?;
                }
            },
            K::Inc|K::Dec=>{
                let dst=self.named_slot()?;
                self.expect(K::Semi)?;
                self.increment(dst,t.k)?;
            },
            K::InlineText(bytes) => {
                let value = ByteString::from_bytes(bytes, self.limits.string_bytes)
                    .map_err(|_| err(t.pos, "inline text allocation or string limit"))?;
                let src = self.constant(Value::Bytes(value))?;
                self.emit(I::Emit { src })?;
            },
            K::Echo=>{loop{let src=self.expr(0,d)?;self.emit(I::Emit{src})?;if !self.eat(K::Comma){break;}}self.expect(K::Semi)?;},
            K::Return => {
                let has_value = self.cur().k != K::Semi;
                let callable: &[u8] = if self.method_body { b"method" } else { b"function" };
                if let Some(contract) = &self.return_type {
                    if return_types::is_builtin(contract, Builtin::Never) {
                        return Err(self.declaration_error(t.pos, false, &[b"A never-returning ", callable, b" must not return"]));
                    }
                    if !has_value && !return_types::is_builtin(contract, Builtin::Void) {
                        let hint = if return_types::accepts_null(contract) {
                            b" (did you mean \"return null;\" instead of \"return;\"?)".as_slice()
                        } else { b"" };
                        return Err(self.declaration_error(t.pos, false, &[b"A ", callable, b" with return type must return a value", hint]));
                    }
                }
                let before = self.code.len();
                let src = if has_value { Some(self.expr(0,d)?) } else { None };
                self.expect(K::Semi)?;
                if has_value && self.return_type.as_ref().is_some_and(|contract| return_types::is_builtin(contract, Builtin::Void)) {
                    let literal_null = matches!(&self.code[before..], [I::Const { value: Value::Null, .. }]);
                    let hint = if literal_null {
                        b" (did you mean \"return;\" instead of \"return null;\"?)".as_slice()
                    } else { b"" };
                    return Err(self.declaration_error(t.pos, false, &[b"A void ", callable, b" must not return a value", hint]));
                }
                self.emit_return(src, t.pos)?;
            },
            K::While=>{let start=self.code.len();let src=self.condition(d)?;let j=self.emit(I::JumpIfFalse{src,target:0})?;self.begin_loop(start,None)?;self.loop_body(d+1,K::EndWhile)?;self.emit(I::Jump{target:start})?;self.patch(j)?;self.end_loop()?;},
            K::Do=>{
                // Jump over the continue trampoline on first entry. A continue
                // goes to the condition, never directly back into the body.
                let enter=self.emit(I::Jump{target:0})?;
                let trampoline=self.emit(I::Jump{target:0})?;
                self.patch(enter)?;let body=self.code.len();
                self.begin_loop(trampoline,None)?;self.control_body(d+1)?;
                self.expect(K::While)?;self.patch(trampoline)?;
                let src=self.condition(d)?;self.expect(K::Semi)?;
                let end=self.emit(I::JumpIfFalse{src,target:0})?;
                self.emit(I::Jump{target:body})?;self.patch(end)?;self.end_loop()?;
            },
            K::For=>{
                self.expect(K::Lp)?;
                if self.cur().k!=K::Semi {self.for_effects(d)?;}self.expect(K::Semi)?;
                let head=self.code.len();
                let cond=if self.cur().k==K::Semi {self.constant(Value::Bool(true))?}else{
                    loop {
                        let first_pc = self.code.len();
                        let first_slot = self.slots;
                        let src = self.expr(0, d + 1)?;
                        if !self.eat(K::Comma) { break src; }
                        self.discard_result(src, first_pc, first_slot)?;
                    }
                };
                self.expect(K::Semi)?;
                let end=self.emit(I::JumpIfFalse{src:cond,target:0})?;
                let body=self.emit(I::Jump{target:0})?;
                let update=self.code.len();
                if self.cur().k!=K::Rp {self.for_effects(d)?;}self.expect(K::Rp)?;
                self.emit(I::Jump{target:head})?;self.patch(body)?;
                self.begin_loop(update,None)?;self.loop_body(d+1,K::EndFor)?;self.emit(I::Jump{target:update})?;
                self.patch(end)?;self.end_loop()?;
            },
            K::Foreach=>{
                self.expect(K::Lp)?;
                let source_position = self.cur().pos;
                let literal_root=self.php_diagnostics && matches!(self.cur().k,K::Ls|K::Array);
                let named_root=matches!(self.cur().k,K::Var(_))&&self.ts.get(self.at+1).is_some_and(|t|t.k==K::As);
                let src=self.expr(0,d+1)?;self.expect(K::As)?;
                if self.foreach_destructure_ahead() {
                    return self.foreach_destructure(src, source_position, d);
                }
                let first_ref=self.eat(K::Amp);let first=self.named_slot()?;
                let (key,value,by_ref)=if self.eat(K::Arrow){
                    if first_ref{return Err(self.error("foreach key reference unsupported"));}
                    let by_ref=self.eat(K::Amp);(Some(first),self.named_slot()?,by_ref)
                }else{(None,first,first_ref)};
                self.expect(K::Rp)?;
                if by_ref{
                    let named_root=named_root || (literal_root && self.code.iter().any(|op|matches!(op,I::ArrayNew{dst} if *dst==src)));
                    if !named_root||src==value||key.is_some_and(|k|k==src||k==value){return Err(self.error("foreach reference requires distinct named root and destinations"));}
                    let cursor=self.slot()?;
                    self.emit(I::ForeachRefStart{array:src,cursor})?;
                    let head=self.code.len();let next=self.emit(I::ForeachRefNext{array:src,cursor,key,value,end:0})?;
                    // Only local exits and return are admitted by the region verifier.
                    // There is no iterator table owner to transfer or clear.
                    self.begin_loop(head,None)?;self.loop_body(d+1,K::EndForeach)?;
                    if self.php_diagnostics {
                        // Bind edits to this iterator, never to a by-value snapshot.
                        for op in &mut self.code[head+1..] {
                            let edit=match op {
                                I::ArraySet{array,key,src:v} if *array==src=>execution::LiveEdit::Set(*key,*v),
                                I::DimensionAssign{root,property:None,parents,key,src:v,result:None}
                                    if *root==src && parents.is_empty()=>execution::LiveEdit::Set(Some(*key),*v),
                                I::ArrayUnset{array,key} if *array==src=>execution::LiveEdit::Remove(*key),
                                I::Copy{dst,src:v} if *v==src && self.vars.iter().any(|(_,n)|n==dst)=>execution::LiveEdit::Snapshot(*dst),
                                _=>continue
                            };
                            *op=I::LiveEdit{array:src,cursor,edit};
                        }
                    }
                    self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;self.emit(I::ForeachRefEnd{cursor})?;
                }else if self.closed_foreach{
                    if !named_root||src==value||key.is_some_and(|k|k==src||k==value){return Err(self.error("closed foreach value requires distinct named root and destinations"));}
                    let snapshot=self.slot()?;let cursor=self.slot()?;
                    self.emit(I::ForeachValueStart{array:src,snapshot,cursor})?;
                    let head=self.code.len();let next=self.emit(I::ForeachValueNext{snapshot,cursor,key,value,end:0})?;
                    self.begin_loop(head,None)?;self.loop_body(d+1,K::EndForeach)?;self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;self.emit(I::ForeachValueEnd{snapshot,cursor})?;
                }else{
                    let snapshot=self.slot()?;self.emit_at(I::Copy{dst:snapshot,src}, source_position, 0)?;
                    let cursor=self.constant(Value::Int(0))?;
                    let head=self.code.len();let next=self.emit_at(I::ForeachNext{snapshot,cursor,key,value,end:0}, source_position, 0)?;
                    self.begin_loop(head,Some((snapshot,cursor)))?;self.loop_body(d+1,K::EndForeach)?;self.emit(I::Jump{target:head})?;
                    self.patch(next)?;self.end_loop()?;
                    self.emit(I::Clear{slot:snapshot})?;self.emit(I::Clear{slot:cursor})?;
                }
            },
            K::Unset=>{
                let site = t.pos;
                self.expect(K::Lp)?;
                loop {
                    let root_position = self.cur().pos;
                    let array=self.named_slot()?;
                    if self.immutable_this(array) && !matches!(self.cur().k, K::Ls | K::Member) {
                        return Err(self.error("cannot unset this"));
                    }
                    if self.eat(K::Ls){
                        let keys=self.unset_keys(d)?;
                        self.emit_array_unset(array, keys, site, root_position)?;
                    }
                    else if self.eat(K::Member){
                        let name=self.property_name()?;
                        if self.eat(K::Ls){let keys=self.unset_keys(d)?;self.emit(I::PropertyArrayUnset{object:array,name,keys})?;}
                        else{self.emit(I::PropertyUnset{object:array,name})?;}
                    }
                    else {self.emit(I::Clear{slot:array})?;}
                    if !self.eat(K::Comma){break;}
                    if self.cur().k==K::Rp{break;}
                }
                self.expect(K::Rp)?;self.expect(K::Semi)?;
            },
            K::Break|K::Continue=>{
                if self.loops.is_empty(){return Err(err(t.pos,"loop control outside loop"));}
                let level=if self.cur().k==K::Semi {1}else{
                    let paren=self.eat(K::Lp);
                    let n=self.take();
                    let K::Num(raw)=n.k else{return Err(err(n.pos,"expected positive literal loop level"));};
                    if raw.first()==Some(&b'0') || !raw.iter().all(u8::is_ascii_digit){return Err(err(t.pos,"loop level must be positive decimal literal"));}
                    let n=std::str::from_utf8(raw).ok().and_then(|v|v.parse::<usize>().ok()).filter(|&v|v>0).ok_or_else(||err(t.pos,"invalid loop level"))?;
                    if paren{self.expect(K::Rp)?;}
                    n
                };
                self.expect(K::Semi)?;
                let index=self.loops.len().checked_sub(level).ok_or_else(||err(t.pos,"loop level exceeds nesting"))?;
                if t.k==K::Continue && self.loops[index].is_switch{return Err(err(t.pos,"continue targeting switch requires diagnostics"));}
                if self.loops[index].finally_depth != self.finally_depth {
                    return Err(err(t.pos, "jump out of a finally block is disallowed"));
                }
                let through_finally = self.loops[index].protected_depth != self.protected_depth;
                // Cleanup of bypassed iterations must wait for the actual
                // jump: a finally may replace it with a throw or return.
                let mut deferred = Vec::new();
                for inner in ((index+1)..self.loops.len()).rev() {
                    let (snapshot, cursor) = self.loops[inner].cleanup.map_or((None, None), |(s,c)| (Some(s), Some(c)));
                    for slot in [snapshot, cursor, self.loops[inner].switch_temp].into_iter().flatten() {
                        if through_finally {
                            crate::memory::reserve(&mut deferred, 1, self.limits.slots)
                                .map_err(|_| err(t.pos, "loop cleanup capacity"))?;
                            deferred.push(slot);
                        } else {
                            self.emit(I::Clear { slot })?;
                        }
                    }
                }
                let target = if t.k == K::Continue { self.loops[index].head } else { 0 };
                let jump = if through_finally {
                    deferred.sort_unstable();
                    I::Leave { target, cleanup: deferred }
                } else {
                    I::Jump { target }
                };
                let j = self.emit(jump)?;
                if t.k==K::Break {
                    let limit=self.limits.instructions;
                    let ctx=self.loops.get_mut(index).ok_or_else(||err(t.pos,"loop context"))?;
                    crate::memory::reserve(&mut ctx.breaks,1,limit).map_err(|_|err(t.pos,"break capacity"))?;ctx.breaks.push(j);
                }
            },
            K::Try => self.try_statement(d + 1)?,
            K::Switch=>{self.switch_statement(d+1)?;},
            K::If=>{self.if_chain(d,true)?;},
            K::Semi=>{},_=>return Err(err(t.pos,"unsupported statement")),
        } Ok(())
    }
}
