//! Removes marked objects with an inpainting model.

use image::{imageops, RgbImage};
use photo_editor_core::{Inpainter, Polygon, PortError};

use crate::people::{bounds_above, view, wrong_length};
use crate::{composite, max_filter, polygons_mask};

/// Fills what each polygon covers; pixels away from them are left as they were.
pub fn erase(
    image: &RgbImage,
    areas: &[Polygon],
    inpainter: &mut dyn Inpainter,
) -> Result<RgbImage, PortError> {
    let mut result = image.clone();
    for area in areas {
        let hole = polygons_mask(image.dimensions(), std::slice::from_ref(area));
        let Some(marked) = bounds_above(&hole, 0) else {
            continue;
        };
        // a square of 1.5 times the longer side gives the model its context
        let side = (marked.x1 - marked.x0).max(marked.y1 - marked.y0) * 3 / 2;
        let (width, height) = (side.min(image.width()), side.min(image.height()));
        let start = |low: u32, high: u32, len: u32, max: u32| {
            let centred = (i64::from(low) + i64::from(high) - i64::from(len)) / 2;
            centred.clamp(0, i64::from(max - len)) as u32
        };
        let x = start(marked.x0, marked.x1, width, image.width());
        let y = start(marked.y0, marked.y1, height, image.height());
        let piece = imageops::crop_imm(&result, x, y, width, height).to_image();
        // grow before filling so no rim of the object is left
        let grown = max_filter(
            &imageops::crop_imm(&hole, x, y, width, height).to_image(),
            5,
        );
        let data = inpainter.fill(&view(&piece), grown.as_raw())?;
        if data.len() != piece.as_raw().len() {
            return Err(wrong_length("inpainter", data.len(), piece.as_raw().len()));
        }
        let filled = RgbImage::from_raw(width, height, data).expect("length checked");
        let blended = composite(&filled, &piece, &grown);
        imageops::replace(&mut result, &blended, x.into(), y.into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use photo_editor_core::RgbView;

    /// Paints everything red and records what it was asked.
    #[derive(Default)]
    struct Red {
        seen: Vec<(u32, u32, usize)>,
    }

    impl Inpainter for Red {
        fn fill(&mut self, image: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError> {
            self.seen.push((image.width, image.height, hole.len()));
            Ok([255, 0, 0].repeat(hole.len()))
        }
    }

    fn square(x0: i32, y0: i32, x1: i32, y1: i32) -> Polygon {
        Polygon(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    #[test]
    fn erase_changes_only_the_grown_area() {
        let image = RgbImage::from_pixel(400, 300, Rgb([1, 2, 3]));
        let mut model = Red::default();
        let result = erase(&image, &[square(10, 10, 60, 50)], &mut model).unwrap();
        for (x, y, pixel) in result.enumerate_pixels() {
            let grown = (8..=62).contains(&x) && (8..=52).contains(&y);
            let expected = if grown { [255, 0, 0] } else { [1, 2, 3] };
            assert_eq!(pixel.0, expected, "({x}, {y})");
        }
        // context: a square of 1.5 times the longer side (51), at its own resolution
        assert_eq!(model.seen, [(76, 76, 76 * 76)]);
    }

    #[test]
    fn context_is_clamped_to_the_image_and_each_area_is_filled_apart() {
        let image = RgbImage::new(100, 40);
        let mut model = Red::default();
        let areas = [square(0, 0, 49, 9), square(90, 30, 99, 39)];
        erase(&image, &areas, &mut model).unwrap();
        assert_eq!(model.seen, [(75, 40, 3000), (15, 15, 225)]);
    }

    #[test]
    fn an_area_off_the_image_asks_nothing() {
        let image = RgbImage::new(20, 20);
        let mut model = Red::default();
        let result = erase(&image, &[square(20, 0, 20, 5)], &mut model).unwrap();
        assert_eq!(result, image);
        assert!(model.seen.is_empty());
    }

    #[test]
    fn a_fill_of_the_wrong_size_is_an_error() {
        struct Short;
        impl Inpainter for Short {
            fn fill(&mut self, _: &RgbView, _: &[u8]) -> Result<Vec<u8>, PortError> {
                Ok(vec![0; 3])
            }
        }
        let image = RgbImage::new(20, 20);
        assert!(erase(&image, &[square(1, 1, 5, 5)], &mut Short).is_err());
    }
}
