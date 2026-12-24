use std::fs::{self, File};
use std::io::BufReader;
use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageReader};
use tempfile::TempDir;

const PROFILE: &[u8] = b"fake rgb profile";

/// A 300x200 PNG with a colour profile.
fn photo(dir: &Path, name: &str) {
    let mut encoder = PngEncoder::new(File::create(dir.join(name)).unwrap());
    encoder.set_icc_profile(PROFILE.to_vec()).unwrap();
    encoder
        .write_image(&[90; 300 * 200 * 3], 300, 200, ExtendedColorType::Rgb8)
        .unwrap();
}

fn edit(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("photo-editor")
        .unwrap()
        .current_dir(dir)
        .env_remove("PHOTO_EDITOR_MODELS")
        .env_remove("ORT_DYLIB_PATH")
        .arg("edit")
        .args(args)
        .output()
        .unwrap()
}

fn succeeds(dir: &Path, args: &[&str]) {
    let output = edit(dir, args);
    assert!(output.status.success(), "{output:?}");
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Fails, says every one of `expected`, and leaves the folder as it was.
fn fails(dir: &Path, args: &[&str], expected: &[&str]) -> String {
    let before = files(dir);
    let output = edit(dir, args);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!output.status.success(), "{output:?}");
    for part in expected {
        assert!(stderr.contains(part), "{part}: {stderr}");
    }
    assert_eq!(files(dir), before);
    stderr
}

fn dimensions(path: &Path) -> (u32, u32) {
    ImageReader::open(path).unwrap().into_dimensions().unwrap()
}

#[test]
fn whole_mode_works_without_models() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");

    succeeds(dir.path(), &["a.png", "out.jpg", "--mode", "whole"]);
    succeeds(dir.path(), &["a.png", "out.png", "--mode", "whole"]);

    assert_eq!(files(dir.path()), ["a.png", "out.jpg", "out.png"]);
    let jpeg = fs::read(dir.path().join("out.jpg")).unwrap();
    assert_eq!(dimensions(&dir.path().join("out.jpg")), (1772, 1181));
    // JFIF density in dots per inch, 300 x 300
    assert_eq!(jpeg[13..18], [1, 1, 44, 1, 44]);
    // every component sampled 1x1, which is 4:4:4
    let frame = jpeg.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    assert_eq!([11, 14, 17].map(|i| jpeg[frame + i]), [0x11; 3]);
    assert!(jpeg.windows(PROFILE.len()).any(|w| w == PROFILE));

    let file = BufReader::new(File::open(dir.path().join("out.png")).unwrap());
    let reader = png::Decoder::new(file).read_info().unwrap();
    let info = reader.info();
    assert_eq!((info.width, info.height), (1772, 1181));
    let dims = info.pixel_dims.unwrap();
    assert_eq!((dims.xppu, dims.yppu), (11811, 11811));
    assert_eq!(dims.unit, png::Unit::Meter);
    assert_eq!(info.icc_profile.as_deref(), Some(PROFILE));
}

#[test]
fn refuses_to_overwrite_output_or_mask() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");
    fs::write(dir.path().join("out.jpg"), "keep me").unwrap();
    fs::write(dir.path().join("b-mascara.png"), "keep me").unwrap();

    fails(
        dir.path(),
        &["a.png", "out.jpg", "--mode", "whole"],
        &["out.jpg", "already exists"],
    );
    // refused before any model is asked for
    fails(
        dir.path(),
        &["a.png", "b.jpg"],
        &["b-mascara.png", "already exists"],
    );
    fails(
        dir.path(),
        &["a.png", "a.png", "--mode", "whole"],
        &["already exists"],
    );
    assert_eq!(fs::read(dir.path().join("out.jpg")).unwrap(), b"keep me");

    // whole mode writes no mask, so that name does not block it
    succeeds(dir.path(), &["a.png", "b.jpg", "--mode", "whole"]);
}

#[test]
fn a_missing_output_folder_fails_before_the_models() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");

    // no models are set, so reaching them would say so instead
    let stderr = fails(
        dir.path(),
        &["a.png", "no/out.jpg"],
        &["out.jpg", "folder does not exist"],
    );
    assert!(!stderr.contains("PHOTO_EDITOR_MODELS"), "{stderr}");
}

#[test]
fn flags_override_the_recipe() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");
    let recipe = r#"{"mode":"natural","size":"13x18","background":[[[0,0],[999,0],[1,1]]]}"#;
    fs::write(dir.path().join("r.json"), recipe).unwrap();

    succeeds(
        dir.path(),
        &[
            "a.png",
            "out.png",
            "--recipe",
            "r.json",
            "--mode",
            "whole",
            "--size",
            "10x15",
            "--background",
            "0,0,300,0,1,1",
        ],
    );

    assert_eq!(dimensions(&dir.path().join("out.png")), (1772, 1181));
}

#[test]
fn bad_polygon_fails_before_loading_models() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");

    for (polygon, expected) in [
        ("0,0,999,0,1,1", "outside the image"),
        ("0,0,1,1", "at least 3 points"),
        ("0,0,1,1,2", "x,y"),
        ("0,0,1,b,2,2", "x,y"),
    ] {
        let stderr = fails(
            dir.path(),
            &["a.png", "out.jpg", "--erase", polygon],
            &[expected],
        );
        assert!(!stderr.contains("PHOTO_EDITOR_MODELS"), "{stderr}");
    }
}

#[test]
fn missing_models_say_what_to_set() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");

    fails(
        dir.path(),
        &["a.png", "out.jpg"],
        &["--models", "PHOTO_EDITOR_MODELS"],
    );
    fails(
        dir.path(),
        &["a.png", "out.jpg", "--models", "."],
        &["--runtime", "ORT_DYLIB_PATH"],
    );
    fails(
        dir.path(),
        &["a.png", "out.jpg", "--models", ".", "--runtime", "no.dll"],
        &["no.dll"],
    );
}

/// A bare file name must not resolve to a library installed in the system.
#[test]
fn relative_runtime_is_the_file_in_the_current_folder() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.png");
    fs::write(dir.path().join("onnxruntime.dll"), "not a library").unwrap();

    fails(
        dir.path(),
        &[
            "a.png",
            "out.jpg",
            "--models",
            ".",
            "--runtime",
            "onnxruntime.dll",
        ],
        &["could not start ONNX Runtime"],
    );
}
