use image::Pixel;

use super::{rebuild, Buffer};

/// Maps every channel through the piecewise-linear curve joining `points`
/// (`(input, output)`, inputs increasing), like `numpy.interp`.
pub fn curve<P: Pixel<Subpixel = u8>>(img: &Buffer<P>, points: &[(u8, u8)]) -> Buffer<P> {
    let table: [u8; 256] = std::array::from_fn(|v| level(v as u8, points));
    rebuild(img, img.iter().map(|&v| table[usize::from(v)]).collect())
}

fn level(v: u8, points: &[(u8, u8)]) -> u8 {
    let next = points.partition_point(|&(x, _)| x <= v);
    if next == 0 {
        return points.first().map_or(v, |p| p.1);
    }
    let (x0, y0) = points[next - 1];
    let Some(&(x1, y1)) = points.get(next) else {
        return y0;
    };
    let slope = (f64::from(y1) - f64::from(y0)) / f64::from(x1 - x0);
    // Python's round() sends halves to the even neighbour.
    (slope * f64::from(v - x0) + f64::from(y0)).round_ties_even() as u8
}
