use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use photo_editor_core::{layout, FrameSize, LayoutError, Paper, Print, SizeCatalog};
use photo_editor_imaging::{load, write_sheets, Source};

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

    let mut paths: Vec<&str> = Vec::new();
    let mut sources: Vec<Source> = Vec::new();
    let mut prints = Vec::new();
    for spec in &args.photos {
        let (path, size, copies) = parse(spec, &catalog);
        let size = size.unwrap_or(default_size);
        let id = match paths.iter().position(|p| *p == path) {
            Some(id) => id,
            None => {
                sources.push(load(Path::new(path)).map_err(|e| e.to_string())?);
                paths.push(path);
                paths.len() - 1
            }
        };
        let source = &sources[id];
        if !source.matches(size) {
            return Err(format!(
                "{path}: ratio of {}x{} px does not match {}x{} cm",
                source.width_px,
                source.height_px,
                size.width_mm / 10.0,
                size.height_mm / 10.0
            ));
        }
        let print = Print {
            id,
            size,
            landscape: source.is_landscape(),
        };
        prints.extend((0..copies).map(|_| print));
    }

    let pages = layout(&prints, &paper).map_err(|LayoutError::DoesNotFit { id }| {
        format!("{}: does not fit on a letter sheet", paths[id])
    })?;
    let labels: Vec<String> = paths.iter().map(|path| label(path)).collect();
    write_new(&args.out, &write_sheets(&pages, &sources, &labels, &paper))?;
    println!("{}: {} sheet(s)", args.out.display(), pages.len());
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
