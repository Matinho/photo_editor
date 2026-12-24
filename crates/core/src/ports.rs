//! What the editing pipeline needs from a model, without depending on one.

use thiserror::Error;

/// Borrowed 8-bit RGB pixels, row by row: `data.len() == width * height * 3`.
#[derive(Debug, Clone, Copy)]
pub struct RgbView<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

#[derive(Debug, Error)]
#[error("{0}")]
pub struct PortError(pub String);

pub trait Segmenter {
    /// Returns a people mask at the input resolution, one byte per pixel
    /// (255 is a person).
    fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError>;
}

pub trait Inpainter {
    /// `hole` has one byte per pixel, non-zero where content must be replaced.
    /// Returns the whole image as RGB, at the input resolution.
    fn fill(&mut self, image: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError>;
}
