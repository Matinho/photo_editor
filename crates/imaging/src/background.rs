//! What goes around the people: background blur and whole-photo padding.

use image::imageops::{self, FilterType};
use image::{GrayImage, RgbImage};

use crate::{composite, gaussian, max_filter};

/// Coverage under which the near blur has too little background to go by.
const MIN_WEIGHT: f32 = 0.05;

/// Blurs using background pixels only, so people leave no halo.
///
/// # Panics
/// If `image` and `mask` differ in size.
pub fn blur_background(image: &RgbImage, mask: &GrayImage, radius: u32) -> RgbImage {
    assert_eq!(
        image.dimensions(),
        mask.dimensions(),
        "mask of another size"
    );
    let mut keep = max_filter(mask, 9);
    imageops::invert(&mut keep);
    let background = composite(image, &RgbImage::new(image.width(), image.height()), &keep);

    // colour over coverage: what was blacked out does not darken its surroundings
    let normalised = |r: u32| {
        let colour = gaussian(&background, r as f32);
        let weight = gaussian(&keep, r as f32);
        let data = colour.iter().enumerate().map(|(i, &v)| {
            let w = f32::from(weight.as_raw()[i / 3]) / 255.0;
            (f32::from(v) / w.max(0.01)).clamp(0.0, 255.0) as u8
        });
        (data.collect::<Vec<u8>>(), weight)
    };

    let (near, weight) = normalised(radius);
    let (far, _) = normalised(radius * 3);
    let data = near.iter().zip(&far).enumerate().map(|(i, (&n, &f))| {
        if f32::from(weight.as_raw()[i / 3]) / 255.0 > MIN_WEIGHT {
            n
        } else {
            f
        }
    });
    let filled =
        RgbImage::from_raw(image.width(), image.height(), data.collect()).expect("same dimensions");
    composite(image, &filled, mask)
}

/// The entire photo in `size`; the leftover strips mirror its edges.
pub fn fit_whole(image: &RgbImage, size: (u32, u32)) -> RgbImage {
    let (width, height) = contain(image.dimensions(), size);
    // shortcut: `image`'s Lanczos3, close to Pillow's but not bit-exact
    let photo = imageops::resize(image, width, height, FilterType::Lanczos3);
    let (left, top) = ((size.0 - width) / 2, (size.1 - height) / 2);
    RgbImage::from_fn(size.0, size.1, |x, y| {
        *photo.get_pixel(mirror(x, left, width), mirror(y, top, height))
    })
}

/// `ImageOps.contain`: the largest size of the same proportion within `size`.
fn contain((width, height): (u32, u32), size: (u32, u32)) -> (u32, u32) {
    let ratio = f64::from(width) / f64::from(height);
    let target = f64::from(size.0) / f64::from(size.1);
    let scaled = |v: f64, max: u32| (v.round_ties_even() as u32).clamp(1, max);
    if ratio > target {
        (size.0, scaled(f64::from(size.0) / ratio, size.1))
    } else if ratio < target {
        (scaled(f64::from(size.1) * ratio, size.0), size.1)
    } else {
        size
    }
}

/// Source index of position `i` when `len` samples start at `pad` and repeat
/// mirrored, edge included (`numpy.pad` "symmetric").
fn mirror(i: u32, pad: u32, len: u32) -> u32 {
    let period = 2 * i64::from(len);
    let at = (i64::from(i) - i64::from(pad)).rem_euclid(period);
    at.min(period - 1 - at) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, Rgb};

    fn noise(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let v = (x * 7919 + y * 104_729 + x * y * 31) % 251;
            Rgb([v as u8, (v * 3 % 256) as u8, (255 - v) as u8])
        })
    }

    #[test]
    fn blur_keeps_people_pixels_and_changes_the_background() {
        let image = noise(200, 150);
        let mask = GrayImage::from_fn(200, 150, |x, y| {
            Luma([if (50..150).contains(&x) && y >= 40 {
                255
            } else {
                0
            }])
        });
        let result = blur_background(&image, &mask, 8);
        assert_eq!(result.get_pixel(100, 100), image.get_pixel(100, 100));
        let changed = (0..30).any(|x| result.get_pixel(x, 0) != image.get_pixel(x, 0));
        assert!(changed);
    }

    #[test]
    fn background_next_to_people_takes_no_colour_from_them() {
        let person = |x: u32| (40..60).contains(&x);
        let image = RgbImage::from_fn(100, 40, |x, _| {
            Rgb(if person(x) { [255, 0, 0] } else { [0, 0, 200] })
        });
        let mask = GrayImage::from_fn(100, 40, |x, _| Luma([if person(x) { 255 } else { 0 }]));
        let result = blur_background(&image, &mask, 4);
        for x in (0..100).filter(|&x| !person(x)) {
            let [r, _, b] = result.get_pixel(x, 20).0;
            assert!(r == 0 && b >= 198, "x={x} r={r} b={b}");
        }
    }

    #[test]
    fn whole_photo_keeps_its_left_edge() {
        let photo = RgbImage::from_fn(300, 400, |x, _| {
            Rgb(if x < 10 { [255, 0, 0] } else { [255, 255, 255] })
        });
        let result = fit_whole(&photo, (1181, 1772));
        assert_eq!(result.dimensions(), (1181, 1772));
        let [r, g, _] = result.get_pixel(3, 886).0;
        assert!(r > 200 && g < 60);
    }

    #[test]
    fn strips_mirror_the_edges_even_when_wider_than_the_photo() {
        let photo = RgbImage::from_fn(2, 4, |x, _| Rgb([x as u8 * 100; 3]));
        let result = fit_whole(&photo, (10, 4));
        let row: Vec<u8> = (0..10).map(|x| result.get_pixel(x, 0)[0]).collect();
        assert_eq!(row, [0, 100, 100, 0, 0, 100, 100, 0, 0, 100]);
    }
}
