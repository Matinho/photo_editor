use std::path::Path;

use image::{
    imageops::{self, FilterType},
    GenericImageView, GrayImage, Rgb,
};
use ort::session::Session;
use photo_editor_core::{PortError, RgbView, Segmenter};

use crate::runtime::{borrow, infer, ModelError, Runtime};

const SIDE: u32 = 1024;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

/// People cutout with BiRefNet portrait.
pub struct BirefNet {
    session: Session,
}

impl BirefNet {
    pub fn open(runtime: &Runtime, model: &Path) -> Result<Self, ModelError> {
        Ok(Self {
            session: runtime.open(model)?,
        })
    }
}

impl Segmenter for BirefNet {
    fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError> {
        let input = prepare(&borrow(image)?);
        let failed = || PortError("cutout model failed to run".to_owned());
        let name = self.session.inputs().first().ok_or_else(failed)?;
        let name = name.name().to_owned();
        let side = SIDE as usize;
        let logits = infer(
            &mut self.session,
            &[(&name, [1, 3, side, side], &input)],
            side * side,
        )
        .ok_or_else(failed)?;
        let small = GrayImage::from_raw(SIDE, SIDE, to_mask(&logits)).ok_or_else(failed)?;
        Ok(imageops::resize(&small, image.width, image.height, FilterType::Lanczos3).into_raw())
    }
}

/// Same preparation as rembg: scale by the brightest value, then ImageNet
/// normalisation. Returns the three colour planes one after another.
fn prepare(image: &impl GenericImageView<Pixel = Rgb<u8>>) -> Vec<f32> {
    let small = imageops::resize(image, SIDE, SIDE, FilterType::Lanczos3);
    let peak = f32::from(small.as_raw().iter().copied().max().unwrap_or(0)).max(1e-6);
    (0..3)
        .flat_map(|c| {
            small
                .pixels()
                .map(move |p| (f32::from(p.0[c]) / peak - MEAN[c]) / STD[c])
        })
        .collect()
}

/// Sigmoid, then stretched to the full 0..255 range.
fn to_mask(logits: &[f32]) -> Vec<u8> {
    let values: Vec<f32> = logits.iter().map(|v| 1.0 / (1.0 + (-v).exp())).collect();
    let low = values.iter().copied().fold(f32::MAX, f32::min);
    let high = values.iter().copied().fold(f32::MIN, f32::max);
    let range = (high - low).max(f32::EPSILON);
    values
        .iter()
        .map(|v| ((v - low) / range * 255.0) as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage};

    use super::*;

    #[test]
    fn preparation_scales_by_the_peak_then_normalises_by_plane() {
        let image = RgbImage::from_pixel(4, 4, Rgb([200, 100, 0]));
        let input = prepare(&image);
        let plane = (SIDE * SIDE) as usize;
        assert_eq!(input.len(), 3 * plane);
        for (channel, value) in [1.0, 0.5, 0.0].into_iter().enumerate() {
            let expected = (value - MEAN[channel]) / STD[channel];
            assert!((input[channel * plane] - expected).abs() < 1e-5);
        }
    }

    #[test]
    fn logits_become_a_full_range_mask() {
        assert_eq!(to_mask(&[-50.0, 0.0, 50.0]), [0, 127, 255]);
        assert_eq!(to_mask(&[3.0, 3.0]), [0, 0]);
    }
}
