use std::path::Path;

use image::{
    imageops::{self, FilterType},
    GenericImageView, GrayImage, ImageBuffer, Luma, Rgb, RgbImage,
};
use ort::session::Session;
use photo_editor_core::{Inpainter, PortError, RgbView};

use crate::runtime::{borrow, infer, ModelError, Runtime};

const SIDE: u32 = 512;

/// Object removal with LaMa.
pub struct Lama {
    session: Session,
}

impl Lama {
    pub fn open(runtime: &Runtime, model: &Path) -> Result<Self, ModelError> {
        Ok(Self {
            session: runtime.open(model)?,
        })
    }
}

impl Inpainter for Lama {
    fn fill(&mut self, image: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError> {
        let photo = borrow(image)?;
        let hole = ImageBuffer::<Luma<u8>, &[u8]>::from_raw(image.width, image.height, hole)
            .filter(|_| hole.len() == image.width as usize * image.height as usize)
            .ok_or_else(|| PortError("hole size does not match the image".to_owned()))?;
        let (colour, mask) = prepare(&photo, &hole);
        let failed = || PortError("fill model failed to run".to_owned());
        let side = SIDE as usize;
        let output = infer(
            &mut self.session,
            &[
                ("image", [1, 3, side, side], &colour),
                ("mask", [1, 1, side, side], &mask),
            ],
            3 * side * side,
        )
        .ok_or_else(failed)?;
        Ok(imageops::resize(
            &to_image(&output),
            image.width,
            image.height,
            FilterType::Lanczos3,
        )
        .into_raw())
    }
}

/// Colour planes in 0..1 and a mask of zeros and ones, both at the model size.
fn prepare(
    image: &impl GenericImageView<Pixel = Rgb<u8>>,
    hole: &impl GenericImageView<Pixel = Luma<u8>>,
) -> (Vec<f32>, Vec<f32>) {
    let small = imageops::resize(image, SIDE, SIDE, FilterType::Lanczos3);
    let marked: GrayImage = imageops::resize(hole, SIDE, SIDE, FilterType::Nearest);
    let colour = (0..3)
        .flat_map(|c| small.pixels().map(move |p| f32::from(p.0[c]) / 255.0))
        .collect();
    let mask = marked
        .pixels()
        .map(|p| f32::from(u8::from(p.0[0] > 0)))
        .collect();
    (colour, mask)
}

/// The model already answers in 0..255, one plane per colour. `output` must
/// hold all three planes.
fn to_image(output: &[f32]) -> RgbImage {
    let plane = (SIDE * SIDE) as usize;
    RgbImage::from_fn(SIDE, SIDE, |x, y| {
        let at = (y * SIDE + x) as usize;
        Rgb([0, 1, 2].map(|c| output[c * plane + at].clamp(0.0, 255.0) as u8))
    })
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma, Rgb, RgbImage};

    use super::*;

    #[test]
    fn preparation_gives_unit_colour_planes_and_a_binary_mask() {
        let image = RgbImage::from_pixel(4, 4, Rgb([255, 51, 0]));
        let hole = GrayImage::from_fn(4, 4, |x, _| Luma([u8::from(x >= 2)]));
        let (colour, mask) = prepare(&image, &hole);
        let plane = (SIDE * SIDE) as usize;
        assert_eq!((colour.len(), mask.len()), (3 * plane, plane));
        assert_eq!(
            [colour[0], colour[plane], colour[2 * plane]],
            [1.0, 0.2, 0.0]
        );
        assert_eq!([mask[0], mask[SIDE as usize - 1]], [0.0, 1.0]);
    }

    #[test]
    fn output_planes_become_clamped_interleaved_pixels() {
        let plane = (SIDE * SIDE) as usize;
        let output: Vec<f32> = [300.0, 12.7, -5.0]
            .into_iter()
            .flat_map(|v| vec![v; plane])
            .collect();
        let painted = to_image(&output);
        assert_eq!(painted.get_pixel(SIDE - 1, SIDE - 1).0, [255, 12, 0]);
    }
}
