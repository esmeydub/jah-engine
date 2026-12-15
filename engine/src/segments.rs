//! Explicit packed-array storage with copy-on-write at block granularity.
use crate::{DataError, Value};
use std::rc::Rc;

const BLOCK: usize = 256;
#[derive(Debug)]
pub(crate) struct Segments { blocks: Vec<Rc<Vec<Value>>>, len: usize }
impl Segments {
    pub(crate) fn new() -> Self { Self { blocks: Vec::new(), len: 0 } }
    pub(crate) fn len(&self) -> usize { self.len }
    pub(crate) fn get(&self, i: usize) -> Option<&Value> {
        self.blocks.get(i / BLOCK)?.get(i % BLOCK)
    }
    // A directory may be exclusive while one of its blocks is shared.
    // Do not detach or allocate on this path.
    pub(crate) fn get_exclusive_mut(&mut self, i: usize) -> Option<&mut Value> {
        if i >= self.len { return None; }
        Rc::get_mut(self.blocks.get_mut(i / BLOCK)?)?.get_mut(i % BLOCK)
    }
    pub(crate) fn share_directory(&self) -> Result<Self, DataError> {
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(self.blocks.len()).map_err(|_| DataError::AllocationFailed)?;
        blocks.extend(self.blocks.iter().map(Rc::clone));
        Ok(Self { blocks, len: self.len })
    }
    fn exclusive_block(block: &mut Rc<Vec<Value>>) -> Result<&mut Vec<Value>, DataError> {
        if Rc::get_mut(block).is_none() {
            let mut v = Vec::new();
            v.try_reserve_exact(BLOCK).map_err(|_| DataError::AllocationFailed)?;
            v.extend(block.iter().map(Value::share));
            *block = Rc::new(v);
        }
        Ok(Rc::get_mut(block).expect("exclusive block"))
    }
    pub(crate) fn replace(&mut self, i: usize, value: Value) -> Result<Option<Value>, (DataError, Value)> {
        if i >= self.len { return Err((DataError::OutOfBounds, value)); }
        let block = match Self::exclusive_block(&mut self.blocks[i / BLOCK]) { Ok(b) => b, Err(e) => return Err((e,value)) };
        Ok(Some(std::mem::replace(&mut block[i % BLOCK],value)))
    }
    pub(crate) fn push(&mut self, value: Value, limit: usize) -> Result<(), (DataError, Value)> {
        if self.len >= limit { return Err((DataError::LimitExceeded,value)); }
        if self.len % BLOCK == 0 {
            if self.blocks.try_reserve(1).is_err() { return Err((DataError::AllocationFailed,value)); }
            let mut v = Vec::new();
            if v.try_reserve_exact(BLOCK.min(limit-self.len)).is_err() { return Err((DataError::AllocationFailed,value)); }
            v.push(value); self.blocks.push(Rc::new(v));
        } else {
            let block = match Self::exclusive_block(self.blocks.last_mut().expect("nonempty directory")) { Ok(b) => b, Err(e) => return Err((e,value)) };
            if block.try_reserve(1).is_err() { return Err((DataError::AllocationFailed,value)); }
            block.push(value);
        }
        self.len += 1;
        Ok(())
    }
    pub(crate) fn pop(&mut self) -> Result<Option<Value>, DataError> {
        if self.len == 0 { return Ok(None); }
        let b = self.blocks.last_mut().expect("nonempty directory");
        let value = if b.len() == 1 { let v = b[0].share(); let _ = self.blocks.pop(); v }
                    else { Self::exclusive_block(b)?.pop().expect("nonempty block") };
        self.len -= 1;
        Ok(Some(value))
    }
    pub(crate) fn shared_blocks(&self, other: &Self) -> usize {
        self.blocks.iter().zip(&other.blocks).filter(|(a,b)| Rc::ptr_eq(a,b)).count()
    }
    pub(crate) fn block_count(&self) -> usize { self.blocks.len() }
}
