use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::error::{LimitError, LimitErrorKind};
use image::metadata::Orientation;
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbImage, Rgba,
};
use photo_editor_core::FrameSize;
use thiserror::Error;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

#[derive(Debug, Error)]
#[error("cannot load image {}: {source}", path.display())]
pub struct ImageError {
    path: PathBuf,
    source: image::ImageError,
}

#[derive(Debug)]
pub enum PixelData {
    /// The original file bytes, to embed without recompressing.
    Jpeg(Vec<u8>),
    /// 8-bit RGB, row by row.
    Rgb(Vec<u8>),
}

/// An image ready to print; dimensions already account for EXIF orientation.
#[derive(Debug)]
pub struct Source {
    pub width_px: u32,
    pub height_px: u32,
    pub icc: Option<Vec<u8>>,
    pub data: PixelData,
}

/// Largest relative difference between aspect ratios still considered the same.
const RATIO_TOLERANCE: f32 = 0.005;

impl Source {
    pub fn is_landscape(&self) -> bool {
        self.width_px > self.height_px
    }

    /// Whether the aspect ratio fits the frame, in either orientation.
    pub fn matches(&self, size: FrameSize) -> bool {
        let long = self.width_px.max(self.height_px) as f32;
        let short = self.width_px.min(self.height_px) as f32;
        let expected = size.height_mm / size.width_mm;
        (long / short / expected - 1.0).abs() <= RATIO_TOLERANCE
    }
}

/// Largest photo accepted for editing: 200 MP phone cameras, with slack.
pub(crate) const MAX_PIXELS: u64 = 210_000_000;

/// Oriented 8-bit RGB pixels and their profile, for editing.
pub fn load_rgb(path: &Path) -> Result<(RgbImage, Option<Vec<u8>>), ImageError> {
    fs::read(path)
        .map_err(image::ImageError::IoError)
        .and_then(|bytes| decode_rgb(&bytes))
        .map_err(|source| ImageError {
            path: path.to_path_buf(),
            source,
        })
}

/// Same as `load_rgb`, for bytes that are not on disk.
pub fn decode_rgb(bytes: &[u8]) -> Result<(RgbImage, Option<Vec<u8>>), image::ImageError> {
    // the decoder accepts half a JPEG and fills the rest with grey
    if bytes.starts_with(&[0xFF, 0xD8]) && !jpeg_is_complete(bytes) {
        return Err(image::ImageError::IoError(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the file is cut off",
        )));
    }
    read_pixels(bytes, MAX_PIXELS).map(|decoded| {
        let (width, height) = (decoded.pixels.width(), decoded.pixels.height());
        let data = flatten_on_white(decoded.pixels);
        let image = RgbImage::from_raw(width, height, data).expect("three bytes a pixel");
        (image, decoded.icc)
    })
}

pub fn load(path: &Path) -> Result<Source, ImageError> {
    fs::read(path)
        .map_err(image::ImageError::IoError)
        .and_then(decode)
        .map_err(|source| ImageError {
            path: path.to_path_buf(),
            source,
        })
}

/// Walks the segments up to the end-of-image marker; what follows it is ignored.
fn jpeg_is_complete(bytes: &[u8]) -> bool {
    let mut at = 2;
    let mut in_scan = false;
    while let Some(&[first, marker]) = bytes.get(at..at + 2) {
        match (first, marker) {
            // compressed data: 0xFF is only a marker when followed by a real code
            (0xFF, 0x00 | 0xD0..=0xD7) if in_scan => at += 2,
            (0xFF, 0xD9) => return true,
            (0xFF, 0xFF) => at += 1,
            (0xFF, 0x01 | 0xD0..=0xD8) => at += 2,
            (0xFF, _) => {
                let Some(&[high, low]) = bytes.get(at + 2..at + 4) else {
                    return false;
                };
                in_scan = marker == 0xDA;
                at += 2 + usize::from(u16::from_be_bytes([high, low]));
            }
            _ => at += 1,
        }
    }
    false
}

struct Decoded {
    /// Already turned as EXIF says.
    pixels: DynamicImage,
    icc: Option<Vec<u8>>,
    /// The file bytes are an RGB JPEG that needs no turning.
    reusable_jpeg: bool,
}

fn read_pixels(bytes: &[u8], max_pixels: u64) -> Result<Decoded, image::ImageError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let is_jpeg = reader.format() == Some(ImageFormat::Jpeg);
    // the default 512 MB is less than a 200 MP photo needs
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(image::ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::DimensionError,
        )));
    }
    let orientation = decoder.orientation()?;
    // `image` reports CMYK JPEGs as RGB, so ask the JPEG headers instead.
    // shortcut: CMYK JPEGs are converted without their profile, so colours are
    // approximate; use a colour management step if print accuracy demands it.
    let is_rgb = if is_jpeg {
        is_rgb_jpeg(bytes)
    } else {
        matches!(
            decoder.color_type(),
            ColorType::Rgb8 | ColorType::Rgb16 | ColorType::Rgba8 | ColorType::Rgba16
        )
    };
    let icc = if is_rgb { decoder.icc_profile()? } else { None };
    let mut pixels = DynamicImage::from_decoder(decoder)?;
    pixels.apply_orientation(orientation);
    Ok(Decoded {
        pixels,
        icc,
        reusable_jpeg: is_jpeg && is_rgb && orientation == Orientation::NoTransforms,
    })
}

fn decode(bytes: Vec<u8>) -> Result<Source, image::ImageError> {
    // Decoded even when the bytes are kept, so a broken file fails here.
    let decoded = read_pixels(&bytes, u64::MAX)?;
    let (width_px, height_px) = (decoded.pixels.width(), decoded.pixels.height());
    let data = if decoded.reusable_jpeg {
        PixelData::Jpeg(bytes)
    } else {
        PixelData::Rgb(flatten_on_white(decoded.pixels))
    };
    Ok(Source {
        width_px,
        height_px,
        icc: decoded.icc,
        data,
    })
}

/// Three-component colour (stored as YCbCr or RGB), as opposed to grey or CMYK.
fn is_rgb_jpeg(bytes: &[u8]) -> bool {
    // Same limits as `image`; zune's default stops at 16384 px per side.
    let options = DecoderOptions::default()
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().is_ok()
        && matches!(
            decoder.input_colorspace(),
            Some(ColorSpace::YCbCr | ColorSpace::RGB)
        )
}

fn flatten_on_white(pixels: DynamicImage) -> Vec<u8> {
    if !pixels.color().has_alpha() {
        return pixels.into_rgb8().into_raw();
    }
    pixels
        .into_rgba8()
        .pixels()
        .flat_map(|&Rgba([r, g, b, alpha])| {
            [r, g, b].map(|channel| {
                let alpha = u32::from(alpha);
                ((u32::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    use tempfile::TempDir;

    use super::*;

    const RGB_PROFILE: &[u8] = b"fake rgb profile";

    fn encode(
        encoder: impl ImageEncoder,
        width: u32,
        height: u32,
        color: ExtendedColorType,
        pixel: &[u8],
    ) {
        let pixels = pixel.repeat((width * height) as usize);
        encoder
            .write_image(&pixels, width, height, color)
            .expect("encode");
    }

    fn jpeg(width: u32, height: u32, color: ExtendedColorType, exif: Option<Vec<u8>>) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new(&mut bytes);
        encoder.set_icc_profile(RGB_PROFILE.to_vec()).expect("icc");
        if let Some(exif) = exif {
            encoder.set_exif_metadata(exif).expect("exif");
        }
        let channels = usize::from(color.channel_count());
        encode(encoder, width, height, color, &vec![128; channels]);
        bytes
    }

    fn png(color: ExtendedColorType, pixel: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = PngEncoder::new(&mut bytes);
        encoder.set_icc_profile(RGB_PROFILE.to_vec()).expect("icc");
        encode(encoder, 4, 2, color, pixel);
        bytes
    }

    /// Minimal 8x8 four-component JPEG; the `image` encoder cannot write CMYK.
    fn cmyk_jpeg() -> Vec<u8> {
        let segment = |marker: u8, body: &[u8]| {
            let length = (body.len() as u16 + 2).to_be_bytes();
            [&[0xFF, marker][..], &length, body].concat()
        };
        // One code of length 1, meaning symbol 0: "DC diff 0" and "end of block".
        let huffman = |class: u8| {
            let mut body = vec![class, 1];
            body.extend([0; 16]);
            segment(0xC4, &body)
        };
        let mut quantization = vec![0];
        quantization.extend([1; 64]);
        [
            vec![0xFF, 0xD8],
            segment(0xDB, &quantization),
            segment(
                0xC0,
                &[
                    8, 0, 8, 0, 8, 4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0,
                ],
            ),
            huffman(0x00),
            huffman(0x10),
            segment(0xDA, &[4, 1, 0, 2, 0, 3, 0, 4, 0, 0, 63, 0]),
            vec![0x00, 0xFF, 0xD9],
        ]
        .concat()
    }

    fn load_bytes(name: &str, bytes: &[u8]) -> Result<Source, ImageError> {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join(name);
        fs::write(&path, bytes).expect("write");
        load(&path)
    }

    fn rgb(source: &Source) -> &[u8] {
        match &source.data {
            PixelData::Rgb(pixels) => pixels,
            PixelData::Jpeg(_) => panic!("expected decoded pixels"),
        }
    }

    #[test]
    fn png_loads_as_rgb_with_its_dimensions() {
        let source = load_bytes("a.png", &png(ExtendedColorType::Rgb8, &[10, 20, 30])).unwrap();

        assert_eq!((source.width_px, source.height_px), (4, 2));
        assert_eq!(rgb(&source), [10, 20, 30].repeat(8));
        assert_eq!(source.icc.as_deref(), Some(RGB_PROFILE));
        assert!(source.is_landscape());
    }

    #[test]
    fn transparency_is_flattened_on_white() {
        let source = load_bytes("a.png", &png(ExtendedColorType::Rgba8, &[0, 0, 0, 0])).unwrap();

        assert_eq!(rgb(&source), [255; 24]);
        assert_eq!(source.icc.as_deref(), Some(RGB_PROFILE));
    }

    #[test]
    fn grey_png_drops_its_profile() {
        let source = load_bytes("a.png", &png(ExtendedColorType::L8, &[7])).unwrap();

        assert_eq!(rgb(&source), [7; 24]);
        assert_eq!(source.icc, None);
    }

    #[test]
    fn plain_jpeg_keeps_its_original_bytes() {
        let bytes = jpeg(40, 60, ExtendedColorType::Rgb8, None);

        let source = load_bytes("a.jpg", &bytes).unwrap();

        assert_eq!((source.width_px, source.height_px), (40, 60));
        assert!(matches!(&source.data, PixelData::Jpeg(data) if *data == bytes));
        assert_eq!(source.icc.as_deref(), Some(RGB_PROFILE));
        assert!(!source.is_landscape());
    }

    #[test]
    fn jpeg_wider_than_16384_px_keeps_bytes_and_profile() {
        let bytes = jpeg(16385, 8, ExtendedColorType::Rgb8, None);

        let source = load_bytes("a.jpg", &bytes).unwrap();

        assert!(matches!(source.data, PixelData::Jpeg(_)));
        assert!(source.icc.is_some());
    }

    #[test]
    fn grey_jpeg_is_decoded_without_profile() {
        let bytes = jpeg(8, 8, ExtendedColorType::L8, None);

        let source = load_bytes("a.jpg", &bytes).unwrap();

        assert_eq!(rgb(&source).len(), 8 * 8 * 3);
        assert_eq!(source.icc, None);
    }

    #[test]
    fn cmyk_jpeg_is_decoded_to_rgb() {
        let source = load_bytes("a.jpg", &cmyk_jpeg()).unwrap();

        assert_eq!(rgb(&source).len(), 8 * 8 * 3);
    }

    #[test]
    fn exif_rotated_jpeg_swaps_dimensions_and_is_decoded() {
        // Little-endian TIFF with a single tag: orientation (0x0112) = 6.
        let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        assert_eq!(
            Orientation::from_exif_chunk(&exif),
            Some(Orientation::Rotate90)
        );

        let source =
            load_bytes("a.jpg", &jpeg(40, 60, ExtendedColorType::Rgb8, Some(exif))).unwrap();

        assert_eq!((source.width_px, source.height_px), (60, 40));
        assert_eq!(rgb(&source).len(), 60 * 40 * 3);
    }

    #[test]
    fn ratio_check() {
        let size = FrameSize {
            width_mm: 100.0,
            height_mm: 150.0,
        };
        let matches = |width_px, height_px| {
            Source {
                width_px,
                height_px,
                icc: None,
                data: PixelData::Rgb(Vec::new()),
            }
            .matches(size)
        };

        assert!(matches(1416, 944));
        assert!(matches(1772, 1181));
        assert!(matches(1181, 1772));
        assert!(!matches(3000, 4000));
    }

    #[test]
    fn load_rgb_orients_and_keeps_the_profile() {
        let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("a.jpg");
        fs::write(&path, jpeg(40, 60, ExtendedColorType::Rgb8, Some(exif))).expect("write");

        let (image, icc) = load_rgb(&path).unwrap();

        assert_eq!(image.dimensions(), (60, 40));
        assert_eq!(icc.as_deref(), Some(RGB_PROFILE));
    }

    /// A grey PNG that declares its size but carries no pixels.
    fn hollow_png(width: u32, height: u32) -> Vec<u8> {
        let crc = |bytes: &[u8]| {
            !bytes.iter().fold(!0u32, |crc, &byte| {
                (0..8).fold(crc ^ u32::from(byte), |c, _| {
                    (c >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(c & 1))
                })
            })
        };
        let chunk = |kind: &[u8], body: &[u8]| {
            let data = [kind, body].concat();
            let length = (body.len() as u32).to_be_bytes();
            [&length[..], &data, &crc(&data).to_be_bytes()].concat()
        };
        let header = [
            &width.to_be_bytes()[..],
            &height.to_be_bytes(),
            &[8, 0, 0, 0, 0],
        ]
        .concat();
        [
            b"\x89PNG\r\n\x1a\n".to_vec(),
            chunk(b"IHDR", &header),
            chunk(b"IDAT", &[]),
            chunk(b"IEND", &[]),
        ]
        .concat()
    }

    #[test]
    fn large_image_is_not_rejected() {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("a.png");
        let error = |width, height| {
            fs::write(&path, hollow_png(width, height)).expect("write");
            load_rgb(&path).unwrap_err().source
        };

        // 200 MP gets as far as the missing pixels; above 210 MP is refused unread
        let within = error(16_320, 12_240);
        assert!(!matches!(within, image::ImageError::Limits(_)), "{within}");
        let above = error(21_001, 10_000);
        assert!(matches!(above, image::ImageError::Limits(_)), "{above}");
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let whole = jpeg(64, 64, ExtendedColorType::Rgb8, None);
        for bytes in [&b"not an image"[..], &whole[..whole.len() / 2]] {
            let error = load_bytes("broken.jpg", bytes).unwrap_err();

            assert!(error.to_string().contains("broken.jpg"), "{error}");
        }
    }
}
