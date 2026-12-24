use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use photo_editor_core::{FrameSize, Paper, SizeCatalog};
use photo_editor_imaging::{build_sheet, SheetItem};

const DEFAULT_SIZES: &str = include_str!("../../../frame-sizes.toml");
const MAX_MARGIN_MM: f32 = 50.0;
const MAX_COPIES: u32 = 100;

#[derive(clap::Args)]
pub struct Args {
    /// PDF to create; an existing file is never overwritten
    #[arg(long)]
    out: PathBuf,
    /// Size of the photos without an @SIZE suffix: catalog name or WIDTHxHEIGHT in cm
    #[arg(long, default_value = "10x15")]
    size: String,
    /// Size catalog (TOML) replacing the built-in one
    #[arg(long)]
    sizes: Option<PathBuf>,
    /// Sheet margin in mm, 0 to 50
    #[arg(long, default_value_t = 5.0, allow_negative_numbers = true)]
    margin: f32,
    /// PHOTO[@SIZE][=COPIES], copies from 1 to 100
    #[arg(required = true, value_name = "PHOTO")]
    photos: Vec<String>,
}

pub fn run(args: &Args) -> Result<(), String> {
    if !(0.0..=MAX_MARGIN_MM).contains(&args.margin) {
        return Err(format!(
            "invalid margin {}: use 0 to {MAX_MARGIN_MM} mm",
            args.margin
        ));
    }
    let catalog = catalog(args.sizes.as_deref())?;
    let default_size = catalog.resolve(&args.size).map_err(|e| e.to_string())?;
    let paper = Paper::letter(args.margin);

    let items: Vec<SheetItem> = args
        .photos
        .iter()
        .map(|spec| {
            let (path, size, copies) = parse(spec, &catalog);
            SheetItem {
                path: PathBuf::from(path),
                size: size.unwrap_or(default_size),
                copies,
                label: label(path),
            }
        })
        .collect();

    let (pdf, sheets) = build_sheet(&items, &paper).map_err(|e| e.to_string())?;
    write_new(&args.out, &pdf)?;
    println!("{}: {sheets} sheet(s)", args.out.display());
    Ok(())
}

pub(crate) fn catalog(path: Option<&Path>) -> Result<SizeCatalog, String> {
    let Some(path) = path else {
        return SizeCatalog::from_toml(DEFAULT_SIZES).map_err(|e| e.to_string());
    };
    let fail = |e: String| format!("{}: {e}", path.display());
    let text = fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
    SizeCatalog::from_toml(&text).map_err(|e| fail(e.to_string()))
}

/// Splits `PHOTO[@SIZE][=COPIES]`; a suffix that is not valid stays in the name.
fn parse<'a>(spec: &'a str, catalog: &SizeCatalog) -> (&'a str, Option<FrameSize>, u32) {
    let (rest, copies) = spec
        .rsplit_once('=')
        .and_then(|(rest, n)| Some((rest, parse_copies(n)?)))
        .unwrap_or((spec, 1));
    match rest
        .rsplit_once('@')
        .and_then(|(path, name)| Some((path, catalog.resolve(name).ok()?)))
    {
        Some((path, size)) => (path, Some(size), copies),
        None => (rest, None, copies),
    }
}

fn parse_copies(text: &str) -> Option<u32> {
    // `u32::from_str` also accepts a leading '+'.
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| (1..=MAX_COPIES).contains(n))
}

fn label(path: &str) -> String {
    let stem = Path::new(path).file_stem().unwrap_or(path.as_ref());
    stem.to_string_lossy().into_owned()
}

/// Creates `path`, never replacing a file, and leaves nothing behind on failure.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(fail)?;
    file.write_all(bytes).map_err(|e| {
        drop(file);
        // Best effort: the write error is the one worth reporting.
        let _ = fs::remove_file(path);
        fail(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes_that_are_not_valid_stay_in_the_name() {
        let catalog = SizeCatalog::from_toml(DEFAULT_SIZES).unwrap();
        let split = |spec| {
            let (path, size, copies) = parse(spec, &catalog);
            (path, size.map(|s| s.height_mm), copies)
        };

        assert_eq!(split("a.jpg@13x18=3"), ("a.jpg", Some(180.0), 3));
        assert_eq!(split("a=b.jpg=100"), ("a=b.jpg", None, 100));
        assert_eq!(split("a@casa.jpg"), ("a@casa.jpg", None, 1));
        for spec in ["a=0", "a=101", "a=+5", "a=", "a@"] {
            assert_eq!(split(spec), (spec, None, 1));
        }
    }
}
