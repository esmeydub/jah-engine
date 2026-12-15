#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, PhpArray, Value};
use std::{hint::black_box,time::Instant};
fn num(v: Option<&Value>)->i64 { match v { Some(Value::Int(n))=>*n,_=>panic!("int expected") } }
fn build(mode:&str,n:usize)->PhpArray { let mut a=if mode=="segmented"{PhpArray::new_segmented(n+1)}else{PhpArray::new(n+1)}; for i in 0..n { a.append(Value::Int(i as i64)).unwrap(); } a }
fn semantic(){
    let a=build("segmented",513); let mut b=a.share(); b.set(K::int(256),Value::Int(-1)).unwrap();
    assert_eq!(a.shared_segments(&b),Some(2));
    println!("{}:{}:{}",num(a.get(&K::int(256))),num(b.get(&K::int(256))),b.len());
    b.remove(&K::int(512)).unwrap(); println!("{}",b.append(Value::Int(42)).unwrap());
    b.set(K::bytes(b"x"),Value::Int(7)).unwrap(); b.remove(&K::int(0)).unwrap(); b.set(K::int(0),Value::Int(8)).unwrap();
    for i in [0,255,256,b.len()-3,b.len()-2,b.len()-1] { let(k,v)=b.entry(i).unwrap(); match k.as_int(){Some(x)=>println!("i:{x}={}",num(Some(v))),None=>println!("s:{}={}",std::str::from_utf8(k.as_bytes().unwrap()).unwrap(),num(Some(v)))} }
    println!("original:{}:{}",a.len(),num(a.get(&K::int(0))));
}
fn bench(mode:&str,case:&str,n:usize){
    let mut a=if case=="build" { None } else { Some(build(mode,n)) };
    let mut sum=0i64; let mut observed_shared=0; let t=Instant::now();
    match case {
        "build"=>{a=Some(black_box(build(mode,n)));},
        "write"=>{let a=a.as_ref().unwrap(); for j in 0..64 { let mut b=black_box(a.share()); let i=(j*257)%n; b.set(K::int(i as i64),Value::Int(-1)).unwrap(); sum+=num(b.get(&K::int(i as i64))); black_box(&b); }},
        "scan"=>{let a=a.as_ref().unwrap();for _ in 0..8 {for i in 0..n {sum+=num(black_box(a.get(&K::int(i as i64))));}}},
        "exclusive"=>{let a=a.as_mut().unwrap();for j in 0..4096 {let i=(j*257)%n; a.set(K::int(i as i64),Value::Int(-1)).unwrap();sum+=num(a.get(&K::int(i as i64)));a.set(K::int(i as i64),Value::Int(i as i64)).unwrap();black_box(&a);}},
        "promote"=>{let a=a.as_ref().unwrap();let mut b=black_box(a.share()); b.set(K::bytes(b"x"),Value::Int(42)).unwrap();sum=num(b.get(&K::bytes(b"x")));black_box(&b);},
        _=>panic!("unknown case")
    }
    let ns=t.elapsed().as_nanos(); let a=a.unwrap();
    assert_eq!(a.len(),n);for i in 0..n { assert_eq!(num(a.get(&K::int(i as i64))),i as i64); }
    if case=="build" {sum=(n as i64)*(n as i64-1)/2;}
    let expected=match case {"build"=>n as i64*(n as i64-1)/2,"write"=>-64,"scan"=>4*n as i64*(n as i64-1),"exclusive"=>-4096,"promote"=>42,_=>unreachable!()};assert_eq!(sum,expected);
    if mode=="segmented" { let mut b=a.share();b.set(K::int(0),Value::Int(-1)).unwrap();observed_shared=a.shared_segments(&b).unwrap();assert_eq!(observed_shared,n.div_ceil(256)-1); }
    println!("{mode},{case},{n},{ns},{sum},{observed_shared}");
}
fn main(){let args:Vec<String>=std::env::args().collect(); match args.get(1).map(String::as_str){Some("semantic")=>semantic(),Some("bench") if args.len()==5=>bench(&args[2],&args[3],args[4].parse().unwrap()),_=>std::process::exit(2)}}
