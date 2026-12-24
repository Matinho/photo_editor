//! Photos on disk: `<data>/.work` for uploads and results, `<data>/Listas` for saved ones.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use photo_editor_core::{Kind, PhotoStore, StoreError};

const EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];
const MAX_NAME: usize = 100;

pub struct DiskStore {
    work: PathBuf,
    saved: PathBuf,
    next: AtomicU64,
}

impl DiskStore {
    /// Creates the folders under `data` and drops the working files of earlier runs.
    pub fn open(data: &Path) -> Result<Self, StoreError> {
        let work = data.join(".work");
        let saved = data.join("Listas");
        fs::create_dir_all(&work)?;
        fs::create_dir_all(&saved)?;
        for entry in fs::read_dir(&work)? {
            let entry = entry?;
            // the data folder may be the user's own: touch only what `add` makes
            if entry.file_type()?.is_file() && entry.file_name().to_str().is_some_and(is_work_file)
            {
                // Best effort: a locked leftover must not keep the app from starting.
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(Self {
            work,
            saved,
            next: AtomicU64::new(0),
        })
    }

    fn found(&self, name: &str) -> Option<PathBuf> {
        EXTENSIONS
            .iter()
            .map(|extension| self.saved.join(format!("{name}.{extension}")))
            .find(|path| path.symlink_metadata().is_ok())
    }
}

impl PhotoStore for DiskStore {
    fn add(&self, bytes: &[u8], kind: Kind) -> Result<String, StoreError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let id = format!("{nanos:x}-{:x}", self.next.fetch_add(1, Ordering::Relaxed));
        let extension = match kind {
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
        };
        write_new(&self.work.join(format!("{id}.{extension}")), bytes)?;
        Ok(id)
    }

    fn path(&self, id: &str) -> Result<PathBuf, StoreError> {
        // ids come from the client: nothing but what `add` makes reaches the disk
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return Err(StoreError::NotFound);
        }
        ["jpg", "png"]
            .iter()
            .map(|extension| self.work.join(format!("{id}.{extension}")))
            .find(|path| path.is_file())
            .ok_or(StoreError::NotFound)
    }

    fn save(&self, id: &str, name: &str) -> Result<(), StoreError> {
        check(name)?;
        let source = self.path(id)?;
        if self.found(name).is_some() {
            return Err(StoreError::Exists);
        }
        let extension = source.extension().unwrap_or_default().to_string_lossy();
        let target = self.saved.join(format!("{name}.{extension}"));
        write_new(&target, &fs::read(&source)?).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => StoreError::Exists,
            _ => StoreError::Io(e),
        })
    }

    fn saved(&self) -> Result<Vec<String>, StoreError> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.saved)? {
            let path = entry?.path();
            let photo = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
            let name = path.file_stem().and_then(|s| s.to_str());
            if let Some(name) = name.filter(|n| photo && !n.ends_with("-mascara")) {
                names.push(name.to_owned());
            }
        }
        names.sort();
        names.dedup();
        Ok(names)
    }

    fn saved_path(&self, name: &str) -> Result<PathBuf, StoreError> {
        check(name)?;
        self.found(name).ok_or(StoreError::NotFound)
    }
}

/// `<hex>-<hex>.jpg|png`
fn is_work_file(name: &str) -> bool {
    let hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    name.rsplit_once('.').is_some_and(|(id, extension)| {
        matches!(extension, "jpg" | "png")
            && id.split_once('-').is_some_and(|(a, b)| hex(a) && hex(b))
    })
}

/// A plain file name, also valid on the Windows folder the volume may come from.
fn check(name: &str) -> Result<(), StoreError> {
    let forbidden = |c: char| c.is_control() || "\\/:*?\"<>|".contains(c);
    let fine = !name.trim().is_empty()
        && name.chars().count() <= MAX_NAME
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains(forbidden);
    fine.then_some(()).ok_or(StoreError::BadName)
}

/// Creates `path`, never replacing a file, and leaves nothing behind on failure.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes).inspect_err(|_| {
        // Best effort: the write error is the one worth reporting.
        let _ = fs::remove_file(path);
    })
}
