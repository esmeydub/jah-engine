//! Logical table ownership during COW and raw slot replacement.
use super::{ArrayKey, Storage};
use crate::{lifecycle::TableElementLink, DataError, Value};
use std::collections::HashMap;

impl Storage {
    pub(super) fn copy_links(
        &self,
    ) -> Result<Option<Box<HashMap<ArrayKey, TableElementLink>>>, DataError> {
        let Some(links) = &self.links else {
            return Ok(None);
        };
        let mut copy = HashMap::new();
        copy.try_reserve(links.len())
            .map_err(|_| DataError::AllocationFailed)?;
        for (key, link) in links.iter() {
            let _ = copy.insert(key.clone(), link.try_duplicate()?);
        }
        Ok(Some(Box::new(copy)))
    }
    pub(super) fn forget_link(&mut self, key: &ArrayKey) {
        if let Some(links) = &mut self.links {
            let _ = links.remove(key);
            if links.is_empty() {
                self.links = None;
            }
        }
    }
    pub(super) fn set_linked(
        &mut self,
        key: ArrayKey,
        link: TableElementLink,
    ) -> Result<Option<Value>, DataError> {
        // Keep the existing ledger alive until set succeeds. There is no
        // fallible reservation between committing the slot and its token.
        let mut links = self.links.take().unwrap_or_default();
        if links.len() == links.capacity()
            && !links.contains_key(&key)
            && links.try_reserve(1).is_err()
        {
            if !links.is_empty() {
                self.links = Some(links);
            }
            return Err(DataError::AllocationFailed);
        }
        let result = self.set::<false>(key.clone(), Value::Reference(link.id()));
        match result {
            Ok(old) => {
                let _ = links.insert(key, link);
                self.links = Some(links);
                Ok(old)
            }
            Err((error, _)) => {
                if !links.is_empty() {
                    self.links = Some(links);
                }
                Err(error)
            }
        }
    }
}
