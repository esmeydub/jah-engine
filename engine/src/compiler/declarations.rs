use super::*;

impl<'a> Parser<'a> {
    pub(super) fn declaration(&mut self)->Result<(),CompileError>{self.declaration_inner(None, false).map(|_|())}
    pub(super) fn declaration_inner(&mut self,class:Option<usize>, is_static:bool)->Result<usize,CompileError>{
        let declaration_pos = self.cur().pos;
        self.expect(K::Function)?; let t=self.take();
        let K::Name(name)=t.k else{return Err(err(t.pos,"expected supported function name"));};
        let id=self.symbol_in(name,class)?;
        self.symbols[id].declaration_line=self.line(declaration_pos);
        if self.symbols[id].function.is_some(){return Err(err(t.pos,"duplicate function"));}
        let method_index = if let Some(class) = class {
            Some(self.class_plans[class].methods.iter().position(|method| method.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| err(t.pos, "method parameter predeclaration mismatch"))?)
        } else { None };
        // Top-level unconditional declarations compile into independent code and local slots.
        let main_labels=std::mem::take(&mut self.labels);let main_vars=std::mem::take(&mut self.vars); let main_code=std::mem::take(&mut self.code);
        let main_slots=std::mem::take(&mut self.slots);
        let main_sites=std::mem::take(&mut self.sites);
        self.expect(K::Lp)?; let mut params=0; let mut ref_mask=0u32;
        self.lexical_class=class;
        self.named_callable=Some((class,name));
        self.method_body=class.is_some();
        self.in_method=self.method_body && !is_static;
        self.closure_this=false;
        let constructor = self.in_method && name.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME);
        if self.in_method{self.variable(b"this")?;params=1;}
        let mut parameter_defaults = Vec::new();
        if !self.eat(K::Rp){loop{
            let typed = if let Some(end) = parameters::scan_prefix(&self.ts, self.at) {
                let contract = if let (Some(class), Some(index)) = (class, method_index) {
                    let parameter = params - usize::from(self.in_method);
                    let contract = self.class_plans[class].methods[index].parameter_contracts[parameter].take()
                        .ok_or_else(|| self.error("method parameter contract missing"))?;
                    self.at = end;
                    contract
                } else {
                    let (contract, _) = return_types::parse_parameter(self, declaration_pos)?;
                    if self.at != end { return Err(self.error("parameter type signature mismatch")); }
                    contract
                };
                Some(contract)
            } else { None };
            let scalar = typed.as_ref().and_then(parameters::scalar);
            let by_ref=self.eat(K::Amp); let rest=self.eat(K::Ellipsis);if rest && by_ref{return Err(self.error("variadic reference unsupported"));} let t=self.take(); let K::Var(n)=t.k else{return Err(err(t.pos,"expected parameter"));};
            if typed.is_some() && class.is_some() && (by_ref || !self.php_diagnostics && name.eq_ignore_ascii_case(classes::CALL_STATIC)) {
                return Err(err(t.pos, "typed method reference or magic parameter unsupported"));
            }
            if by_ref && typed.is_some() && scalar.is_none() {
                return Err(err(t.pos, "general typed reference parameter unsupported"));
            }
            if class.is_none() && scalar.is_none() {
                if let Some(contract) = &typed { self.class_metadata(parameters::metadata_cost(contract, 0, t.pos)?)?; }
            }
            if params>=MAX_ARGS || self.vars.iter().any(|(name,_)|*name==n) || n==b"this" {return Err(err(t.pos,"duplicate or too many parameters"));}
            if class.is_some() && ((by_ref && !constructor) || rest
                || (name.eq_ignore_ascii_case(classes::CALL_STATIC) && self.cur().k == K::Assign)) {
                return Err(err(t.pos, "method parameter form unsupported"));
            }
            if by_ref {ref_mask |= 1u32 << params;}
            let slot = self.variable(n)?; params+=1;
            if !rest && self.eat(K::Assign) {
                if by_ref {return Err(self.error("default reference parameter unsupported"));}
                let value = self.default_value()?;
                if let Some(contract) = &typed {
                    parameters::validate_default(self, contract, &value, n, declaration_pos, t.pos)?;
                }
                self.retain_parameter_default(&mut parameter_defaults, value)?;
            }
            if let Some(contract) = typed {
                let name = ByteString::from_bytes(n, self.limits.string_bytes)
                    .map_err(|_| err(t.pos, "parameter name capacity"))?;
                if let Some(contract) = scalar {
                    self.emit_at(I::VerifyParameter { slot, name, contract, variadic: rest, by_ref }, declaration_pos, 0)?;
                } else {
                    self.emit_at(I::VerifyGeneralParameter { slot, name,
                        contract: execution::GeneralParameterType { contract }, variadic: rest }, declaration_pos, 0)?;
                }
            }
            if rest {self.eat(K::Comma);self.expect(K::Rp)?;break;}
            if self.eat(K::Rp){break;} self.expect(K::Comma)?; if self.eat(K::Rp){break;}
        }}
        if self.eat(K::Colon) {
            if let Some(class) = class {
                if constructor {
                    let owner = self.class_plans[class].name;
                    return Err(self.declaration_error(t.pos, false,
                        &[b"Method ", owner, b"::", name, b"() cannot declare a return type"]));
                }
                if !self.php_diagnostics && name.eq_ignore_ascii_case(classes::CALL_STATIC) {
                    return Err(err(t.pos, "typed magic method unsupported"));
                }
            }
            let contract = if let Some(class)=class {
                let index=self.class_plans[class].methods.iter().position(|method|method.name.eq_ignore_ascii_case(name))
                    .ok_or_else(||err(t.pos,"method return predeclaration mismatch"))?;
                let method=&mut self.class_plans[class].methods[index];
                self.at=method.signature_end;
                method.return_contract.take().ok_or_else(||err(t.pos,"method return contract missing"))?
            } else { return_types::parse(self)? };
            self.return_type = Some(contract);
        }
        if let Some(message)=self.attributes.notice(declaration_pos,class.map(|c|self.class_plans[c].name),name)?{
            if self.handlers.is_some(){
                let src=self.constant(Value::Bytes(message))?;
                self.diagnostic_event(execution::DiagnosticEvent::DeprecatedCall,src,None,declaration_pos)?;
                self.emit(I::Clear{slot:src})?;
            }else{
                self.emit(I::Deprecation{message})?;
            }
        }
        self.block(1)?;
        self.resolve_labels()?;self.labels=main_labels;
        let end = self.ts[self.at - 1].pos;
        self.emit_return(None, end)?;
        let pos=self.cur().pos;
        let extra=temporary_lifetime::lower_all(&mut self.code,self.slots,&self.vars,self.limits.instructions-self.emitted,pos,&mut self.sites)?;
        self.emitted+=extra;
        let code=std::mem::replace(&mut self.code,main_code);
        let slots=std::mem::replace(&mut self.slots,main_slots);
        self.symbols[id].variables=std::mem::replace(&mut self.vars,main_vars);
        self.symbols[id].sites=std::mem::replace(&mut self.sites,main_sites);
        self.symbols[id].source_name=name;
        self.symbols[id].return_type=self.return_type.take();
        self.symbols[id].parameter_defaults=parameter_defaults;
        self.symbols[id].function=Some(Function{code,slots,params,ref_mask});self.in_method=false;self.method_body=false;self.lexical_class=None;self.closure_this=false;self.named_callable=None;Ok(id)
    }
    pub(super) fn emit_return(&mut self, src: Option<usize>, pos: usize) -> Result<(), CompileError> {
        let src = if self.return_type.as_ref().is_some_and(|contract| !return_types::is_builtin(contract, Builtin::Void)) {
            let dst = self.slot()?;
            self.emit_at(I::VerifyReturn { src, dst }, pos, 0)?;
            dst
        } else if let Some(src) = src {
            src
        } else {
            self.constant(Value::Null)?
        };
        self.emit(I::Return { src })?;
        Ok(())
    }
}
