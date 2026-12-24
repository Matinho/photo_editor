//! Where photos live: uploads and results by id, saved ones by name.

use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("no such photo")]
    NotFound,
    #[error("that name cannot be used")]
    BadName,
    #[error("there is already a photo with that name")]
    Exists,
    #[error("cannot use the photo folder: {0}")]
    Io(#[from] std::io::Error),
}

pub trait PhotoStore: Send + Sync {
    /// Keeps a working file and returns the id that finds it again.
    fn add(&self, bytes: &[u8], kind: Kind) -> Result<String, StoreError>;
    fn path(&self, id: &str) -> Result<PathBuf, StoreError>;
    /// Copies a working file to the saved photos; never replaces one.
    fn save(&self, id: &str, name: &str) -> Result<(), StoreError>;
    fn saved(&self) -> Result<Vec<String>, StoreError>;
    fn saved_path(&self, name: &str) -> Result<PathBuf, StoreError>;
}
