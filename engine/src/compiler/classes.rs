//! Bounded predeclaration pass. Full syntax and bodies are parsed by Parser.
mod magic;
mod properties;
pub(super) use properties::{setter_at, SETTER_WIDTH};
use super::{err, CompileError, Token, K};
use crate::execution::class_authority::{Kind, Visibility};
use crate::execution::{self, MAX_ARGS, MAX_CLASSES, MAX_CLASS_METHODS, MAX_CLASS_NAME, MAX_FUNCTIONS};
use crate::execution::return_types::ReturnType;

pub(super) const CALL_STATIC: &[u8] = b"__callStatic";

pub(super) struct MethodPlan<'a> {
    pub(super) name: &'a [u8],
    pub(super) params: usize,
    pub(super) required: usize,
    pub(super) defaults: [Option<usize>; MAX_ARGS],
    pub(super) ref_mask: u32,
    pub(super) is_static: bool,
    pub(super) is_abstract: bool,
    pub(super) is_final: bool,
    pub(super) visibility: Visibility,
    pub(super) prototype_owner: usize,
    pub(super) signature_end: usize,
    pub(super) parameter_spans: [Option<(usize, usize)>; MAX_ARGS],
    pub(super) parameter_contracts: [Option<ReturnType>; MAX_ARGS],
    pub(super) parameter_signatures: [Option<crate::ByteString>; MAX_ARGS],
    pub(super) return_contract: Option<ReturnType>,
    pub(super) return_signature: Option<crate::ByteString>,
    return_start: usize,
    pub(super) has_return_type: bool,
    pub(super) declaration: usize,
    pub(super) names: [Option<&'a [u8]>; MAX_ARGS],
}
impl MethodPlan<'_> { pub(super) fn return_type_start(&self) -> usize { self.return_start } }
pub(super) struct ClassPlan<'a> {
    pub(super) readonly: bool,
    pub(super) dynamic: bool,
    pub(super) name: &'a [u8],
    pub(super) parent: Option<usize>,
    pub(super) kind: Kind,
    pub(super) interfaces: u64,
    pub(super) opening: usize,
    pub(super) declaration: usize,
    pub(super) methods: Vec<MethodPlan<'a>>,
    inherited: Vec<(usize, usize)>,
}

pub(super) fn effective_methods<'p, 'a: 'p>(
    plans: &'p [ClassPlan<'a>], class: usize,
) -> impl Iterator<Item = (usize, &'p MethodPlan<'a>)> {
    let plan = &plans[class];
    plan.methods.iter().map(move |method| (class, method))
        .chain(plan.inherited.iter().map(move |&(owner, index)| (owner, &plans[owner].methods[index])))
}

pub(super) fn resolve_method<'p, 'a: 'p>(
    plans: &'p [ClassPlan<'a>], class: usize, name: &[u8],
) -> Option<(usize, &'p MethodPlan<'a>)> {
    effective_methods(plans, class).find(|(_, method)| method.name.eq_ignore_ascii_case(name))
}

#[derive(Default)]
pub(super) struct Modifiers {
    pub(super) readonly: bool,
    pub(super) setter: Option<Visibility>,
    pub(super) visibility: Option<Visibility>,
    pub(super) is_static: bool,
    pub(super) is_abstract: bool,
    pub(super) is_final: bool,
}
impl Modifiers {
    pub(super) fn add(&mut self, token: K<'_>, pos: usize) -> Result<bool, CompileError> {
        let visibility = match token { K::Public => Some(Visibility::Public), K::Protected => Some(Visibility::Protected), K::Private => Some(Visibility::Private), _ => None };
        if let Some(visibility) = visibility {
            if self.visibility.replace(visibility).is_some() { return Err(err(pos, "duplicate visibility modifier")); }
        } else {
            let flag = match token { K::Readonly => &mut self.readonly, K::Static => &mut self.is_static, K::Abstract => &mut self.is_abstract, K::Final => &mut self.is_final, _ => return Ok(false) };
            if std::mem::replace(flag, true) { return Err(err(pos, "duplicate class member modifier")); }
        }
        Ok(true)
    }
}
fn add_interfaces<'a>(ts: &[Token<'a>], plans: &[ClassPlan<'a>], at: &mut usize, mask: &mut u64) -> Result<(), CompileError> {
    let mut direct = 0u64;
    loop {
        let token=ts.get(*at).ok_or_else(||err(0,"expected interface name"))?;
        let K::Name(name)=token.k else { return Err(err(token.pos,"expected interface name")); };
        let index=plans.iter().position(|p|p.kind==Kind::Interface && p.name.eq_ignore_ascii_case(name))
            .ok_or_else(||err(token.pos,"interface must be declared before use"))?;
        let bit=1u64<<index;
        if direct & bit != 0 { return Err(err(token.pos,"duplicate interface")); }
        direct |= bit;
        *mask |= bit | plans[index].interfaces;
        *at += 1;
        if ts.get(*at).is_none_or(|t|t.k!=K::Comma) { break; }
        *at += 1;
    }
    Ok(())
}

pub(super) fn plans<'a>(ts:&[Token<'a>], linking:bool, php_diagnostics:bool, diagnostic:&mut Option<super::DeclarationDiagnostic>, notices:&mut super::Notices)->Result<Vec<ClassPlan<'a>>,CompileError>{
    let mut classes:Vec<ClassPlan<'a>>=Vec::new();
    // No extra scan for historic modules beyond this cheap detection.
    if !ts.iter().any(|t|matches!(t.k,K::Class|K::Interface)){return Ok(classes);}
    let token=|i|ts.get(i).map(|t:&Token<'a>|t.k).unwrap_or(K::Eof);
    let mut i=0usize;
    let mut depth=0usize;
    let mut total_methods=0usize;
    let mut graph_work=64*1024*1024usize;
    while i<ts.len(){
        let t=ts[i];
        match t.k {
            K::Lb=>depth+=1,
            K::Rb=>depth=depth.checked_sub(1).ok_or_else(||err(t.pos,"unbalanced class scope"))?,
            K::Class if i>0 && token(i-1)==K::Scope=>{},
            K::Class|K::Interface=>{
                let declaration=i;
                let mut readonly_class=false;
                let mut before=i;
                while before>0 && matches!(token(before-1),K::Readonly|K::Final|K::Abstract) {
                    before-=1;
                    if token(before)==K::Readonly && std::mem::replace(&mut readonly_class,true) {
                        return Err(plan_error(ts[before].pos,php_diagnostics,diagnostic,&[b"Multiple readonly modifiers are not allowed"]));
                    }
                }
                if depth!=0{return Err(err(t.pos,"class declaration must be top-level"));}
                let K::Name(name)=token(i+1) else{return Err(err(t.pos,"expected user class name"));};
                let leaf = name.rsplit(|&b| b == b'\\').next().unwrap_or(name);
                if php_diagnostics && super::namespaces::builtin_type(leaf) {
                    let kind: &[u8] = if t.k == K::Interface { b"an interface" } else { b"a class" };
                    return Err(plan_error(t.pos,true,diagnostic,&[b"Cannot use \"",leaf,b"\" as ",kind,b" name as it is reserved"]));
                }
                if !execution::classes::class_name(name)||name.len()>MAX_CLASS_NAME||classes.iter().any(|c|c.name.eq_ignore_ascii_case(name)){return Err(err(t.pos,"invalid or duplicate class name"));}
                let kind = if t.k == K::Interface { Kind::Interface }
                    else if (before..i).any(|j|token(j)==K::Abstract) { Kind::Abstract }
                    else if (before..i).any(|j|token(j)==K::Final) { Kind::Final }
                    else { Kind::Concrete };
                if readonly_class && kind==Kind::Interface{return Err(err(t.pos,"readonly interface"));}
                let mut opening=i+2;
                let mut interfaces=0u64;
                let mut parent=None;
                if token(opening)==K::Extends {
                    opening+=1;
                    if kind==Kind::Interface { add_interfaces(ts,&classes,&mut opening,&mut interfaces)?; }
                    else {
                        let K::Name(parent_name)=token(opening) else {return Err(err(t.pos,"expected parent class"));};
                        let index=classes.iter().position(|p|p.name.eq_ignore_ascii_case(parent_name))
                            .ok_or_else(||err(t.pos,"parent must be a preceding user class"))?;
                        if classes[index].kind==Kind::Final { return Err(plan_error(t.pos,php_diagnostics,diagnostic,&[b"Class ",name,b" cannot extend final class ",classes[index].name])); }
                        if classes[index].kind==Kind::Interface { return Err(plan_error(t.pos,php_diagnostics,diagnostic,&[b"Class ",name,b" cannot extend interface ",classes[index].name])); }
                        parent=Some(index); interfaces=classes[index].interfaces; opening+=1;
                    }
                }
                if token(opening)==K::Implements {
                    if kind==Kind::Interface { return Err(err(t.pos,"interface cannot implement")); }
                    opening+=1; add_interfaces(ts,&classes,&mut opening,&mut interfaces)?;
                }
                if token(opening) != K::Lb { return Err(err(t.pos, "class modifiers unsupported")); }
                crate::memory::reserve(&mut classes,1,MAX_CLASSES).map_err(|_|err(t.pos,"class limit"))?;
                let mut methods:Vec<MethodPlan<'a>>=Vec::new();
                i = opening + 1;
                let mut body_depth=1usize;
                while body_depth!=0{
                    if php_diagnostics && body_depth==1 && i<ts.len() && matches!(token(i-1),K::Lb|K::Rb|K::Semi) {
                        properties::check(ts,i,name,kind==Kind::Interface,readonly_class,None,diagnostic)?;
                    }
                    match token(i){
                        K::Eof=>return Err(err(t.pos,"unterminated class")),
                        K::Class|K::Interface=>return Err(err(t.pos,"nested class unsupported")),
                        K::Lb=>body_depth+=1,
                        K::Rb=>body_depth-=1,
                        K::Function if body_depth==1=>{
                            let mut modifiers=Modifiers::default();
                            let mut before=i;
                            while before>0 {
                                match modifiers.add(token(before-1),ts[before-1].pos) {
                                    Ok(true)=>before-=1,
                                    Ok(false)=>break,
                                    Err(error)=>return Err(modifier_error(error,php_diagnostics,diagnostic)),
                                }
                            }
                            if modifiers.readonly{return Err(err(t.pos,"readonly method"));}
                            let is_static=modifiers.is_static;
                            let is_abstract=modifiers.is_abstract || kind==Kind::Interface;
                            let visibility=modifiers.visibility.unwrap_or(Visibility::Public);
                            let K::Name(m)=token(i+1) else{return Err(err(t.pos,"expected method name"));};
                            if kind==Kind::Interface && modifiers.is_abstract { return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[b"Interface method ",name,b"::",m,b"() must not be abstract"])); }
                            if is_abstract && modifiers.is_final { return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[b"Cannot use the final modifier on an abstract method"])); }
                            if kind==Kind::Interface && visibility!=Visibility::Public { return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[b"Access type for interface ",name,b"::",m,b"() must be public"])); }
                            if is_abstract && visibility==Visibility::Private { return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[b"Abstract function ",name,b"::",m,b"() cannot be declared private"])); }
                            if php_diagnostics && m.starts_with(b"__") {
                                if let Some(error) = magic::violation(ts, i, name, m, is_static, diagnostic) {
                                    return Err(error);
                                }
                            }
                            let constructor = m.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME);
                            if (is_static || is_abstract && !linking) && constructor { return Err(err(t.pos, "static or abstract constructor unsupported")); }
                            let name_position = ts[i + 1].pos;
                            let call_static = m.eq_ignore_ascii_case(CALL_STATIC);
                            if call_static && (!is_static || is_abstract && !php_diagnostics || visibility!=Visibility::Public) {
                                return Err(err(name_position, "__callStatic requires a static method"));
                            }
                            if m.len() > MAX_CLASS_NAME {
                                return Err(err(name_position, "method name limit"));
                            }
                            if methods.iter().any(|method| method.name.eq_ignore_ascii_case(m)) {
                                return Err(err(name_position, "duplicate method name"));
                            }
                            // __invoke is a real instance-call entry, not an
                            // arbitrary magic-method fallback. Keep its visibility
                            // and static dispatch contract explicit.
                            let invoke = m.eq_ignore_ascii_case(b"__invoke");
                            if invoke && (is_static || is_abstract || visibility != Visibility::Public) {
                                return Err(err(name_position, "__invoke must be a public concrete instance method"));
                            }
                            let overload=linking && !is_static && !is_abstract && visibility==Visibility::Public &&
                                [b"__call".as_slice(),b"__get",b"__set",b"__isset",b"__unset",b"__toString",b"__debugInfo",b"__destruct",b"__clone"].iter().any(|s|m.eq_ignore_ascii_case(s));
                            let serialization = linking && php_diagnostics && visibility == Visibility::Public && !is_abstract
                                && (if is_static { m.eq_ignore_ascii_case(b"__set_state") }
                                    else { [b"__serialize".as_slice(), b"__unserialize", b"__sleep", b"__wakeup"].iter().any(|s|m.eq_ignore_ascii_case(s))
                                        && (token(i+2)==K::Lp && ts[i+3..].iter().take_while(|t|t.k!=K::Lb).any(|t|t.k==K::Colon)) });
                            if m.starts_with(b"__") && !constructor && !call_static && !invoke && !overload && !serialization {
                                return Err(err(name_position, "magic method unsupported"));
                            }
                            if token(i+2)!=K::Lp{return Err(err(t.pos,"expected method parameters"));}
                            let mut j=i+3;
                            let mut n=0;
                            let mut ref_mask = 0u32;
                            let mut names = [None; MAX_ARGS];
                            let mut defaults = [None; MAX_ARGS];
                            let mut required = 0usize;
                            let mut parameter_spans=[None;MAX_ARGS];
                            while token(j)!=K::Rp{
                                if constructor && php_diagnostics && matches!(token(j),K::Public|K::Protected|K::Private|K::Readonly) {
                                    properties::check(ts,j,name,false,readonly_class,Some(ts[i].pos),diagnostic)?;
                                }
                                if n>=MAX_ARGS { return Err(err(t.pos,"method parameter limit")); }
                                if let Some(next) = super::parameters::scan_prefix(ts, j) {
                                    parameter_spans[n]=Some((j,next));
                                    j = next;
                                }
                                let by_ref = constructor && token(j) == K::Amp;
                                if by_ref { j += 1; }
                                let K::Var(parameter) = token(j) else {
                                    return Err(err(t.pos, "expected method parameter"));
                                };
                                if parameter == b"this" || n >= MAX_ARGS - usize::from(!is_static) || names[..n].contains(&Some(parameter)) {
                                    return Err(err(t.pos, "invalid or duplicate method parameter"));
                                }
                                names[n] = Some(parameter);
                                n+=1;j+=1;
                                // Slot zero belongs to the instance, before the declared arguments.
                                if by_ref { ref_mask |= 1 << n; }
                                if token(j) == K::Assign {
                                    if by_ref || call_static { return Err(err(t.pos, "default reference or magic parameter unsupported")); }
                                    let start = j + 1;
                                    j = super::parameters::default_end(ts, start)
                                        .ok_or_else(|| err(t.pos, "default must be a supported scalar constant expression"))?;
                                    defaults[n - 1] = Some(start);
                                } else {
                                    if required != n - 1 { return Err(err(t.pos, "required parameter after optional unsupported")); }
                                    required += 1;
                                }
                                if token(j)==K::Rp{break;}
                                if token(j)!=K::Comma{return Err(err(t.pos,"method defaults/references unsupported"));}
                                j+=1;
                            }
                            if (m.eq_ignore_ascii_case(b"__destruct") || m.eq_ignore_ascii_case(b"__clone")) && n!=0 {return Err(err(name_position,"destructor arguments"));}
                            if call_static && n != 2 {
                                return Err(err(name_position, "__callStatic requires two parameters"));
                            }
                            // The body parser owns type syntax. This pass only finds
                            // the concrete body and records that the signature is typed.
                            let mut opening = j + 1;
                            let return_start=opening;
                            let has_return_type = token(opening) == K::Colon;
                            if has_return_type {
                                opening += 1;
                                while !matches!(token(opening), K::Lb | K::Rb | K::Semi | K::Eof) {
                                    opening += 1;
                                }
                            }
                            let expected_body=if is_abstract { K::Semi } else { K::Lb };
                            if token(opening) != expected_body {
                                if is_abstract && token(opening)==K::Lb {
                                    return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[if kind==Kind::Interface { b"Interface function ".as_slice() } else { b"Abstract function " },name,b"::",m,b"() cannot contain body"]));
                                }
                                if !is_abstract && token(opening)==K::Semi {
                                    return Err(plan_error(ts[i].pos,php_diagnostics,diagnostic,&[b"Non-abstract method ",name,b"::",m,b"() must contain body"]));
                                }
                                return Err(err(t.pos, "method body does not match abstract contract"));
                            }
                            total_methods=total_methods.checked_add(1).ok_or_else(||err(t.pos,"method limit"))?;
                            if total_methods>MAX_FUNCTIONS{return Err(err(t.pos,"module method limit"));}
                            crate::memory::reserve(&mut methods,1,MAX_CLASS_METHODS).map_err(|_|err(t.pos,"method limit"))?;
                            methods.push(MethodPlan { name:m, params:n, required, defaults, ref_mask, is_static, is_abstract, is_final:modifiers.is_final, visibility, prototype_owner:classes.len(), signature_end:opening, parameter_spans, parameter_contracts:std::array::from_fn(|_|None), parameter_signatures:std::array::from_fn(|_|None), return_contract:None, return_signature:None, return_start, has_return_type, declaration:i, names });
                        },
                        _=>{},
                    }
                    i+=1;
                }
                let mut inherited = Vec::new();
                if let Some(parent) = parent {
                    let parent_plan = &classes[parent];
                    let declared = (0..parent_plan.methods.len()).map(|index| (parent, index));
                    for (owner, index) in declared.chain(parent_plan.inherited.iter().copied()) {
                        let ancestor_method = &classes[owner].methods[index];
                        graph_work=graph_work.checked_sub((1+methods.len())*(1+MAX_CLASS_NAME)+2*(1+ancestor_method.signature_end-ancestor_method.return_start)).ok_or_else(||err(t.pos,"class graph work limit"))?;
                        if let Some(replacement) = methods.iter_mut().find(|method| method.name.eq_ignore_ascii_case(ancestor_method.name)) {
                            if ancestor_method.visibility!=Visibility::Private && replacement.visibility!=Visibility::Private
                                && !ancestor_method.name.eq_ignore_ascii_case(execution::classes::CONSTRUCTOR_NAME) {
                                replacement.prototype_owner=ancestor_method.prototype_owner;
                            }
                            continue;
                        }
                        let limit = MAX_CLASS_METHODS - methods.len();
                        crate::memory::reserve(&mut inherited, 1, limit)
                            .map_err(|_| err(t.pos, "effective method limit"))?;
                        inherited.push((owner, index));
                    }
                }
                let plan=ClassPlan { readonly:readonly_class,dynamic:false,name, parent, kind, interfaces, opening, declaration, methods, inherited };
                if php_diagnostics && leaf==b"_" {
                    let message:&[u8]=if kind==Kind::Interface {b"Using \"_\" as an interface name is deprecated since 8.4"}
                        else {b"Using \"_\" as a class name is deprecated since 8.4"};
                    crate::memory::reserve(notices,1,MAX_CLASSES).map_err(|_|err(t.pos,"declaration diagnostic capacity"))?;
                    notices.push((t.pos,message));
                }
                classes.push(plan);
                continue;
            },
            _=>{},
        }
        i+=1;
    }
    Ok(classes)
}

fn plan_error(pos:usize, enabled:bool, diagnostic:&mut Option<super::DeclarationDiagnostic>, pieces:&[&[u8]])->CompileError {
    if enabled {
        match crate::ByteString::from_slices(pieces,8192,8192) {
            Ok(message)=>*diagnostic=Some(super::DeclarationDiagnostic { active_file:true,parse:false,message}),
            Err(_)=>return err(pos,"declaration diagnostic capacity"),
        }
    }
    err(pos,"invalid class declaration")
}

pub(super) fn modifier_error(error:CompileError, enabled:bool, diagnostic:&mut Option<super::DeclarationDiagnostic>)->CompileError {
    let message=match error.message {
        "duplicate visibility modifier"=>b"Multiple access type modifiers are not allowed".as_slice(),
        _=>return error,
    };
    plan_error(error.offset,enabled,diagnostic,&[message])
}
