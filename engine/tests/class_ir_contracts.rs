#![forbid(unsafe_code)]
use php_rust_engine::{compiler::DEFAULT_LIMITS,execution::{self,Class,Method,Function,Instruction as I,Error,ArrayMode,CLASS_METADATA_LIMIT},ByteString,Heap,Value,PhpArray};
fn bytes(n:&[u8])->ByteString{ByteString::from_bytes(n,DEFAULT_LIMITS.string_bytes).unwrap()}
fn class(name:&[u8])->Class{Class{name:bytes(name),properties:Vec::new(),methods:Vec::new()}}
fn method(name:&[u8],function:usize)->Method{Method{name:bytes(name),function}}
fn scalar_body()->Vec<I>{vec![I::Const{dst:1,value:Value::Int(7)},I::Return{src:1}]}
fn func(code:Vec<I>)->Function{Function{code,slots:2,params:1,ref_mask:0}}
fn main_body()->Vec<I>{vec![I::Const{dst:0,value:Value::Int(1)},I::Return{src:0}]}
fn run(main:&[I],functions:&[Function],classes:&[Class])->Result<Value,Error>{execution::execute_class_module(main,4,functions,classes,DEFAULT_LIMITS,1024,ArrayMode::Contiguous).map(|(v,_)|v)}
fn bad(main:&[I],functions:&[Function],classes:&[Class],error:Error){assert_eq!(run(main,functions,classes).unwrap_err(),error);}
#[test]fn metadata_uninstantiated_duplicate_class(){bad(&main_body(),&[],&[class(b"c"),class(b"c")],Error::InvalidProgram);}
#[test]fn metadata_uninstantiated_reserved_or_noncanonical(){for n in [b"stdclass".as_slice(),b"C",b"class",b"",b"a\0",b"self"]{bad(&main_body(),&[],&[class(n)],Error::InvalidProgram);}}
#[test]fn metadata_duplicate_case_sensitive_fields(){let mut c=class(b"c");c.properties=vec![(bytes(b"x"),Value::Int(1)),(bytes(b"X"),Value::Int(2))];assert!(matches!(run(&main_body(),&[],&[c]).unwrap(),Value::Int(1)));let mut c=class(b"c");c.properties=vec![(bytes(b"x"),Value::Null),(bytes(b"x"),Value::Null)];bad(&main_body(),&[],&[c],Error::InvalidProgram);}
#[test]fn metadata_invalid_default_shapes(){let mut h=Heap::new(4,4,64);for v in [Value::Undefined,Value::Array(PhpArray::new(4)),Value::Object(h.object().unwrap()),Value::Float(f64::NAN)]{let mut c=class(b"c");c.properties.push((bytes(b"x"),v));bad(&main_body(),&[],&[c],Error::InvalidProgram);}}
#[test]fn metadata_exact_one_short(){let n=CLASS_METADATA_LIMIT-66;for size in [n,n+1]{let mut c=class(b"c");c.properties.push((bytes(b"x"),Value::Bytes(bytes(&vec![b'x';size]))));let r=run(&main_body(),&[],&[c]);if size==n{assert!(matches!(r.unwrap(),Value::Int(1)));}else{assert_eq!(r.unwrap_err(),Error::ResourceLimit);}}}
#[test]fn metadata_class_count(){for n in [64,65]{let c:Vec<_>=(0..n).map(|i|class(format!("c{i}").as_bytes())).collect();let r=run(&main_body(),&[],&c);if n==64{assert!(r.is_ok());}else{assert_eq!(r.unwrap_err(),Error::ResourceLimit);}}}
#[test]fn metadata_property_count(){for n in [64,65]{let mut c=class(b"c");c.properties=(0..n).map(|i|(bytes(format!("p{i}").as_bytes()),Value::Null)).collect();let r=run(&main_body(),&[],&[c]);if n==64{assert!(r.is_ok());}else{assert_eq!(r.unwrap_err(),Error::ResourceLimit);}}}
#[test]fn metadata_method_count(){for n in [32,33]{let mut c=class(b"c");let f:Vec<_>=(0..n).map(|_|func(scalar_body())).collect();c.methods=(0..n).map(|i|method(format!("m{i}").as_bytes(),i)).collect();let r=run(&main_body(),&f,&[c]);if n==32{assert!(r.is_ok());}else{assert_eq!(r.unwrap_err(),Error::ResourceLimit);}}}
#[test]fn metadata_out_of_range_method(){let mut c=class(b"c");c.methods.push(method(b"m",0));bad(&main_body(),&[],&[c],Error::InvalidFunction);}
#[test]fn metadata_same_body_two_owners(){let mut c=class(b"c");c.methods.push(method(b"m",0));let mut d=class(b"d");d.methods.push(method(b"n",0));bad(&main_body(),&[func(scalar_body())],&[c,d],Error::InvalidProgram);}
#[test]fn metadata_duplicate_method_name(){let mut c=class(b"c");c.methods=vec![method(b"m",0),method(b"m",1)];bad(&main_body(),&[func(scalar_body()),func(scalar_body())],&[c],Error::InvalidProgram);}
#[test]fn metadata_ref_receiver(){let mut c=class(b"c");c.methods.push(method(b"m",0));let f=Function{code:scalar_body(),slots:2,params:1,ref_mask:1};bad(&main_body(),&[f],&[c],Error::InvalidProgram);}
#[test]fn raw_class_index_even_unreachable(){let mut main=main_body();main.push(I::ClassNew{dst:1,class:1});bad(&main,&[],&[class(b"c")],Error::InvalidProgram);}
#[test]fn raw_class_index_in_uncalled_function(){let f=func(vec![I::ClassNew{dst:1,class:1},I::Return{src:1}]);bad(&main_body(),&[f],&[class(b"c")],Error::InvalidProgram);}
#[test]fn raw_class_slot_even_unreachable(){let mut main=main_body();main.push(I::ClassNew{dst:4,class:0});bad(&main,&[],&[class(b"c")],Error::InvalidSlot);}
#[test]fn raw_old_api_no_class_authority(){let mut main=main_body();main.push(I::ClassNew{dst:1,class:0});assert_eq!(execution::execute(&main,4,DEFAULT_LIMITS).unwrap_err(),Error::InvalidProgram);}
#[test]fn raw_method_wrong_owner(){let mut c=class(b"c");c.methods.push(method(b"m",0));let mut main=main_body();main.push(I::MethodCall{dst:1,class:1,function:0,args:vec![0]});bad(&main,&[func(scalar_body())],&[c,class(b"d")],Error::InvalidFunction);}
#[test]fn raw_ordinary_call_cannot_enter_method(){let mut c=class(b"c");c.methods.push(method(b"m",0));let mut main=main_body();main.push(I::Call{dst:1,function:0,args:vec![0]});bad(&main,&[func(scalar_body())],&[c],Error::InvalidFunction);}
#[test]fn raw_receiver_reassign_in_dead_method(){let mut c=class(b"c");c.methods.push(method(b"m",0));let mut body=scalar_body();body.push(I::Const{dst:0,value:Value::Int(9)});bad(&main_body(),&[func(body)],&[c],Error::InvalidProgram);}
#[test]fn raw_receiver_return(){let mut c=class(b"c");c.methods.push(method(b"m",0));bad(&main_body(),&[func(vec![I::Return{src:0}])],&[c],Error::InvalidProgram);}
#[test]
fn return_verification_cannot_read_or_replace_the_receiver() {
    let mut class = class(b"c");
    class.methods.push(method(b"m", 0));
    for (src, dst) in [(Some(0), 1), (Some(1), 0)] {
        let body = vec![I::VerifyReturn { src, dst }, I::Return { src: 1 }];
        bad(&main_body(), &[func(body)], std::slice::from_ref(&class), Error::InvalidProgram);
    }
}
#[test]fn raw_receiver_property_dst(){let mut c=class(b"c");c.properties.push((bytes(b"x"),Value::Int(1)));c.methods.push(method(b"m",0));let f=func(vec![I::PropertyGet{dst:0,object:0,name:bytes(b"x")},I::Return{src:0}]);bad(&main_body(),&[f],&[c],Error::InvalidProgram);}
#[test]fn raw_invalid_method_jump(){let mut c=class(b"c");c.methods.push(method(b"m",0));bad(&main_body(),&[func(vec![I::Jump{target:9}])],&[c],Error::InvalidTarget);}
#[test]fn raw_method_slot_and_empty_args(){let mut c=class(b"c");c.methods.push(method(b"m",0));let mut main=main_body();main.push(I::MethodCall{dst:1,class:0,function:0,args:vec![4]});bad(&main,&[func(scalar_body())],&[c],Error::InvalidSlot);let mut c=class(b"c");c.methods.push(method(b"m",0));let mut main=main_body();main.push(I::MethodCall{dst:1,class:0,function:0,args:vec![]});bad(&main,&[func(scalar_body())],&[c],Error::ArgumentCount);}
#[test]fn raw_receiver_snapshot_slots(){let mut main=main_body();main.push(I::MethodReceiver{dst:0,src:0,class:0});bad(&main,&[],&[class(b"c")],Error::InvalidProgram);}
#[test]fn raw_method_entry_and_return(){let mut c=class(b"c");c.methods.push(method(b"m",0));let main=[I::ClassNew{dst:0,class:0},I::MethodReceiver{dst:1,src:0,class:0},I::MethodCall{dst:2,class:0,function:0,args:vec![1]},I::Return{src:2}];assert!(matches!(run(&main,&[func(scalar_body())],&[c]).unwrap(),Value::Int(7)));}
#[test]fn raw_wrong_runtime_class(){let mut c=class(b"c");c.methods.push(method(b"m",0));let main=[I::ClassNew{dst:0,class:1},I::MethodCall{dst:1,class:0,function:0,args:vec![0]},I::Return{src:1}];bad(&main,&[func(scalar_body())],&[c,class(b"d")],Error::UnsupportedOperands);}
#[test]fn raw_class_and_element_domain_disjoint(){let main=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ElementAlias{dst:1,array:2,key:3}];bad(&main,&[],&[class(b"c")],Error::InvalidProgram);}

#[test]
fn raw_named_method_validates_even_dead_instructions() {
    let mut c = class(b"c");
    c.methods.push(method(b"m", 0));
    let functions = [func(scalar_body())];
    let mut main = main_body();
    main.push(I::MethodNamedReceiver { dst: 1, src: 0, name: bytes(b"M") });
    bad(&main, &functions, &[c], Error::InvalidProgram);
}

#[test]
fn raw_named_call_derives_target_from_the_object() {
    let mut c = class(b"c");
    c.methods.push(method(b"m", 0));
    let mut d = class(b"d");
    d.methods.push(method(b"m", 1));
    let classes = [c, d];
    let functions = [func(scalar_body()), func(vec![
        I::Const { dst: 1, value: Value::Int(9) },
        I::Return { src: 1 },
    ])];
    let main = [
        I::ClassNew { dst: 0, class: 1 },
        I::MethodNamedReceiver { dst: 1, src: 0, name: bytes(b"m") },
        I::MethodNamedCall { dst: 2, name: bytes(b"m"), args: vec![1] },
        I::Return { src: 2 },
    ];
    assert!(matches!(run(&main, &functions, &classes).unwrap(), Value::Int(9)));
}

#[test]
fn raw_constructor_uses_existing_class_and_method_authority() {
    let mut c = class(b"c");
    c.methods.push(method(b"__construct", 0));
    let functions = [func(scalar_body())];
    let main = [
        I::ClassNew { dst: 0, class: 0 },
        I::MethodCall { dst: 1, class: 0, function: 0, args: vec![0] },
        I::Return { src: 1 },
    ];
    assert!(matches!(run(&main, &functions, &[c]).unwrap(), Value::Int(7)));

    let mut c = class(b"c");
    c.methods.push(method(b"__construct", 0));
    let mut main = main_body();
    main.push(I::MethodNamedCall { dst: 1, name: bytes(b"__construct"), args: vec![0] });
    bad(&main, &functions, &[c], Error::InvalidProgram);
}

#[test]
fn raw_constructor_reference_must_be_a_cell() {
    let mut c = class(b"c");
    c.methods.push(method(b"__construct", 0));
    let functions = [Function { code: scalar_body(), slots: 2, params: 2, ref_mask: 2 }];
    let main = [
        I::ClassNew { dst: 0, class: 0 },
        I::Const { dst: 1, value: Value::Int(3) },
        I::MethodCall { dst: 2, class: 0, function: 0, args: vec![0, 1] },
        I::Return { src: 1 },
    ];
    bad(&main, &functions, &[c], Error::ReferenceArgument);
}

#[test]
fn raw_constructor_receiver_remains_by_value() {
    let mut c = class(b"c");
    c.methods.push(method(b"__construct", 0));
    let functions = [Function { code: scalar_body(), slots: 2, params: 2, ref_mask: 3 }];
    bad(&main_body(), &functions, &[c], Error::InvalidProgram);
}

#[test]
fn raw_ordinary_method_cannot_declare_reference_parameter() {
    let mut c = class(b"c");
    c.methods.push(method(b"m", 0));
    let functions = [Function { code: scalar_body(), slots: 2, params: 2, ref_mask: 2 }];
    bad(&main_body(), &functions, &[c], Error::InvalidProgram);
}

#[test]
fn parameter_verification_rejects_the_receiver_and_reference_slots() {
    use execution::{ParameterKind, ParameterType};
    let check = |slot| I::VerifyParameter {
        slot, name: bytes(b"arg"),
        contract: ParameterType { kind: ParameterKind::Int, nullable: false }, variadic: false, by_ref: false,
    };
    let mut object = class(b"c");
    object.methods.push(method(b"m", 0));
    let receiver = func(vec![check(0), I::Return { src: 1 }]);
    bad(&main_body(), &[receiver], &[object], Error::InvalidProgram);

    let reference = Function { code: vec![check(0), I::Return { src: 0 }], slots: 1, params: 1, ref_mask: 1 };
    bad(&main_body(), &[reference], &[], Error::InvalidProgram);
}
