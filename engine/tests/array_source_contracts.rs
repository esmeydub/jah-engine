use php_rust_engine::{compiler::{compile, DEFAULT_LIMITS, OUTPUT_LIMIT}, execution::{self, ArrayMode, Error, Instruction as I}, ArrayKey, Value, DataError};
fn run(s:&[u8],mode:ArrayMode)->Result<(Value,Vec<u8>),Error>{compile(s,DEFAULT_LIMITS).unwrap().run_with_array_mode(DEFAULT_LIMITS,OUTPUT_LIMIT,mode)}
const MODES:[ArrayMode;2]=[ArrayMode::Contiguous,ArrayMode::Segmented];
#[test] fn source_copy_on_write_and_append(){for mode in MODES {
    let (v,o)=run(b"<?php $a=[10,20];$b=$a;$b[0]=99;$b[]=30;echo $a[0],':',$b[0],':',count($a),':',count($b);return $b;",mode).unwrap();
    assert_eq!(o.as_slice(),b"10:99:2:3");let Value::Array(a)=v else{panic!()};assert_eq!(a.len(),3);assert!(matches!(a.get(&ArrayKey::int(2)),Some(Value::Int(30))));
}}
#[test] fn source_representation_is_explicit(){for mode in MODES {
    let (v,_)=run(b"<?php $a=[];$i=0;while($i<600){$a[]=$i;$i=$i+1;}return $a;",mode).unwrap();
    let Value::Array(a)=v else{panic!()};assert_eq!(a.segment_count(),if mode==ArrayMode::Segmented{Some(3)}else{None});assert!(matches!(a.get(&ArrayKey::int(599)),Some(Value::Int(599))));
}}
#[test] fn source_key_normalization_order_and_next(){for mode in MODES {
    let (v,_)=run(b"<?php $a=[-4=>1,2,'01'=>3,'1'=>4,true=>5,null=>6,'\x00\xff'=>7,];$a[]=8;return $a;",mode).unwrap();
    let Value::Array(a)=v else{panic!()};assert_eq!(a.len(),7);
    for (i,k) in [ArrayKey::int(-4),ArrayKey::int(-3),ArrayKey::bytes(b"01"),ArrayKey::int(1),ArrayKey::bytes(b""),ArrayKey::bytes(b"\0\xff"),ArrayKey::int(2)].iter().enumerate(){assert_eq!(&a.entry(i).unwrap().0,k);}
    assert!(matches!(a.get(&ArrayKey::int(1)),Some(Value::Int(5))));
}}
#[test] fn source_array_truth_and_count(){for mode in MODES {
    let (v,o)=run(b"<?php $a=[];if($a){echo 'bad';}else{echo 'empty';}$a[]=null;if($a){echo ':full';}return count($a);",mode).unwrap();assert!(matches!(v,Value::Int(1)));assert_eq!(o.as_slice(),b"empty:full");
}}
#[test] fn literal_is_fresh_each_iteration(){for mode in MODES {
    let (v,_)=run(b"<?php $i=0;$s=0;while($i<4){$a=[1];$a[0]=$a[0]+$i;$s=$s+$a[0];$i=$i+1;}return $s;",mode).unwrap();assert!(matches!(v,Value::Int(10)));
}}
#[test] fn invalid_runtime_array_operations(){for mode in MODES {
    for (s,e) in [(b"<?php $a=[];return $a[0];".as_slice(),Error::MissingArrayKey),(b"<?php $a=[];$a[1.5]=1;",Error::InvalidArrayKey),(b"<?php $a=[1];$a[0][1]=2;",Error::UnsupportedOperands),(b"<?php $a=1;$a[]=2;",Error::UnsupportedOperands),(b"<?php return count(1);",Error::UnsupportedOperands),(b"<?php return [1]*[2];",Error::UnsupportedValue)] {assert_eq!(run(s,mode).unwrap_err(),e);}
}}
#[test] fn source_array_strict_comparison(){for mode in MODES {
    for (src,expected) in [(b"<?php $a=[];return $a===$a;".as_slice(),true),(b"<?php $a=[];return $a!==$a;",false),(b"<?php $a=[1];$b=$a;$b[0]=2;return $a===$b;",false)] {
        let (value,output)=run(src,mode).unwrap();assert!(matches!(value,Value::Bool(b) if b==expected));assert!(output.is_empty());
    }
}}
#[test] fn malformed_array_grammar_rejected(){for s in [b"<?php $a=[1,,2];".as_slice(),b"<?php $a=[];$a[][1]=2;",b"<?php $a=[1=>];",b"<?php $a=[];return $a[];",b"<?php $a=[1];return $a[0][];",b"<?php $a=array[1];",b"<?php $a=array(1,,2);",b"<?php $a=array(1=>);",b"<?php $a=array(1];"]{assert!(compile(s,DEFAULT_LIMITS).is_err());}}
#[test] fn array_instructions_validate_unreachable_and_limits(){
    let p=[I::Const{dst:0,value:Value::Int(1)},I::Return{src:0},I::ArraySet{array:0,key:Some(9),src:0}];
    assert_eq!(execution::execute(&p,1,DEFAULT_LIMITS).unwrap_err(),Error::InvalidSlot);
    // Check the existing array boundary contract without running a huge allocation.
    let mut a=php_rust_engine::PhpArray::new(1);a.append(Value::Int(1)).unwrap();assert_eq!(a.append(Value::Int(2)).unwrap_err().0,DataError::LimitExceeded);
}

#[test]
fn long_array_literals_share_order_keys_and_copy_on_write() {
    for mode in MODES {
        let source = b"<?php $a=ArRaY(3=>array(5), 'a'=>[], 9,);$b=$a;$b[3][0]=8;$b[]=11;echo $a[3][0],':',$b[3][0],':',$b[4],':',$b[5],':',count($a['a']);return array(7,9)[1];";
        let (value, output) = run(source, mode).unwrap();
        assert!(matches!(value, Value::Int(9)));
        assert_eq!(output, b"5:8:9:11:0");
    }
}

#[test]
fn long_array_literals_evaluate_keys_and_values_in_order() {
    for mode in MODES {
        let source = b"<?php function mark($n){echo $n;return $n;}array(mark(1)=>mark(2),mark(3));$a=array(mark(4)=>mark(5),mark(6));echo ':',$a[4],':',$a[5];";
        let (_, output) = run(source, mode).unwrap();
        assert_eq!(output, b"123456:5:6");
    }
}
