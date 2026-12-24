use std::fs;
use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use image::{ImageFormat, RgbImage};
use tempfile::TempDir;

fn photo(dir: &Path, name: &str, width: u32, height: u32) {
    RgbImage::new(width, height)
        .save_with_format(dir.join(name), ImageFormat::Jpeg)
        .unwrap();
}

fn sheet(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("photo-editor")
        .unwrap()
        .current_dir(dir)
        .args(["sheet", "--out", "out.pdf"])
        .args(args)
        .output()
        .unwrap()
}

fn count(haystack: &[u8], needle: &str) -> usize {
    haystack
        .windows(needle.len())
        .filter(|w| *w == needle.as_bytes())
        .count()
}

fn built(dir: &Path, args: &[&str]) -> Vec<u8> {
    let output = sheet(dir, args);
    assert!(output.status.success(), "{output:?}");
    fs::read(dir.join("out.pdf")).unwrap()
}

fn fails_without_output(dir: &Path, args: &[&str], expected: &str) {
    let output = sheet(dir, args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr.contains(expected), "{stderr}");
    assert!(!dir.join("out.pdf").exists());
}

#[test]
fn builds_a_pdf_from_photos_with_copies_and_sizes() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.jpg", 200, 300);
    photo(dir.path(), "b.jpg", 180, 130);

    let pdf = built(dir.path(), &["a.jpg=12", "b.jpg@13x18", "a.jpg"]);

    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(count(&pdf, "/Subtype /Image"), 2);
    // 13 prints of 10x15 plus one 13x18 need several sheets.
    assert_eq!(count(&pdf, "Hoja 1 de 1"), 0);
    assert!(count(&pdf, "Hoja 2 de") > 0);
}

#[test]
fn accepts_names_with_spaces_commas_accents_and_equals() {
    let dir = TempDir::new().unwrap();
    let names = [
        "mi foto, ñandú.jpg",
        "a=b.jpg",
        "c@casa.jpg",
        "n=101",
        "z=0",
    ];
    for name in names {
        photo(dir.path(), name, 200, 300);
    }

    let pdf = built(
        dir.path(),
        &[
            "mi foto, ñandú.jpg=2",
            "a=b.jpg@10x15",
            "c@casa.jpg",
            "n=101",
            "z=0",
        ],
    );

    assert_eq!(count(&pdf, "/Subtype /Image"), names.len());
}

#[test]
fn reads_sizes_from_a_file_and_default_size_option() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.jpg", 100, 100);
    fs::write(dir.path().join("s.toml"), "[sizes]\ncuadro = [8, 8]\n").unwrap();

    built(
        dir.path(),
        &["--sizes", "s.toml", "--size", "cuadro", "a.jpg"],
    );
}

#[test]
fn refuses_to_overwrite_output() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.jpg", 200, 300);
    fs::write(dir.path().join("out.pdf"), "keep me").unwrap();

    let output = sheet(dir.path(), &["a.jpg"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("out.pdf"));
    assert_eq!(fs::read(dir.path().join("out.pdf")).unwrap(), b"keep me");
}

#[test]
fn ratio_mismatch_names_the_photo_and_writes_nothing() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.jpg", 200, 300);
    photo(dir.path(), "cuadrada.jpg", 100, 100);

    fails_without_output(dir.path(), &["a.jpg", "cuadrada.jpg"], "cuadrada.jpg");
}

#[test]
fn oversize_names_the_photo_and_writes_nothing() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "enorme.jpg", 200, 300);

    fails_without_output(dir.path(), &["enorme.jpg@40x60"], "enorme.jpg");
}

#[test]
fn unreadable_photo_is_named_and_writes_nothing() {
    let dir = TempDir::new().unwrap();

    fails_without_output(dir.path(), &["falta.jpg"], "falta.jpg");
}

#[test]
fn rejects_margin_outside_0_to_50() {
    let dir = TempDir::new().unwrap();
    photo(dir.path(), "a.jpg", 200, 300);

    for margin in ["-1", "50.1", "NaN", "inf"] {
        fails_without_output(dir.path(), &["--margin", margin, "a.jpg"], "margin");
    }
}
