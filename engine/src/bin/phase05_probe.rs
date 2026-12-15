#![forbid(unsafe_code)]
use php_rust_engine::{ArrayKey as K, ByteString, PhpArray, Value};
use std::{hint::black_box, mem::{size_of,align_of}, time::Instant};
fn hex(b:&[u8])->String { b.iter().map(|x|format!("{x:02x}")).collect::<Vec<_>>().join("") }
fn int(v:Option<&Value>)->i64 { match v { Some(Value::Int(x))=>*x,_=>panic!("expected int") } }
fn emit(a:&PhpArray) { for i in 0..a.len() { let(k,v)=a.entry(i).unwrap(); let key=match k.as_int(){Some(n)=>format!("i:{n}"),None=>format!("s:{}",hex(k.as_bytes().unwrap()))}; println!("{key}={}",int(Some(v))); } println!("--"); }
fn semantic(){
    let mut a=PhpArray::new(32); for n in [10,20,30] { a.append(Value::Int(n)).unwrap(); }
    let mut b=a.share(); b.set(K::int(0),Value::Int(99)).unwrap(); b.set(K::bytes(b"x"),Value::Int(7)).unwrap(); b.remove(&K::int(1)).unwrap(); b.set(K::int(1),Value::Int(8)).unwrap(); b.append(Value::Int(9)).unwrap(); emit(&a);emit(&b);
    let mut c=PhpArray::new(32); for k in [b"0".as_slice(),b"-0",b"01",b"+1",b"-4",b"\x00\xff",b"9223372036854775808"] { c.set(K::bytes(k),Value::Int(42)).unwrap(); } c.append(Value::Int(43)).unwrap();emit(&c);
    let mut d=PhpArray::new(8);d.set(K::int(-4),Value::Int(1)).unwrap();d.append(Value::Int(2)).unwrap();emit(&d);
    let s=ByteString::from_bytes(b"\x00\xffA",8).unwrap(); let mut t=s.share();t.set_byte(2,b'Z').unwrap();t.append(b"!").unwrap();println!("{}\n{}",hex(s.as_bytes()),hex(t.as_bytes()));
    let mut child=PhpArray::new(4);child.append(Value::Int(1)).unwrap();let mut x=PhpArray::new(4);x.append(Value::Array(child)).unwrap();let mut y=x.share();let mut ch=match y.get(&K::int(0)).unwrap(){Value::Array(a)=>a.share(),_=>panic!()};ch.set(K::int(0),Value::Int(2)).unwrap();y.set(K::int(0),Value::Array(ch)).unwrap();let get=|a:&PhpArray|match a.get(&K::int(0)).unwrap(){Value::Array(ch)=>int(ch.get(&K::int(0))),_=>panic!()};println!("{}:{}",get(&x),get(&y));
}
fn bench(){
    println!("LAYOUT Value size={} align={}",size_of::<Value>(),align_of::<Value>());
    println!("LAYOUT ByteString size={} align={}",size_of::<ByteString>(),align_of::<ByteString>());
    println!("LAYOUT PhpArray size={} align={}",size_of::<PhpArray>(),align_of::<PhpArray>());
    println!("case,n,round,elapsed_ns,checksum");
    for n in [4096usize,65536,262144] {
        for round in 0..=7 { for case in if round%2==0 {["read","write","exclusive"]} else {["exclusive","write","read"]} {
            let mut a=PhpArray::new(n); for i in 0..n {a.append(Value::Int(i as i64)).unwrap();}
            let first=K::int(0);let last=K::int(n as i64-1); let start=Instant::now();let mut sum=0;
            for _ in 0..64 { match case {"read"=>{let b=black_box(a.share());sum+=int(b.get(&first))+int(b.get(&last));},"write"=>{let mut b=black_box(a.share());b.set(first.clone(),Value::Int(-1)).unwrap();sum+=int(b.get(&first))+int(b.get(&last));black_box(&b);},_=>{a.set(first.clone(),Value::Int(-1)).unwrap();sum+=int(a.get(&first))+int(a.get(&last));a.set(first.clone(),Value::Int(0)).unwrap();black_box(&a);}} }
            let ns=start.elapsed().as_nanos();assert_eq!(int(a.get(&first)),0);assert_eq!(sum,64*(n as i64-if case=="read"{1}else{2}));if round>0 {println!("{case},{n},{round},{ns},{sum}");}
        } }
    }
}
fn main(){match std::env::args().nth(1).as_deref(){Some("semantic")=>semantic(),Some("bench")=>bench(),_=>std::process::exit(2)}}
