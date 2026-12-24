//! Who is in the photo: the mask from the model and its clean-up.

use image::{imageops, GrayImage, RgbImage};
use photo_editor_core::{Polygon, PortError, Rect, RgbView, Segmenter};

use crate::polygons_mask;

/// Faintest value that joins a pixel to a blob.
const BLOB_EDGE: u8 = 16;
/// Of the largest blob's area; smaller loose pieces are not people.
const MIN_BLOB: f64 = 0.1;

/// Whole-frame pass plus one pass per box, for people the model took as
/// background.
pub fn people_mask(
    image: &RgbImage,
    boxes: &[Rect],
    segmenter: &mut dyn Segmenter,
) -> Result<GrayImage, PortError> {
    let mut mask = segment(image, segmenter)?;
    for b in boxes {
        let piece = imageops::crop_imm(image, b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0).to_image();
        for (x, y, found) in segment(&piece, segmenter)?.enumerate_pixels() {
            let pixel = mask.get_pixel_mut(b.x0 + x, b.y0 + y);
            pixel[0] = pixel[0].max(found[0]);
        }
    }
    Ok(mask)
}

fn segment(image: &RgbImage, segmenter: &mut dyn Segmenter) -> Result<GrayImage, PortError> {
    let data = segmenter.segment(&view(image))?;
    let expected = image.width() as usize * image.height() as usize;
    if data.len() != expected {
        return Err(wrong_length("segmenter", data.len(), expected));
    }
    Ok(GrayImage::from_raw(image.width(), image.height(), data).expect("length checked"))
}

pub(crate) fn view(image: &RgbImage) -> RgbView<'_> {
    RgbView {
        width: image.width(),
        height: image.height(),
        data: image.as_raw(),
    }
}

pub(crate) fn wrong_length(model: &str, got: usize, expected: usize) -> PortError {
    PortError(format!("{model} returned {got} bytes, expected {expected}"))
}

/// `mask` with everything inside `polygons` turned into background.
pub fn force_background(mask: &GrayImage, polygons: &[Polygon]) -> GrayImage {
    let marked = polygons_mask(mask.dimensions(), polygons);
    let mut result = mask.clone();
    for (pixel, mark) in result.pixels_mut().zip(marked.pixels()) {
        if mark[0] > 0 {
            pixel[0] = 0;
        }
    }
    result
}

/// `mask` without the loose pieces too small to be people.
pub fn drop_loose_blobs(mask: &GrayImage) -> GrayImage {
    let (labels, areas) = label(mask);
    if areas.len() < 2 {
        return mask.clone();
    }
    let smallest = areas.iter().copied().max().unwrap_or(0) as f64 * MIN_BLOB;
    let mut result = mask.clone();
    for (pixel, &label) in result.pixels_mut().zip(&labels) {
        if label == 0 || (areas[label - 1] as f64) < smallest {
            pixel[0] = 0;
        }
    }
    result
}

/// 4-connected components above `BLOB_EDGE`: a label per pixel (0 is none) and
/// the area of each label from 1.
fn label(mask: &GrayImage) -> (Vec<usize>, Vec<usize>) {
    let (width, values) = (mask.width() as usize, mask.as_raw());
    let mut labels = vec![0; values.len()];
    let mut areas = Vec::new();
    let mut pending = Vec::new();
    for start in 0..values.len() {
        if values[start] <= BLOB_EDGE || labels[start] != 0 {
            continue;
        }
        let id = areas.len() + 1;
        let mut area = 0;
        labels[start] = id;
        pending.push(start);
        while let Some(i) = pending.pop() {
            area += 1;
            let x = i % width;
            let neighbours = [
                (x > 0).then(|| i - 1),
                (x + 1 < width).then(|| i + 1),
                i.checked_sub(width),
                Some(i + width).filter(|&n| n < values.len()),
            ];
            for n in neighbours.into_iter().flatten() {
                if values[n] > BLOB_EDGE && labels[n] == 0 {
                    labels[n] = id;
                    pending.push(n);
                }
            }
        }
        areas.push(area);
    }
    (labels, areas)
}

/// Box around the pixels that are mostly person, if there are any.
pub fn bounds(mask: &GrayImage) -> Option<Rect> {
    bounds_above(mask, 127)
}

pub(crate) fn bounds_above(mask: &GrayImage, level: u8) -> Option<Rect> {
    mask.enumerate_pixels()
        .filter(|(_, _, p)| p[0] > level)
        .fold(None, |found, (x, y, _)| {
            let r = found.unwrap_or(Rect {
                x0: x,
                y0: y,
                x1: x + 1,
                y1: y + 1,
            });
            Some(Rect {
                x0: r.x0.min(x),
                y0: r.y0.min(y),
                x1: r.x1.max(x + 1),
                y1: r.y1.max(y + 1),
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    /// Finds nobody in the full frame and fills any other piece.
    struct Fake {
        full: (u32, u32),
    }

    impl Segmenter for Fake {
        fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError> {
            let found = (image.width, image.height) != self.full;
            Ok(vec![
                if found { 255 } else { 0 };
                (image.width * image.height) as usize
            ])
        }
    }

    fn filled(size: (u32, u32), areas: &[Rect]) -> GrayImage {
        GrayImage::from_fn(size.0, size.1, |x, y| {
            let inside = |r: &Rect| (r.x0..r.x1).contains(&x) && (r.y0..r.y1).contains(&y);
            Luma([if areas.iter().any(inside) { 255 } else { 0 }])
        })
    }

    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn extra_box_adds_a_person_the_full_frame_pass_missed() {
        let image = RgbImage::new(400, 300);
        let mut model = Fake { full: (400, 300) };
        let mask = people_mask(&image, &[rect(10, 20, 110, 120)], &mut model).unwrap();
        assert_eq!(mask, filled((400, 300), &[rect(10, 20, 110, 120)]));
    }

    #[test]
    fn a_mask_of_the_wrong_size_is_an_error() {
        struct Short;
        impl Segmenter for Short {
            fn segment(&mut self, _: &RgbView) -> Result<Vec<u8>, PortError> {
                Ok(vec![0; 3])
            }
        }
        assert!(people_mask(&RgbImage::new(4, 4), &[], &mut Short).is_err());
    }

    #[test]
    fn small_loose_blobs_are_dropped_and_people_kept() {
        let person = rect(100, 50, 300, 300);
        let mask = filled((400, 300), &[person, rect(10, 260, 30, 280)]);
        assert_eq!(drop_loose_blobs(&mask), filled((400, 300), &[person]));
    }

    #[test]
    fn blobs_touching_only_diagonally_are_separate() {
        let big = rect(0, 0, 10, 10);
        let mask = filled((20, 20), &[big, rect(10, 10, 11, 11)]);
        assert_eq!(drop_loose_blobs(&mask), filled((20, 20), &[big]));
    }

    #[test]
    fn a_single_blob_keeps_its_faint_surroundings() {
        let mut mask = filled((20, 20), &[rect(0, 0, 5, 5)]);
        mask.put_pixel(15, 15, Luma([16]));
        assert_eq!(drop_loose_blobs(&mask), mask);
    }

    #[test]
    fn marked_background_leaves_the_original_mask_alone() {
        let mask = filled((100, 100), &[rect(0, 0, 100, 100)]);
        let area = Polygon(vec![(0, 0), (49, 0), (49, 99), (0, 99)]);
        let result = force_background(&mask, &[area]);
        assert_eq!(bounds(&result), Some(rect(50, 0, 100, 100)));
        assert_eq!(bounds(&mask), Some(rect(0, 0, 100, 100)));
    }

    #[test]
    fn bounds_ignore_pixels_at_127_or_less() {
        let mut mask = GrayImage::new(10, 10);
        mask.put_pixel(1, 1, Luma([127]));
        assert_eq!(bounds(&mask), None);
        mask.put_pixel(7, 3, Luma([128]));
        assert_eq!(bounds(&mask), Some(rect(7, 3, 8, 4)));
    }
}
