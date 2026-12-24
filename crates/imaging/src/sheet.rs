//! Letter sheets from finished photos.

use std::path::{Path, PathBuf};

use photo_editor_core::{layout, FrameSize, LayoutError, Paper, Print};
use thiserror::Error;

use crate::{load, write_sheets, ImageError, Source};

#[derive(Debug)]
pub struct SheetItem {
    pub path: PathBuf,
    pub size: FrameSize,
    pub copies: u32,
    /// Name in the sheet index.
    pub label: String,
}

#[derive(Debug, Error)]
pub enum SheetError {
    #[error(transparent)]
    Load(#[from] ImageError),
    #[error(
        "{}: ratio of {px_width}x{px_height} px does not match {}x{} cm",
        path.display(), size.width_mm / 10.0, size.height_mm / 10.0
    )]
    Ratio {
        path: PathBuf,
        px_width: u32,
        px_height: u32,
        size: FrameSize,
    },
    #[error("{}: does not fit on a letter sheet", path.display())]
    DoesNotFit { path: PathBuf },
}

/// The PDF and how many sheets it has. Each path is read once.
pub fn build_sheet(items: &[SheetItem], paper: &Paper) -> Result<(Vec<u8>, usize), SheetError> {
    let mut paths: Vec<&Path> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut sources: Vec<Source> = Vec::new();
    let mut prints = Vec::new();
    for item in items {
        let id = match paths.iter().position(|p| *p == item.path) {
            Some(id) => id,
            None => {
                sources.push(load(&item.path)?);
                paths.push(&item.path);
                labels.push(item.label.clone());
                paths.len() - 1
            }
        };
        let source = &sources[id];
        if !source.matches(item.size) {
            return Err(SheetError::Ratio {
                path: item.path.clone(),
                px_width: source.width_px,
                px_height: source.height_px,
                size: item.size,
            });
        }
        let print = Print {
            id,
            size: item.size,
            landscape: source.is_landscape(),
        };
        prints.extend((0..item.copies).map(|_| print));
    }

    let pages = layout(&prints, paper).map_err(|LayoutError::DoesNotFit { id }| {
        SheetError::DoesNotFit {
            path: paths[id].to_path_buf(),
        }
    })?;
    Ok((write_sheets(&pages, &sources, &labels, paper), pages.len()))
}
