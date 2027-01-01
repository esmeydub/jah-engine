use super::*;

impl<'a> Parser<'a> {
    pub(super) fn reference_source(&mut self,dst:usize,d:usize)->Result<(),CompileError>{
        if !self.global_returns.is_empty() && self.returned_reference(dst,d)? {return Ok(())}
        let src=self.named_slot()?;
        if self.immutable_this(src) && !matches!(self.cur().k, K::Member | K::Ls) {
            if !self.php_diagnostics {
                return Err(self.error("cannot bind this as reference"));
            }
            // The alias gets a local cell containing the receiver. It cannot
            // replace the original $this slot.
            self.emit(I::Copy { dst, src })?;
            return Ok(());
        }
        if self.eat(K::Member){let name=self.property_name()?;self.emit(I::PropertyAlias{dst,object:src,name})?;}
        else if self.eat(K::Ls){
            self.depth(d)?;let (parents,key)=self.write_path_impl(d,true)?;
            let key=key.ok_or_else(||self.error("reference append unsupported"))?;
            match parents.as_slice(){
                []=>{self.emit(I::ElementAlias{dst,array:src,key})?;},
                [parent]=>{self.emit(I::ElementPathAlias{dst,array:src,parent:*parent,key})?;},
                _=>return Err(self.error("nested reference path depth unsupported")),
            }
        }
        else{self.emit(I::BindAlias{dst,src})?;}
        Ok(())
    }
    // The initial '[' was consumed by the caller. Intermediate append remains unsupported.
    // The two-dimensional read has no intermediate Value::Array owner.
    // Only side-effect-free atomic keys are accepted for this read lowering.
    pub(super) fn read_dimension(&mut self,root:usize,d:usize,quiet:bool)->Result<usize,CompileError>{
        let start=self.at;let first=self.expr(0,d)?;let f=self.key_form(start,self.at);self.expect(K::Rs)?;
        if self.nested_paths && self.eat(K::Ls){
            let start=self.at;let key=self.expr(0,d)?;let k=self.key_form(start,self.at);self.expect(K::Rs)?;
            if f>1||k>1||self.cur().k==K::Ls{return Err(self.error("nested read requires two atomic keys"));}
            let dst=self.slot()?;self.emit(I::ElementPathGet{dst,array:root,parent:first,key,quiet})?;Ok(dst)
        }else{
            let dst=self.slot()?;self.emit(if quiet{I::QuietArrayGet{dst,array:root,key:first}}else{I::ArrayGet{dst,array:root,key:first}})?;Ok(dst)
        }
    }
    // 0: literal, 1: live variable, 2: postfix snapshot, 3: other expression.
    pub(super) fn key_form(&self,start:usize,end:usize)->u8{
        let ts=&self.ts[start..end];
        match ts{
            [Token{k:K::Var(_),..}]=>1,
            [Token{k:K::Num(_)|K::Str(_,_)|K::True|K::False|K::Null,..}]=>0,
            [Token{k:K::Add|K::Sub,..},Token{k:K::Num(_),..}]=>0,
            [Token{k:K::Var(_),..},Token{k:K::Inc|K::Dec,..}]=>2,
            _=>3,
        }
    }
    pub(super) fn write_path(&mut self,d:usize)->Result<(Vec<usize>,Option<usize>),CompileError>{self.write_path_impl(d,false)}
    pub(super) fn write_path_impl(&mut self,d:usize,reference_source:bool)->Result<(Vec<usize>,Option<usize>),CompileError>{
        let mut form=0;
        let mut key=if self.eat(K::Rs){None}else{let start=self.at;let k=self.expr(0,d+1)?;form=self.key_form(start,self.at);self.expect(K::Rs)?;Some(k)};
        let first_form=form;
        let mut parents=Vec::new();
        while self.eat(K::Ls) {
            let k=key.ok_or_else(||self.error("intermediate append unsupported"))?;
            crate::memory::reserve(&mut parents,1,crate::array::MAX_ARRAY_DEPTH-1).map_err(|_|self.error("array path limit"))?;
            parents.push(k);
            key=if self.eat(K::Rs){form=0;None}else{let start=self.at;let k=self.expr(0,d+1)?;form=self.key_form(start,self.at);self.expect(K::Rs)?;Some(k)};
        }
        if self.nested_paths && !parents.is_empty(){
            let atomic=first_form<=1&&form<=1;
            // Postfix operands are snapshots. Do not combine a live variable
            // key with a mutating key (it may alias that same cell).
            let snapshots=reference_source&&first_form<=2&&form<=2&&first_form!=1&&form!=1;
            if parents.len()!=1||!(atomic||snapshots){return Err(self.error("nested path requires bounded atomic keys"));}
        }
        Ok((parents,key))
    }
    pub(super) fn emit_array_unset(
        &mut self, array: usize, keys: Vec<usize>, site: usize, root_position: usize,
    ) -> Result<(), CompileError> {
        let instruction = if let [key] = keys.as_slice() {
            I::ArrayUnset { array, key: *key }
        } else {
            I::ArrayPathUnset { array, keys }
        };
        self.emit_at(instruction, site, 0)?;
        let globals_entry = self.source.get(root_position..)
            .and_then(|tail| tail.strip_prefix(b"$GLOBALS"))
            .is_some_and(|tail| !tail.first().is_some_and(|&byte| ident_more(byte) || byte >= 0x80));
        if globals_entry {
            let diagnostic = self.sites.last_mut().ok_or_else(|| err(site, "missing unset site"))?;
            diagnostic.quiet_undefined_receiver = true;
        }
        Ok(())
    }

    pub(super) fn unset_keys(&mut self,d:usize)->Result<Vec<usize>,CompileError>{
        let mut keys=Vec::new();let mut atomic=true;
        loop {
            let start=self.at;let k=self.expr(0,d+1)?;atomic &= self.key_form(start,self.at)<=1;self.expect(K::Rs)?;
            crate::memory::reserve(&mut keys,1,crate::array::MAX_ARRAY_DEPTH).map_err(|_|self.error("array path limit"))?;
            keys.push(k);
            if !self.eat(K::Ls){break;}
        }
        if self.nested_paths&&keys.len()>1&&(keys.len()!=2||!atomic){return Err(self.error("nested unset requires atomic keys"));}
        Ok(keys)
    }
    pub(super) fn begin_loop(&mut self,head:usize,cleanup:Option<(usize,usize)>)->Result<(),CompileError>{
        crate::memory::reserve(&mut self.loops,1,DEPTH+1).map_err(|_|self.error("loop capacity"))?;
        self.loops.push(LoopContext{protected_depth:self.protected_depth,finally_depth:self.finally_depth,head,breaks:Vec::new(),cleanup,is_switch:false,switch_temp:None}); Ok(())
    }
    pub(super) fn end_loop(&mut self)->Result<(),CompileError>{
        let ctx=self.loops.pop().ok_or_else(||self.error("invalid loop context"))?;
        for j in ctx.breaks {self.patch(j)?;} Ok(())
    }
    // Shared update lowering. Discarded results need no temporary.
    pub(super) fn increment(&mut self,dst:usize,k:K<'a>)->Result<(),CompileError>{
        if self.immutable_this(dst) { return Err(self.error("cannot modify this")); }
        if self.handlers.is_some()&&!self.in_method {
            let site=self.ts[self.at.saturating_sub(1)].pos;
            let old=self.handler_read(dst,site)?;
            self.handler_update(dst,old,k,site)?;
            return Ok(())
        }
        let op=if k==K::Inc {Op::IncrementNumeric}else{Op::DecrementNumeric};
        let one=self.constant(Value::Int(1))?;
        self.emit(I::Binary{dst,op,left:dst,right:one})?;Ok(())
    }
    // Token-only lookahead: never emit or evaluate an index twice.
    // Only a variable or one static property may root a dimension path.
    pub(super) fn path_update_ahead(&self)->bool{
        let mut at=self.at;
        let mut path=false;
        if self.ts.get(at).is_some_and(|t|t.k==K::Member){
            at+=1;
            if !self.ts.get(at).is_some_and(|t|matches!(t.k,K::Name(_))){return false;}
            at+=1;path=true;
        }
        while self.ts.get(at).is_some_and(|t|t.k==K::Ls){
            path=true;at+=1;let mut depth=1usize;
            while depth!=0 {
                match self.ts.get(at).map(|t|t.k){
                    Some(K::Ls)=>depth+=1,Some(K::Rs)=>depth-=1,
                    Some(K::Eof)|None=>return false,_=>{},
                }
                at+=1;
            }
        }
        path && self.ts.get(at).is_some_and(|t|matches!(t.k,K::Inc|K::Dec))
    }
    // Recognize a supported lvalue without executing its keys during lookahead.
    pub(super) fn assignment_ahead(&self,mut at:usize)->bool {
        if self.ts.get(at).is_some_and(|t|t.k==K::Member) {
            at+=1;
            if !self.ts.get(at).is_some_and(|t|matches!(t.k,K::Name(_))) {return false;}
            at+=1;
        }
        while self.ts.get(at).is_some_and(|t|t.k==K::Ls) {
            at+=1;let mut depth=1usize;
            while depth!=0 {
                match self.ts.get(at).map(|t|t.k) {
                    Some(K::Ls)=>depth+=1,Some(K::Rs)=>depth-=1,
                    Some(K::Eof)|None=>return false,_=>{},
                }
                at+=1;
            }
        }
        self.ts.get(at).is_some_and(|t|matches!(t.k,K::Assign|K::Update(_)|K::CoalesceAssign))
    }
    pub(super) fn assignment_store(&mut self,root:usize,name:Option<ByteString>,parents:Vec<usize>,key:Option<usize>,dimension:bool,src:usize,site:usize)->Result<(),CompileError> {
        let instruction = if let Some(name) = name {
            if dimension { I::PropertyArraySet { object: root, name, parents, key, src } }
            else { I::PropertySet { object: root, name, src } }
        } else if dimension {
            if parents.is_empty() { I::ArraySet { array: root, key, src } }
            else { I::ArrayPathSet { array: root, parents, key, src } }
        } else { I::Copy { dst: root, src } };
        if dimension && key.is_none() {
            self.emit_at(instruction, site, 0)?;
        } else {
            self.emit(instruction)?;
        }
        Ok(())
    }
    // A result register is independent of the mutable destination. For simple
    // dimension assignment the VM chooses the result (byte vs assigned value).
    // Live key registers must not be changed during RHS evaluation. Restrict
    // nested writes to side-effect-free scalar expressions in fresh slots.
    pub(super) fn nested_rhs(&self,parents:&[usize],start:usize,first_slot:usize,first_names:usize)->Result<(),CompileError>{
        if !self.nested_paths||parents.is_empty(){return Ok(());}
        if self.vars.len()!=first_names{return Err(self.error("nested RHS introduces a variable"));}
        for i in &self.code[start..]{
            let dst=match i{
                I::Const{dst,..}|I::Copy{dst,..}|I::ArrayGet{dst,..}|I::QuietArrayGet{dst,..}
                |I::ElementPathGet{dst,..}|I::Binary{dst,..}|I::Unary{dst,..}|I::Cast{dst,..}
                |I::Truth{dst,..}|I::Presence{dst,..}|I::ArrayCount{dst,..}|I::StringLength{dst,..}|I::StringRepeat{dst,..}|I::Bin2Hex{dst,..}|I::StringCompare{dst,..}|I::InstanceOf{dst,..}|I::GetClass{dst,..}|I::TypeInspect{dst,..}|I::Interpolate{dst,..}=>*dst,
                _=>return Err(self.error("nested write RHS requires pure scalar expression")),
            };
            if dst<first_slot{return Err(self.error("nested write RHS changes a variable"));}
        }
        Ok(())
    }
    pub(super) fn assignment_expression(&mut self,root:usize,d:usize)->Result<usize,CompileError> {
        self.depth(d)?;
        let site = self.ts[self.at - 1].pos;
        let name=if self.eat(K::Member){Some(self.property_name()?)}else{None};
        let dimension=self.eat(K::Ls);
        if name.is_none() && !dimension && self.immutable_this(root) {
            return Err(self.error("cannot modify this"));
        }
        let (parents,key)=if dimension {self.write_path(d)?}else{(Vec::new(),None)};
        let op=self.take().k;
        let result=self.slot()?;
        let readback=if self.typed_properties && !dimension {name.as_ref().map(ByteString::share)}else{None};
        match op {
            K::Assign=>{
                if self.eat(K::Amp) {
                    if !self.php_diagnostics || dimension {
                        return Err(self.error("reference assignment expression unsupported"));
                    }
                    // Pin the reference through finalization. A destructor may
                    // mutate its payload when we drop the old destination.
                    let src=self.slot()?;
                    self.reference_source(src,d+1)?;
                    if let Some(name)=name {
                        self.emit(I::PropertyBind{object:root,name,src})?;
                    } else {
                        self.emit(I::BindAlias{dst:root,src})?;
                    }
                    if self.destructors && !self.method_body && !self.in_method {
                        self.drain(false,site)?;
                    }
                    self.emit(I::Copy{dst:result,src})?;
                    self.emit(I::Clear{slot:src})?;
                    return Ok(result);
                }
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                if let Some(key)=key {
                    self.emit(I::DimensionAssign{root,property:name,parents,key,src,result:Some(result)})?;
                }else{
                    self.emit(I::Copy{dst:result,src})?;
                    self.assignment_store(root,name,parents,key,dimension,result,site)?;
                    if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                }
            },
            K::Update(op)=>{
                if dimension && key.is_none(){return Err(self.error("compound assignment append unsupported"));}
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let right=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                if !dimension && name.is_none(){
                    self.emit(I::Binary{dst:root,op,left:root,right})?;
                    self.emit(I::Copy{dst:result,src:root})?;
                }else{
                    let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
                    self.emit(I::Binary{dst:value,op,left:value,right})?;
                    self.assignment_store(root,name,parents,key,dimension,value,site)?;
                    if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                    else {self.emit(I::Copy{dst:result,src:value})?;}
                    self.emit(I::Clear{slot:value})?;
                }
            },
            K::CoalesceAssign=>{
                if dimension && key.is_none(){return Err(self.error("coalesce append unsupported"));}
                let value=self.assignment_read(root,name.as_ref(),&parents,key,true)?;
                let test=self.slot()?;
                self.emit(I::Presence{dst:test,src:value,empty:false})?;
                let missing=self.emit(I::JumpIfFalse{src:test,target:0})?;
                self.emit(I::Copy{dst:result,src:value})?;
                if value!=root{self.emit(I::Clear{slot:value})?;}
                let end=self.emit(I::Jump{target:0})?;self.patch(missing)?;
                if value!=root{self.emit(I::Clear{slot:value})?;}
                let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let src=self.expr(prec::ASSIGN,d+1)?;self.nested_rhs(&parents,start,first,first_names)?;
                self.emit(I::Copy{dst:result,src})?;
                self.assignment_store(root,name,parents,key,dimension,result,site)?;
                if let Some(name)=readback { self.emit(I::PropertyGet {dst:result,object:root,name})?; }
                self.patch(end)?;
            },
            _=>return Err(self.error("expected assignment operator")),
        }
        Ok(result)
    }
    pub(super) fn assignment_read(&mut self,root:usize,name:Option<&ByteString>,parents:&[usize],key:Option<usize>,quiet:bool)->Result<usize,CompileError>{
        if self.nested_paths&&name.is_none(){if let ([parent],Some(key))=(parents,key){
            let dst=self.slot()?;self.emit(I::ElementPathGet{dst,array:root,parent:*parent,key,quiet})?;return Ok(dst);
        }}
        let mut value=root;
        if let Some(n)=name{
            if !quiet && self.handlers.is_some() {
                return Err(self.error("property update with a diagnostic callback"));
            }
            value=self.slot()?;
            self.emit(if quiet {I::QuietPropertyGet{dst:value,object:root,name:n.share(),mode:execution::QuietPropertyMode::Value}}else{I::PropertyGet{dst:value,object:root,name:n.share()}})?;
        }
        for index in parents.iter().copied().chain(key){
            let next=self.slot()?;
            self.emit(if quiet{I::QuietArrayGet{dst:next,array:value,key:index}}else{I::ArrayGet{dst:next,array:value,key:index}})?;
            if value!=root{self.emit(I::Clear{slot:value})?;}
            value=next;
        }
        Ok(value)
    }
    // Existing lvalue path instructions perform the write-through (including
    // property aliases and COW). Key expressions execute once; simple variable
    // keys remain live, consistently with the existing write-path lowering.
    pub(super) fn compound_update(&mut self,root:usize,prefix:Option<K<'a>>,d:usize)->Result<usize,CompileError>{
        self.depth(d)?;
        let name=if self.eat(K::Member){Some(self.property_name()?)}else{None};
        let (parents,key)=if self.eat(K::Ls){
            let (parents,key)=self.write_path(d)?;
            if key.is_none(){return Err(self.error("update append unsupported"));}
            (parents,key)
        }else{(Vec::new(),None)};
        if name.is_none() && key.is_none(){return Err(self.error("expected compound update path"));}
        let k=if let Some(k)=prefix{k}else{let k=self.take().k;if !matches!(k,K::Inc|K::Dec){return Err(self.error("expected update operator"));}k};
        if matches!(self.cur().k,K::Ls|K::Member|K::NullsafeMember|K::Inc|K::Dec){return Err(self.error("chained update unsupported"));}
        let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
        let readback=if self.typed_properties && key.is_none(){name.as_ref().map(ByteString::share)}else{None};
        let result=self.slot()?;
        if prefix.is_none(){self.emit(I::Copy{dst:result,src:value})?;}
        if self.typed_properties && key.is_none(){
            if let Some(n)=&name{ self.emit(I::PropertyUpdateGuard{object:root,name:n.share(),value,increment:k==K::Inc})?; }
        }
        self.increment(value,k)?;
        if let Some(name)=name{
            if key.is_some(){self.emit(I::PropertyArraySet{object:root,name,parents,key,src:value})?;}
            else{self.emit(I::PropertySet{object:root,name,src:value})?;}
        }else if parents.is_empty(){self.emit(I::ArraySet{array:root,key,src:value})?;}
        else{self.emit(I::ArrayPathSet{array:root,parents,key,src:value})?;}
        if prefix.is_some(){
            if let Some(name)=readback {self.emit(I::PropertyGet {dst:result,object:root,name})?;}
            else {self.emit(I::Copy{dst:result,src:value})?;}
        }
        self.emit(I::Clear{slot:value})?;
        Ok(result)
    }
    // Discarded compound results use the same read/write contract without
    // allocating a result register. RHS executes before the supported fetch.
    pub(super) fn compound_path_assignment(&mut self,root:usize,name:Option<ByteString>,parents:Vec<usize>,key:Option<usize>,op:Op,d:usize)->Result<(),CompileError>{
        if name.is_none() && key.is_none(){return Err(self.error("compound assignment append unsupported"));}
        let start=self.code.len();let first=self.slots;let first_names=self.vars.len();let right=self.expr(0,d)?;self.nested_rhs(&parents,start,first,first_names)?;
        self.expect(K::Semi)?;
        let value=self.assignment_read(root,name.as_ref(),&parents,key,false)?;
        self.emit(I::Binary{dst:value,op,left:value,right})?;
        self.assignment_store(root,name,parents,key,key.is_some(),value,self.cur().pos)?;
        self.emit(I::Clear{slot:value})?;
        Ok(())
    }
    // Result temporaries must never alias the variable being updated.
    // Keep the established statement lowering for discarded results.
    pub(super) fn update_expression(&mut self,target:usize,k:K<'a>,prefix:bool)->Result<usize,CompileError>{
        if matches!(self.cur().k,K::Ls|K::Member|K::NullsafeMember|K::Inc|K::Dec){
            return Err(self.error("compound or chained update expression unsupported"));
        }
        let result=self.slot()?;
        if self.handlers.is_some()&&!self.in_method {
            let site=self.ts[self.at.saturating_sub(1)].pos;
            let old=self.handler_read(target,site)?;
            self.handler_update(target,old,k,site)?;
            self.emit(I::Copy{dst:result,src:if prefix{target}else{old}})?;
            return Ok(result)
        }
        if !prefix {self.emit(I::Copy{dst:result,src:target})?;}
        self.increment(target,k)?;
        if prefix {self.emit(I::Copy{dst:result,src:target})?;}
        Ok(result)
    }
    // Emit a quiet read of an already-evaluated lvalue path. Variable key
    // registers remain live across RHS evaluation, as in ordinary path writes.
    pub(super) fn coalesce_guard(&mut self,root:usize,name:Option<&ByteString>,parents:&[usize],key:Option<usize>)->Result<usize,CompileError>{
        let src=self.assignment_read(root,name,parents,key,true)?;
        let test=self.slot()?;
        self.emit(I::Presence{dst:test,src,empty:false})?;
        if src!=root {self.emit(I::Clear{slot:src})?;}
        let missing=self.emit(I::JumpIfFalse{src:test,target:0})?;
        let end=self.emit(I::Jump{target:0})?;
        self.patch(missing)?;
        Ok(end)
    }
    pub(super) fn simple_assignment(&mut self,dst:usize,d:usize,aliases:bool)->Result<(),CompileError>{
        if self.immutable_this(dst) { return Err(self.error("cannot modify this")); }
        match self.take().k {
            K::Inc=>self.increment(dst,K::Inc)?,
            K::Dec=>self.increment(dst,K::Dec)?,
            K::CoalesceAssign=>{let end=self.coalesce_guard(dst,None,&[],None)?;let src=self.expr(0,d+1)?;self.emit(I::Copy{dst,src})?;self.patch(end)?;},
            K::Update(op)=>{let right=self.expr(0,d+1)?;self.emit(I::Binary{dst,op,left:dst,right})?;},
            K::Assign=>{
                if aliases && self.eat(K::Amp){self.reference_source(dst,d+1)?;}
                else{
                    let first=self.slots;
                    let src=self.expr(0,d)?;
                    self.emit(I::Copy{dst,src})?;
                    // Release an allocation temporary once the named variable
                    // owns the instance. Never clear a CV or an alias.
                    let allocated=matches!(self.code.get(self.code.len().saturating_sub(2)),Some(I::ClassNew{dst,..}) if *dst==src);
                    if (self.destructors || allocated) && src>=first && !self.vars.iter().any(|(_,s)|*s==src) {
                        self.emit(I::Clear{slot:src})?;
                    }
                }
            },
            _=>return Err(self.error("expected variable assignment or update")),
        } Ok(())
    }
}
