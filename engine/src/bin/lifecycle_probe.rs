#![forbid(unsafe_code)]
use php_rust_engine::{ByteString, Heap, PhpArray, Value};
use std::mem::{align_of,size_of};
use std::time::Instant;
fn key(s:&[u8])->ByteString { ByteString::from_bytes(s,64).unwrap() }
fn num(v:&Value)->i64 { if let Value::Int(n)=v{*n}else{panic!("integer expected")} }
fn semantic(){
    let mut h=Heap::new(64,4,256);
    let a=h.root(&Value::Int(10)).unwrap();let b=h.root(&Value::Null).unwrap();let c=h.root(&Value::Null).unwrap();
    h.bind_alias(b,a).unwrap();let v=h.raw_root(a).unwrap().share();h.assign_root(c,&v).unwrap();h.assign_root(b,&Value::Int(20)).unwrap();
    println!("alias:{}:{}:{}",num(h.read_root(a).unwrap()),num(h.read_root(b).unwrap()),num(h.read_root(c).unwrap()));
    let x=h.object().unwrap();let r=h.root(&Value::Object(x)).unwrap();let s=h.root(&Value::Object(x)).unwrap();h.set_property(x,&key(b"value"),&Value::Int(20)).unwrap();
    let same=matches!((h.read_root(r).unwrap(),h.read_root(s).unwrap()),(Value::Object(i),Value::Object(j)) if i==j);
    println!("object:{}:{}",num(h.property(x,b"value").unwrap().unwrap()),u8::from(same));
    let y=h.object().unwrap();h.set_property(x,&key(b"next"),&Value::Object(y)).unwrap();h.set_property(y,&key(b"next"),&Value::Object(x)).unwrap();
    h.remove_root(s).unwrap();h.collect().unwrap();println!("reachable:{}:{}",u8::from(h.is_live(x)),u8::from(h.is_live(y)));
    h.remove_root(r).unwrap();h.collect().unwrap();println!("collected:{}:{}",u8::from(!h.is_live(x)),u8::from(!h.is_live(y)));
}
fn bench(){
    println!("LAYOUT Value size={} align={}",size_of::<Value>(),align_of::<Value>());
    println!("case,n,round,create_ns,trace_ns,sweep_ns,collected");
    for n in [1024usize,8192,32768] {
        for round in 0..=7 {
            for cyclic in if round%2==0 {[false,true]}else{[true,false]} {
                let mut h=Heap::new(n+1,1,n*4);let k=key(b"next");let mut ids=Vec::with_capacity(n);
                let t=Instant::now();for _ in 0..n {ids.push(h.object().unwrap());}
                if cyclic {for p in ids.chunks_exact(2){h.set_property(p[0],&k,&Value::Object(p[1])).unwrap();h.set_property(p[1],&k,&Value::Object(p[0])).unwrap();}}
                let mut array=PhpArray::new(n);for &id in &ids{array.append(Value::Object(id)).unwrap();}
                let root=h.root(&Value::Array(array)).unwrap();let create=t.elapsed().as_nanos();
                let t=Instant::now();let reachable=h.collect().unwrap();let trace=t.elapsed().as_nanos();
                assert_eq!(reachable.objects,0);assert!(ids.iter().all(|&id|h.is_live(id)));
                h.remove_root(root).unwrap();let t=Instant::now();let result=h.collect().unwrap();let sweep=t.elapsed().as_nanos();
                assert_eq!(result.objects,n);assert_eq!(h.live_slots(),0);assert!(ids.iter().all(|&id|!h.is_live(id)));
                if round>0{println!("{},{n},{round},{create},{trace},{sweep},{}",if cyclic{"cycle"}else{"ordinary"},result.objects);}
            }
        }
    }
}
fn main(){match std::env::args().nth(1).as_deref(){Some("semantic")=>semantic(),Some("bench")=>bench(),_=>std::process::exit(2)}}
