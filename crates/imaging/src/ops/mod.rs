//! Pixel operations that reproduce the Pillow calls of the prototype.
//! Every function returns a new image.

mod curve;
mod filter;
mod mask;

pub use curve::curve;
pub use filter::{gaussian, max_filter, min_filter, unsharp};
pub use mask::{composite, polygons_mask};

use image::{ImageBuffer, Pixel};

/// An 8-bit image of any channel count (`RgbImage`, `GrayImage`).
type Buffer<P> = ImageBuffer<P, Vec<u8>>;

fn rebuild<P: Pixel<Subpixel = u8>>(like: &Buffer<P>, data: Vec<u8>) -> Buffer<P> {
    ImageBuffer::from_raw(like.width(), like.height(), data).expect("same dimensions")
}
