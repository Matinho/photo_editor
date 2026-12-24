//! An edited photo and its mask as file bytes, carrying their resolution.

use std::borrow::Cow;

use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::RgbImage;

use crate::Output;

const JPEG_QUALITY: u8 = 95;
const INCHES_PER_METRE: f32 = 39.3701;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

pub fn encode_photo(
    edited: &Output,
    format: Format,
    icc: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    match format {
        Format::Jpeg => jpeg_bytes(&edited.image, edited.dpi, icc),
        Format::Png => png_bytes(
            &edited.image,
            png::ColorType::Rgb,
            edited.image.dimensions(),
            edited.dpi,
            icc,
        ),
    }
}

/// The people mask as a grey PNG; `whole` mode has none.
pub fn encode_mask(edited: &Output) -> Result<Option<Vec<u8>>, String> {
    edited
        .mask
        .as_ref()
        .map(|mask| {
            png_bytes(
                mask,
                png::ColorType::Grayscale,
                mask.dimensions(),
                edited.dpi,
                None,
            )
        })
        .transpose()
}

fn jpeg_bytes(image: &RgbImage, dpi: f32, icc: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    // This encoder samples every channel 1x1 (4:4:4).
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
    // JFIF stores whole dots per inch.
    encoder.set_pixel_density(PixelDensity::dpi(dpi.round() as u16));
    if let Some(icc) = icc {
        image::ImageEncoder::set_icc_profile(&mut encoder, icc).map_err(|e| e.to_string())?;
    }
    encoder.encode_image(image).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// The `png` crate directly: `image` cannot write the resolution.
fn png_bytes(
    pixels: &[u8],
    color: png::ColorType,
    (width, height): (u32, u32),
    dpi: f32,
    icc: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let mut info = png::Info::with_size(width, height);
    info.color_type = color;
    info.icc_profile = icc.map(Cow::Owned);
    let per_metre = (dpi * INCHES_PER_METRE).round() as u32;
    info.pixel_dims = Some(png::PixelDimensions {
        xppu: per_metre,
        yppu: per_metre,
        unit: png::Unit::Meter,
    });
    let write = || -> Result<Vec<u8>, png::EncodingError> {
        let mut bytes = Vec::new();
        let mut writer = png::Encoder::with_info(&mut bytes, info)?.write_header()?;
        writer.write_image_data(pixels)?;
        writer.finish()?;
        Ok(bytes)
    };
    write().map_err(|e| e.to_string())
}
