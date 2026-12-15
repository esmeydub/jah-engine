//! Bounded inter-block ownership analysis for single-definition array/byte
//! temporaries. A definition kills the preceding dynamic value on backedges.
use super::{accesses, filled, target, terminator, Access, CompileError, I, err, kind};

const MAX_CANDIDATES: usize = 128;
const MAX_WORK: usize = 4_000_000;
#[derive(Clone, Copy, Default)]
struct Candidate {
    pinned: bool,
    def: Option<usize>,
    kind: u8,
    block: Option<usize>,
    crosses: bool,
}
fn successors(code: &[I], pc: usize) -> [Option<usize>;2] {
    let next=(pc+1<code.len()).then_some(pc+1);
    match &code[pc] {
        I::Jump{target}=>[Some(*target),None],
        I::JumpIfFalse{target,..}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>[next,Some(*target)],
        I::Return{..}|I::UnhandledMatch|I::MatchFailure{..}|I::StaticConstructorFault{..}|I::StaticCallArityFault=>[None,None],
        _=>[next,None],
    }
}
// Plans are ordered by original instruction then edge then slot.
// 0 = after instruction / fallthrough, 1 = taken conditional edge.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cleanup { pc:usize, edge:u8, slot:usize }

pub(super) fn lower(code:&mut Vec<I>, count:usize, variables:&[(&[u8],usize)], remaining:usize, pos:usize, sites:&mut [super::Site])->Result<usize,CompileError>{
    if !code.iter().any(|i|kind(i)!=0){return Ok(0);}
    let n=code.len();
    let mut leaders=filled(n,false,pos)?;
    for (pc,i) in code.iter().enumerate(){
        if let Some(t)=target(i){*leaders.get_mut(t).ok_or_else(||err(pos,"global temporary invalid target"))?=true;}
        if terminator(i)&&pc+1<n{leaders[pc+1]=true;}
    }
    let mut candidates=filled(count,Candidate::default(),pos)?;
    for (_,s) in variables{candidates[*s].pinned=true;}
    let mut block=0;
    let mut operands=0usize;
    for (pc,i) in code.iter().enumerate(){
        if leaders[pc]{block=pc;}
        accesses(i,|s,a|{
            operands=operands.saturating_add(1);
            let c=&mut candidates[s];
            if c.block.is_some_and(|b|b!=block){c.crosses=true;}
            c.block=Some(block);
            match a{
                Access::Pin=>c.pinned=true,
                Access::Read=>{},
                Access::Define(k)=>{if c.def.is_some(){c.pinned=true;}c.def=Some(pc);c.kind=k;},
            }
        });
        // A preceding local Move already consumed its source. Treat as pinned.
        if let I::MoveTemporary{src,..}=i{candidates[*src].pinned=true;}
    }
    let eligible=candidates.iter().filter(|c|!c.pinned&&c.crosses&&c.kind!=0&&c.def.is_some()).count();
    if eligible==0{return Ok(0);}
    // Bound repeated graph traversals and operand scans. Declining optimization
    // is valid; never truncate a liveness proof or a cleanup plan.
    let work=n.saturating_mul(16).saturating_add(operands.saturating_mul(2));
    if eligible>MAX_CANDIDATES||work.saturating_mul(eligible)>MAX_WORK{return Ok(0);}
    // Predecessor adjacency, at most two edges per instruction. No recursive DFS.
    let mut heads=filled(n,None::<usize>,pos)?;
    let mut edges=Vec::<(usize,Option<usize>)>::new();
    edges.try_reserve_exact(n.checked_mul(2).ok_or_else(||err(pos,"global temporary edges"))?).map_err(|_|err(pos,"global temporary edge reservation"))?;
    for pc in 0..n{
        for to in successors(code,pc).into_iter().flatten(){
            let h=heads.get_mut(to).ok_or_else(||err(pos,"global temporary edge target"))?;
            edges.push((pc,*h));*h=Some(edges.len()-1);
        }
    }
    let mut without=filled(n,false,pos)?;
    let mut live=filled(n,false,pos)?;
    let mut reads=filled(n,false,pos)?;
    let mut todo=Vec::new();todo.try_reserve_exact(n).map_err(|_|err(pos,"global temporary queue reservation"))?;
    let mut moves=filled(n,None::<(usize,usize)>,pos)?;
    let mut cleanups=Vec::<Cleanup>::new();
    // At most remaining extra instructions can be admitted. If the plan grows
    // beyond that, omit *all* global cleanup, retaining the proven Moves.
    let mut cleanups_fit=true;
    for (slot,c) in candidates.iter().enumerate(){
        if c.pinned||!c.crosses||c.kind==0{continue;}
        let Some(def)=c.def else{continue;};
        without.fill(false);live.fill(false);reads.fill(false);todo.clear();
        // A read must be dominated by its single static definition. Search
        // reachable instructions with the definition removed from the graph.
        if def!=0{without[0]=true;todo.push(0);}
        while let Some(pc)=todo.pop(){
            for to in successors(code,pc).into_iter().flatten(){
                if to!=def&&!without[to]{without[to]=true;todo.push(to);}
            }
        }
        for (pc,i) in code.iter().enumerate(){
            accesses(i,|s,a|{if s==slot&&matches!(a,Access::Read){reads[pc]=true;}});
        }
        // A read at the definition would consume a prior dynamic value.
        if reads[def]||reads.iter().zip(&without).any(|(r,b)|*r&&*b){continue;}
        // Sparse backwards reachability from each read, stopping at def.
        // This is the least fixed point of live_in=use|(live_out-def).
        for (pc,r) in reads.iter().enumerate(){if *r{live[pc]=true;todo.push(pc);}}
        while let Some(pc)=todo.pop(){
            let mut e=heads[pc];
            while let Some(index)=e{
                let (pred,next)=edges[index];e=next;
                if pred!=def&&!live[pred]{live[pred]=true;todo.push(pred);}
            }
        }
        for (pc,i) in code.iter().enumerate(){
            let succ=successors(code,pc);
            let last=reads[pc]&&!succ.into_iter().flatten().any(|to|live[to]);
            if last{
                if let I::Copy{dst,src}=i{
                    if *src==slot&&dst!=src{moves[pc]=Some((*dst,*src));continue;}
                }
            }
            if c.kind!=1||!cleanups_fit{continue;}
            let mut add=|edge:u8|->Result<(),CompileError>{
                if !cleanups_fit||cleanups.len()>=remaining{cleanups_fit=false;cleanups.clear();return Ok(());}
                cleanups.try_reserve(1).map_err(|_|err(pos,"global temporary cleanup reservation"))?;
                cleanups.push(Cleanup{pc,edge,slot});Ok(())
            };
            // On a branch, release only along an edge that cannot read the
            // value before a fresh definition. Never clear an undominated slot.
            if matches!(i,I::JumpIfFalse{..})&&live[pc]&&!without[pc]{
                if let Some(to)=succ[0]{if to!=def&&!live[to]{add(0)?;}}
                // If the first add exhausted the budget, the plan will be dropped.
                if let Some(to)=succ[1]{if to!=def&&!live[to]{add(1)?;}}
            }else if last&&!terminator(i)&&!matches!(i,I::Call{..}|I::MoveTemporary{..}){
                add(0)?;
            }
        }
    }
    for (pc,m) in moves.into_iter().enumerate(){if let Some((dst,src))=m{code[pc]=I::MoveTemporary{dst,src};}}
    if !cleanups_fit||cleanups.is_empty(){return Ok(0);}
    cleanups.sort_unstable();cleanups.dedup();
    let trampolines=cleanups.iter().enumerate().filter(|(i,c)|c.edge==1&&(*i==0||cleanups[*i-1].pc!=c.pc||cleanups[*i-1].edge!=1)).count();
    let extra=cleanups.len().checked_add(trampolines).ok_or_else(||err(pos,"global temporary instruction count"))?;
    if extra>remaining{return Ok(0);}
    // Appended taken-edge trampolines must not be reachable by fallthrough.
    if trampolines!=0&&!matches!(code.last(),Some(I::Return{..}|I::UnhandledMatch|I::MatchFailure{..}|I::Jump{..})){return Ok(0);}
    let mut map=filled(n,0usize,pos)?;
    let mut taken=filled(n,None::<usize>,pos)?;
    let mut expanded=Vec::new();expanded.try_reserve_exact(n.checked_add(extra).ok_or_else(||err(pos,"global temporary instruction count"))?).map_err(|_|err(pos,"global temporary code reservation"))?;
    let mut plan=cleanups.iter().filter(|c|c.edge==0).peekable();
    for (pc,i) in std::mem::take(code).into_iter().enumerate(){
        map[pc]=expanded.len();expanded.push(i);
        while plan.peek().is_some_and(|c|c.pc==pc){
            let c=plan.next().ok_or_else(||err(pos,"global temporary fallthrough plan"))?;
            expanded.push(I::Clear{slot:c.slot});
        }
    }
    let mut plan=cleanups.iter().filter(|c|c.edge==1).peekable();
    while let Some(c)=plan.next(){
        let pc=c.pc;
        let I::JumpIfFalse{target,..}=&expanded[map[pc]] else{return Err(err(pos,"global temporary taken plan"));};
        let destination=map[*target];taken[pc]=Some(expanded.len());
        expanded.push(I::Clear{slot:c.slot});
        while plan.peek().is_some_and(|c|c.pc==pc){
            let c=plan.next().ok_or_else(||err(pos,"global temporary taken cleanup"))?;
            expanded.push(I::Clear{slot:c.slot});
        }
        expanded.push(I::Jump{target:destination});
    }
    for pc in 0..n{
        match &mut expanded[map[pc]]{
            I::Jump{target}|I::ForeachNext{end:target,..}|I::ForeachRefNext{end:target,..}|I::ForeachValueNext{end:target,..}=>*target=map[*target],
            I::JumpIfFalse{target,..}=>*target=taken[pc].unwrap_or(map[*target]),
            _=>{},
        }
    }
    for site in sites { site.pc = map[site.pc]; }
    *code=expanded;Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    #[test]
    fn crossing_jump_moves_at_last_read(){
        let mut code=vec![I::ArrayNew{dst:0},I::Jump{target:2},I::Copy{dst:1,src:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[2],I::MoveTemporary{dst:1,src:0}));
    }
    #[test]
    fn branch_specific_cleanup_does_not_affect_other_predecessor(){
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Bool(false)},I::JumpIfFalse{src:1,target:5},I::Copy{dst:2,src:0},I::Jump{target:6},I::Const{dst:2,value:Value::Int(9)},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),2);
        assert!(matches!(&code[2],I::JumpIfFalse{target:7,..}));
        assert!(matches!(&code[3],I::MoveTemporary{..}));
        assert!(matches!(&code[4],I::Jump{target:6}));
        assert!(matches!(&code[7],I::Clear{slot:0}));
        assert!(matches!(&code[8],I::Jump{target:5}));
    }
    #[test]
    fn fallthrough_cleanup_preserves_branch_target(){
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Bool(false)},I::JumpIfFalse{src:1,target:4},I::Jump{target:6},I::Copy{dst:2,src:0},I::Return{src:2},I::Return{src:1}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),1);
        assert!(matches!(&code[2],I::JumpIfFalse{target:5,..}));
        assert!(matches!(&code[3],I::Clear{slot:0}));
        assert!(matches!(&code[4],I::Jump{target:7}));
        assert!(matches!(&code[5],I::MoveTemporary{..}));
    }
    #[test]
    fn loop_carried_value_cannot_move_inside_loop(){
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Bool(false)},I::Copy{dst:2,src:0},I::JumpIfFalse{src:1,target:5},I::Jump{target:2},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),2);
        assert!(matches!(&code[2],I::Copy{..}));
        assert!(matches!(&code[6],I::Clear{slot:0}));
        assert!(matches!(&code[7],I::Jump{target:5}));
    }
    #[test]
    fn loop_redefinition_kills_previous_value(){
        let mut code=vec![I::Const{dst:1,value:Value::Bool(false)},I::ArrayNew{dst:0},I::Jump{target:3},I::Copy{dst:2,src:0},I::JumpIfFalse{src:1,target:6},I::Jump{target:1},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[3],I::MoveTemporary{..}));
    }
    #[test]
    fn bypassed_definition_is_not_consumed(){
        let mut code=vec![I::Const{dst:1,value:Value::Bool(false)},I::JumpIfFalse{src:1,target:3},I::ArrayNew{dst:0},I::Copy{dst:2,src:0},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[3],I::Copy{..}));
    }
    #[test]
    fn budget_preserves_moves_without_partial_cleanup(){
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Bool(false)},I::JumpIfFalse{src:1,target:5},I::Copy{dst:2,src:0},I::Jump{target:6},I::Const{dst:2,value:Value::Int(9)},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],1,0,&mut []).unwrap(),0);
        assert!(matches!(&code[3],I::MoveTemporary{..}));assert_eq!(code.len(),7);
    }
    #[test]
    fn alias_and_named_slots_stay_pinned(){
        let mut code=vec![I::ArrayNew{dst:0},I::BindAlias{dst:2,src:0},I::Jump{target:3},I::Copy{dst:1,src:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),0);assert!(matches!(&code[3],I::Copy{..}));
        let mut code=vec![I::ArrayNew{dst:0},I::Jump{target:2},I::Copy{dst:1,src:0},I::Return{src:1}];
        assert_eq!(lower(&mut code,2,&[(b"a",0)],16,0,&mut []).unwrap(),0);assert!(matches!(&code[2],I::Copy{..}));
    }
    #[test]
    fn conditional_copies_each_consume_only_their_path(){
        let mut code=vec![I::ArrayNew{dst:0},I::Const{dst:1,value:Value::Bool(false)},I::JumpIfFalse{src:1,target:5},I::Copy{dst:2,src:0},I::Jump{target:6},I::Copy{dst:2,src:0},I::Return{src:2}];
        assert_eq!(lower(&mut code,3,&[],16,0,&mut []).unwrap(),0);
        assert!(matches!(&code[3],I::MoveTemporary{..}));assert!(matches!(&code[5],I::MoveTemporary{..}));
    }
    #[test]
    fn over_candidate_budget_keeps_original_code(){
        let mut code=Vec::new();let count=MAX_CANDIDATES+1;
        for dst in 0..count{code.push(I::ArrayNew{dst});}
        code.push(I::Jump{target:count+1});
        for src in 0..count{code.push(I::Copy{dst:count,src});}
        code.push(I::Return{src:count});
        assert_eq!(lower(&mut code,count+1,&[],1024,0,&mut []).unwrap(),0);
        assert!(!code.iter().any(|i|matches!(i,I::MoveTemporary{..}|I::Clear{..})));
    }
}
