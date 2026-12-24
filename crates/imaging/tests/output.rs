use std::path::{Path, PathBuf};

use image::{GrayImage, RgbImage};
use photo_editor_core::{FrameSize, Paper};
use photo_editor_imaging::{
    build_sheet, encode_mask, encode_photo, Format, Output, SheetError, SheetItem,
};

const F10X15: FrameSize = FrameSize {
    width_mm: 100.0,
    height_mm: 150.0,
};

fn output(mask: bool) -> Output {
    Output {
        image: RgbImage::new(30, 20),
        mask: mask.then(|| GrayImage::new(30, 20)),
        dpi: 300.0,
        cuts_people: false,
    }
}

#[test]
fn a_photo_is_encoded_as_asked_with_its_dpi() {
    let jpeg = encode_photo(&output(false), Format::Jpeg, None).unwrap();
    assert_eq!(jpeg[13..18], [1, 1, 44, 1, 44]);
    let png = encode_photo(&output(false), Format::Png, None).unwrap();
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 30);
}

#[test]
fn a_mask_is_encoded_only_when_there_is_one() {
    assert!(encode_mask(&output(false)).unwrap().is_none());
    let mask = encode_mask(&output(true)).unwrap().unwrap();
    assert_eq!(
        image::load_from_memory(&mask).unwrap().color(),
        image::ColorType::L8
    );
}

fn item(path: PathBuf, copies: u32) -> SheetItem {
    SheetItem {
        path,
        size: F10X15,
        copies,
        label: "a".to_owned(),
    }
}

fn photo(dir: &Path, width: u32, height: u32) -> PathBuf {
    let path = dir.join(format!("{width}x{height}.png"));
    RgbImage::new(width, height).save(&path).unwrap();
    path
}

#[test]
fn copies_are_spread_over_sheets() {
    let dir = tempfile::TempDir::new().unwrap();
    let (pdf, sheets) =
        build_sheet(&[item(photo(dir.path(), 200, 300), 4)], &Paper::letter(5.0)).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(sheets, 2);
}

#[test]
fn a_photo_of_another_proportion_is_refused() {
    let dir = tempfile::TempDir::new().unwrap();
    let error =
        build_sheet(&[item(photo(dir.path(), 300, 300), 1)], &Paper::letter(5.0)).unwrap_err();
    assert!(matches!(error, SheetError::Ratio { .. }), "{error}");
    assert!(error
        .to_string()
        .ends_with("ratio of 300x300 px does not match 10x15 cm"));
}

#[test]
fn a_frame_larger_than_the_paper_is_refused() {
    let dir = tempfile::TempDir::new().unwrap();
    let mut big = item(photo(dir.path(), 200, 300), 1);
    big.size = FrameSize {
        width_mm: 400.0,
        height_mm: 600.0,
    };
    let error = build_sheet(&[big], &Paper::letter(5.0)).unwrap_err();
    assert!(error
        .to_string()
        .ends_with("does not fit on a letter sheet"));
}

#[test]
fn a_cut_off_jpeg_is_not_a_photo() {
    let mut bytes = encode_photo(&noisy(), Format::Jpeg, None).unwrap();
    assert!(photo_editor_imaging::decode_rgb(&bytes).is_ok());
    // phones append video or other data after the picture
    let extended = [bytes.as_slice(), &[0xFF, 0xDA, 1, 2, 3]].concat();
    assert!(photo_editor_imaging::decode_rgb(&extended).is_ok());
    bytes.truncate(bytes.len() / 2);
    assert!(photo_editor_imaging::decode_rgb(&bytes).is_err());
}

fn noisy() -> Output {
    Output {
        image: RgbImage::from_fn(300, 200, |x, y| {
            image::Rgb([x as u8, y as u8, (x * y) as u8])
        }),
        ..output(false)
    }
}
