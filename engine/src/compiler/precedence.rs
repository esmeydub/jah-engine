//! Binding powers for the supported PHP expression grammar.
use super::{K,Op};
pub(super) const ASSIGN:u8=4;
pub(super) const WORD_XOR:u8=2;
pub(super) const TERNARY:u8=5;
pub(super) const SHORT_TERNARY:u8=255; // marker, never a binding power
pub(super) const COALESCE:u8=6;
pub(super) const EQUALITY:u8=12;
pub(super) const RELATIONAL:u8=20;
pub(super) const INSTANCE_OF: u8 = 65;
pub(super) fn logical(k:K<'_>)->u8{match k{K::WordOr=>1,K::WordAnd=>3,K::Or=>7,K::And=>8,_=>0}}
pub(super) fn binary(k:K<'_>)->Option<(Op,u8)>{Some(match k {K::Pow=>(Op::Pow,80),K::Mul=>(Op::Mul,50),K::Div=>(Op::Div,50),K::Mod=>(Op::Mod,50),K::Add=>(Op::Add,40),K::Sub=>(Op::Sub,40),K::ShiftLeft=>(Op::ShiftLeft,35),K::ShiftRight=>(Op::ShiftRight,35),K::Dot=>(Op::Concat,30),K::Less=>(Op::Less,RELATIONAL),K::LessEq=>(Op::LessEq,RELATIONAL),K::Greater=>(Op::Greater,RELATIONAL),K::GreaterEq=>(Op::GreaterEq,RELATIONAL),K::Eq=>(Op::StrictEq,EQUALITY),K::Ne=>(Op::StrictNe,EQUALITY),K::LooseEq=>(Op::LooseEq,EQUALITY),K::LooseNe=>(Op::LooseNe,EQUALITY),K::Spaceship=>(Op::Spaceship,EQUALITY),K::Amp=>(Op::BitAnd,11),K::BitXor=>(Op::BitXor,10),K::BitOr=>(Op::BitOr,9),_=>return None})}
