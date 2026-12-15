#![forbid(unsafe_code)]
//! Experimental Safe Rust PHP subset engine; full language and lifecycle integration pending.
pub mod data;
pub mod array;
mod segments;
pub mod memory;
pub mod value;

pub use data::{IntegerValues, PackedValues};
pub use array::{ArrayKey, PhpArray};
pub use memory::DataError;
pub use value::{ByteString, Value};

pub mod lifecycle;
pub use lifecycle::{Heap, HeapError, ObjectId, ReferenceId, RootId, Collection, CollectionStep, WeakObjectId};

pub mod execution;
pub mod ini;

pub mod compiler;
