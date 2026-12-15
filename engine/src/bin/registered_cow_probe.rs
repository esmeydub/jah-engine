#![forbid(unsafe_code)]
//! Native explicit-storage scenarios, not execution of PHP source.
use php_rust_engine::{ArrayKey, ByteString, Heap, PhpArray, ReferenceId, RootId, Value};
use std::{hint::black_box, time::Instant};
fn key(i:i64)->ArrayKey {ArrayKey::int(i)}
fn name(n:&[u8])->ByteString {ByteString::from_bytes(n,64).unwrap()}
fn table(seg:bool,n:usize)->PhpArray {if seg {PhpArray::new_segmented(n)} else {PhpArray::new(n)}}
fn make(h:&mut Heap,seg:bool,n:usize)->(PhpArray,ReferenceId,RootId){
    let x=h.root(&Value::Int(10)).unwrap(); let r=h.root(&Value::Null).unwrap(); h.bind_alias(r,x).unwrap();
    let id=match h.raw_root(r).unwrap(){Value::Reference(id)=>*id,_=>panic!("reference")};
    let mut a=table(seg,n); h.bind_table_element(&mut a,key(0),id).unwrap();
    for _ in 1..n {a.append(Value::Int(0)).unwrap();}
    h.remove_root(x).unwrap(); (a,id,r)
}
fn int(v:&Value)->i64 {match v{Value::Int(n)=>*n,_=>panic!("integer")}}
fn read(h:&Heap,a:&PhpArray,i:i64)->i64 {int(h.dereference(a.get(&key(i)).unwrap()).unwrap())}
fn write(h:&mut Heap,a:&mut PhpArray,i:i64,v:i64){h.assign_registered_scalar(a,&key(i),&Value::Int(v),65536).unwrap();}
fn semantic(seg:bool,case:&str){
    let mut h=Heap::new(128,8,65536);
    let (mut a,id,r)=make(&mut h,seg,257);
    match case {
        "active"=>{let mut b=a.share();write(&mut h,&mut b,0,20);print!("{}:{}:{}",read(&h,&a,0),int(h.read_root(r).unwrap()),read(&h,&b,0));},
        "single"=>{h.remove_root(r).unwrap();let mut b=a.share();write(&mut h,&mut b,0,20);print!("{}:{}",read(&h,&a,0),read(&h,&b,0));},
        "copy_then_unset"=>{let mut b=a.share();h.remove_root(r).unwrap();write(&mut h,&mut b,0,20);print!("{}:{}",read(&h,&a,0),read(&h,&b,0));},
        "split_then_unset"=>{let mut b=a.share();write(&mut h,&mut b,256,1);h.remove_root(r).unwrap();write(&mut h,&mut b,0,20);print!("{}:{}:{}:{}",read(&h,&a,0),read(&h,&b,0),read(&h,&a,256),read(&h,&b,256));},
        "collapse_other_block"=>{h.remove_root(r).unwrap();let mut b=a.share();write(&mut h,&mut b,256,1);write(&mut h,&mut a,0,20);print!("{}:{}:{}",read(&h,&a,0),read(&h,&b,0),read(&h,&b,256));},
        "destroy_split"=>{let mut b=a.share();write(&mut h,&mut b,256,1);h.remove_root(r).unwrap();drop(b);let mut c=a.share();write(&mut h,&mut c,0,20);print!("{}:{}",read(&h,&a,0),read(&h,&c,0));},
        "two_locations"=>{h.bind_table_element(&mut a,key(1),id).unwrap();h.remove_root(r).unwrap();let mut b=a.share();write(&mut h,&mut b,0,20);print!("{}:{}:{}",read(&h,&a,0),read(&h,&a,1),read(&h,&b,1));},
        "retained"|"collected"=>{
            let keep=h.root(&Value::Array(a.share())).unwrap();let o=h.object().unwrap();
            let mut b=a.share();write(&mut h,&mut b,256,1);h.set_property(o,&name(b"a"),&Value::Array(b)).unwrap();
            h.set_property(o,&name(b"self"),&Value::Object(o)).unwrap();h.remove_root(r).unwrap();
            if case=="collected" {h.collect().unwrap();assert!(!h.is_live(o));}
            let mut c=a.share();write(&mut h,&mut c,0,20);print!("{}:{}",read(&h,&a,0),read(&h,&c,0));h.remove_root(keep).unwrap();
        },
        _=>panic!("case"),
    }
}
fn bench(seg:bool,case:&str,n:usize){
    let mut h=Heap::new(128,8,65536);let (a,id,r)=make(&mut h,seg,257);
    if case=="collapse" {h.remove_root(r).unwrap();} else {assert_eq!(case,"preserve");}
    let start=Instant::now();
    for i in 0..n {
        let mut b=black_box(&a).share();write(&mut h,&mut b,256,i as i64);let _=black_box(b);
    }
    let elapsed=start.elapsed().as_nanos();assert_eq!(h.tracked_table_element_links(id).unwrap(),1);assert_eq!(read(&h,&a,0),10);
    println!("{elapsed}");
}
fn main(){let args:Vec<String>=std::env::args().collect();assert!(args.len()>=4);let seg=match args[2].as_str(){"contiguous"=>false,"segmented"=>true,_=>panic!("mode")};match args[1].as_str(){"semantic"=>{assert_eq!(args.len(),4);semantic(seg,&args[3]);},"bench"=>{assert_eq!(args.len(),5);let n:usize=args[4].parse().unwrap();assert!((1..=16384).contains(&n));bench(seg,&args[3],n);},_=>panic!("operation")}}
