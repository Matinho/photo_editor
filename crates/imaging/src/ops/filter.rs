use image::{GrayImage, Pixel};

use super::{rebuild, Buffer};

/// Pillow approximates a Gaussian with this many box blurs.
const PASSES: u32 = 3;

/// `ImageFilter.GaussianBlur(radius)`: `radius` is the standard deviation.
pub fn gaussian<P: Pixel<Subpixel = u8>>(img: &Buffer<P>, radius: f32) -> Buffer<P> {
    let radius = box_radius(radius);
    let channels = usize::from(P::CHANNEL_COUNT);
    let (width, height) = (img.width() as usize, img.height() as usize);
    let mut data = img.as_raw().clone();
    if data.is_empty() {
        return rebuild(img, data);
    }
    for _ in 0..PASSES {
        data = box_pass(&data, width, channels, channels, radius);
    }
    let row = width * channels;
    for _ in 0..PASSES {
        data = box_pass(&data, height, row, row, radius);
    }
    rebuild(img, data)
}

/// Box radius whose `PASSES` repetitions match the variance (Pillow's BoxBlur.c).
fn box_radius(sigma: f32) -> f32 {
    let sigma2 = sigma * sigma / PASSES as f32;
    let length = (12.0 * sigma2 + 1.0).sqrt();
    let whole = ((length - 1.0) / 2.0).floor();
    let part = (2.0 * whole + 1.0) * (whole * (whole + 1.0) - 3.0 * sigma2);
    whole + part / (6.0 * (sigma2 - (whole + 1.0) * (whole + 1.0)))
}

/// One box blur in Pillow's 8.24 fixed point over lines of `len` samples spaced
/// `step` apart. A block of `len * step` bytes holds one line per lane.
fn box_pass(src: &[u8], len: usize, step: usize, lanes: usize, radius: f32) -> Vec<u8> {
    let whole = radius as usize;
    let weight = ((1u32 << 24) as f32 / (radius * 2.0 + 1.0)) as u32;
    let edge = ((1u32 << 24) - (whole as u32 * 2 + 1) * weight) / 2;
    let mut out = vec![0; src.len()];
    // rows: blocks are whole rows with one lane per channel; columns: one block
    let starts = (0..src.len())
        .step_by(len * step)
        .flat_map(|block| block..block + lanes);
    for start in starts {
        // samples beyond either end repeat the end sample
        let at = |i: usize| u32::from(src[start + i.min(len - 1) * step]);
        let mut sum: u32 = (0..=whole).map(at).sum::<u32>() + whole as u32 * at(0);
        for x in 0..len {
            let outer = at(x.saturating_sub(whole + 1)) + at(x + whole + 1);
            out[start + x * step] = ((sum * weight + outer * edge + (1 << 23)) >> 24) as u8;
            sum = sum + at(x + whole + 1) - at(x.saturating_sub(whole));
        }
    }
    out
}

/// `ImageFilter.UnsharpMask(radius, percent, threshold)`.
pub fn unsharp<P: Pixel<Subpixel = u8>>(
    img: &Buffer<P>,
    radius: f32,
    percent: i32,
    threshold: i32,
) -> Buffer<P> {
    let blurred = gaussian(img, radius);
    let sharpen = |(&v, &soft): (&u8, &u8)| {
        let diff = i32::from(v) - i32::from(soft);
        if diff.abs() > threshold {
            (i32::from(v) + diff * percent / 100).clamp(0, 255) as u8
        } else {
            v
        }
    };
    rebuild(img, img.iter().zip(blurred.iter()).map(sharpen).collect())
}

/// `ImageFilter.MaxFilter(size)`; `size` is the odd side of the square window.
pub fn max_filter(mask: &GrayImage, size: u32) -> GrayImage {
    rank(mask, size, u8::max)
}

/// `ImageFilter.MinFilter(size)`; `size` is the odd side of the square window.
pub fn min_filter(mask: &GrayImage, size: u32) -> GrayImage {
    rank(mask, size, u8::min)
}

/// Extreme of a square window, one axis at a time; edges are replicated.
fn rank(mask: &GrayImage, size: u32, pick: fn(u8, u8) -> u8) -> GrayImage {
    assert!(size % 2 == 1, "filter size must be odd");
    let half = size / 2;
    let along = |img: &GrayImage, dx: u32, dy: u32| {
        GrayImage::from_fn(img.width(), img.height(), |x, y| {
            let at = |i: u32| {
                let shift =
                    |v: u32, d: u32, len: u32| (v + i * d).saturating_sub(half * d).min(len - 1);
                img.get_pixel(shift(x, dx, img.width()), shift(y, dy, img.height()))[0]
            };
            image::Luma([(1..size).map(at).fold(at(0), pick)])
        })
    };
    along(&along(mask, 1, 0), 0, 1)
}
