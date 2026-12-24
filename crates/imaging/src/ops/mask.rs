use image::{GrayImage, Luma, Pixel};
use photo_editor_core::Polygon;

use super::{rebuild, Buffer};

/// `Image.composite(top, bottom, mask)`: `top` where the mask is white.
///
/// # Panics
/// If the three images differ in size.
pub fn composite<P: Pixel<Subpixel = u8>>(
    top: &Buffer<P>,
    bottom: &Buffer<P>,
    mask: &GrayImage,
) -> Buffer<P> {
    assert!(
        top.dimensions() == bottom.dimensions() && top.dimensions() == mask.dimensions(),
        "composite needs images of one size"
    );
    let channels = usize::from(P::CHANNEL_COUNT);
    let data = top
        .iter()
        .zip(bottom.iter())
        .enumerate()
        .map(|(i, (&t, &b))| {
            let weight = u32::from(mask.as_raw()[i / channels]);
            let sum = u32::from(t) * weight + u32::from(b) * (255 - weight) + 128;
            ((sum + (sum >> 8)) >> 8) as u8
        });
    rebuild(top, data.collect())
}

/// `ImageDraw.polygon(points, fill=255)` for each polygon on one black layer:
/// white inside and on the boundary, black elsewhere.
pub fn polygons_mask((width, height): (u32, u32), polygons: &[Polygon]) -> GrayImage {
    let mut mask = GrayImage::new(width, height);
    for Polygon(points) in polygons {
        let edges: Vec<_> = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(&a, &b)| (a, b))
            .collect();
        let bottom = points.iter().map(|p| p.1).max().unwrap_or(0);
        for y in 0..height {
            fill_row(&mut mask, y, bottom, &edges);
        }
    }
    mask
}

type Point = (i32, i32);

/// Even-odd fill of one row, plus the flat edges lying on it, as in Pillow's
/// scanline fill.
fn fill_row(mask: &mut GrayImage, y: u32, bottom: i32, edges: &[(Point, Point)]) {
    let row = i64::from(y);
    let mut crossings = Vec::new();
    for &((x0, y0), (x1, y1)) in edges {
        let (low, high) = (i64::from(y0.min(y1)), i64::from(y0.max(y1)));
        if low == high {
            if row == low {
                span(mask, y, f64::from(x0.min(x1)), f64::from(x0.max(x1)));
            }
        // each edge owns its upper end; the last row also takes the lower ends
        } else if low <= row && (row < high || (row == high && high == i64::from(bottom))) {
            let slope = (f64::from(x1) - f64::from(x0)) / (f64::from(y1) - f64::from(y0));
            crossings.push(f64::from(x0) + (f64::from(y) - f64::from(y0)) * slope);
        }
    }
    crossings.sort_by(f64::total_cmp);
    for pair in crossings.as_chunks::<2>().0 {
        span(mask, y, pair[0], pair[1]);
    }
}

/// Paints the part of `left..=right` that falls inside the image.
fn span(mask: &mut GrayImage, y: u32, left: f64, right: f64) {
    let width = f64::from(mask.width());
    // ends go to the nearest pixel; a half widens the left end and trims the right
    let from = (left + 0.5).floor().clamp(0.0, width) as u32;
    let to = ((right - 0.5).ceil() + 1.0).clamp(0.0, width) as u32;
    for x in from..to {
        mask.put_pixel(x, y, Luma([255]));
    }
}
