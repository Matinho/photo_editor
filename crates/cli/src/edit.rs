use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use photo_editor_core::{Mode, Polygon, Recipe, Rect};
use photo_editor_imaging::{encode_mask, encode_photo, load_rgb, Format, Output};
use photo_editor_models::lazy_models;

use crate::sheet::{catalog, write_new};

#[derive(clap::Args)]
pub struct Args {
    /// Photo to edit
    input: PathBuf,
    /// .jpg or .png to create; an existing file is never overwritten
    output: PathBuf,
    /// Recipe in JSON; the options below replace what it says
    #[arg(long)]
    recipe: Option<PathBuf>,
    /// Frame size: catalog name or WIDTHxHEIGHT in cm
    #[arg(long)]
    size: Option<String>,
    /// normal, natural or whole
    #[arg(long, value_parser = parse_mode)]
    mode: Option<Mode>,
    /// Background blur, 0 to 50
    #[arg(long)]
    blur: Option<u32>,
    /// Horizontal centre of the crop, in pixels
    #[arg(long)]
    center: Option<u32>,
    /// Box around a person, x0,y0,x1,y1
    #[arg(long, value_parser = parse_box)]
    person: Vec<Rect>,
    /// Area that is not a person, x,y,x,y,x,y[,...]
    #[arg(long, value_parser = parse_polygon, value_name = "POLY")]
    background: Vec<Polygon>,
    /// Area in front of the background, kept as is in natural mode
    #[arg(long, value_parser = parse_polygon, value_name = "POLY")]
    front: Vec<Polygon>,
    /// Area to soften in natural mode
    #[arg(long, value_parser = parse_polygon, value_name = "POLY")]
    calm: Vec<Polygon>,
    /// Object to remove
    #[arg(long, value_parser = parse_polygon, value_name = "POLY")]
    erase: Vec<Polygon>,
    /// Brighten people and dim around them
    #[arg(long)]
    light: bool,
    /// Remove haze
    #[arg(long)]
    haze: bool,
    /// Tame a strong backlight
    #[arg(long)]
    glare: bool,
    /// Sharpen again at print size
    #[arg(long)]
    detail: bool,
    /// Folder with the model files
    #[arg(long, env = "PHOTO_EDITOR_MODELS")]
    models: Option<PathBuf>,
    /// ONNX Runtime library
    #[arg(long, env = "ORT_DYLIB_PATH")]
    runtime: Option<PathBuf>,
}

pub fn run(args: &Args) -> Result<(), String> {
    let png = is_png(&args.output)?;
    let recipe = recipe(args)?;
    let frame = catalog(None)?
        .resolve(&recipe.size)
        .map_err(|e| e.to_string())?;
    let mask_path = mask_path(&args.output)?;
    // Only to fail before the slow work; `write_new` is what never overwrites.
    refuse_missing_folder(&args.output)?;
    refuse_existing(&args.output)?;
    if recipe.mode != Mode::Whole {
        refuse_existing(&mask_path)?;
    }

    let (image, icc) = load_rgb(&args.input).map_err(|e| e.to_string())?;
    let (mut segmenter, mut inpainter) = lazy_models(args.models.clone(), args.runtime.clone());
    let edited = photo_editor_imaging::run(image, &recipe, frame, &mut segmenter, &mut inpainter)
        .map_err(|e| e.to_string())?;

    write_pair(&args.output, &mask_path, &edited, png, icc)?;
    if edited.cuts_people {
        eprintln!("warning: the crop cuts part of the people; try --center or --mode whole");
    }
    println!("{}", args.output.display());
    Ok(())
}

fn recipe(args: &Args) -> Result<Recipe, String> {
    let mut recipe = match &args.recipe {
        None => Recipe::default(),
        Some(path) => {
            let fail = |e: String| format!("{}: {e}", path.display());
            let text = fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
            serde_json::from_str(&text).map_err(|e| fail(e.to_string()))?
        }
    };
    if let Some(size) = &args.size {
        recipe.size.clone_from(size);
    }
    recipe.mode = args.mode.unwrap_or(recipe.mode);
    recipe.blur = args.blur.unwrap_or(recipe.blur);
    recipe.center = args.center.or(recipe.center);
    replace(&mut recipe.people_boxes, &args.person);
    replace(&mut recipe.background, &args.background);
    replace(&mut recipe.front, &args.front);
    replace(&mut recipe.calm, &args.calm);
    replace(&mut recipe.erase, &args.erase);
    recipe.light |= args.light;
    recipe.haze |= args.haze;
    recipe.glare |= args.glare;
    recipe.detail |= args.detail;
    Ok(recipe)
}

fn replace<T: Clone>(target: &mut Vec<T>, given: &[T]) {
    if !given.is_empty() {
        *target = given.to_vec();
    }
}

fn parse_mode(text: &str) -> Result<Mode, String> {
    match text {
        "normal" => Ok(Mode::Normal),
        "natural" => Ok(Mode::Natural),
        "whole" => Ok(Mode::Whole),
        _ => Err("use normal, natural or whole".to_owned()),
    }
}

fn parse_box(text: &str) -> Result<Rect, String> {
    let fail = || "use x0,y0,x1,y1".to_owned();
    let values: Vec<u32> = text
        .split(',')
        .map(|v| v.parse().map_err(|_| fail()))
        .collect::<Result<_, _>>()?;
    match values[..] {
        [x0, y0, x1, y1] => Ok(Rect { x0, y0, x1, y1 }),
        _ => Err(fail()),
    }
}

/// The number of points and their place are checked with the recipe.
fn parse_polygon(text: &str) -> Result<Polygon, String> {
    let fail = || "use x,y,x,y,x,y[,...]".to_owned();
    let values: Vec<i32> = text
        .split(',')
        .map(|v| v.parse().map_err(|_| fail()))
        .collect::<Result<_, _>>()?;
    if !values.len().is_multiple_of(2) {
        return Err(fail());
    }
    Ok(Polygon(values.chunks(2).map(|p| (p[0], p[1])).collect()))
}

fn is_png(path: &Path) -> Result<bool, String> {
    let extension = path.extension().unwrap_or_default().to_ascii_lowercase();
    match extension.to_str() {
        Some("png") => Ok(true),
        Some("jpg" | "jpeg") => Ok(false),
        _ => Err(format!("{}: use .jpg or .png", path.display())),
    }
}

fn mask_path(output: &Path) -> Result<PathBuf, String> {
    let mut name = output
        .file_stem()
        .map(OsString::from)
        .ok_or_else(|| format!("{}: not a file name", output.display()))?;
    name.push("-mascara.png");
    Ok(output.with_file_name(name))
}

fn refuse_existing(path: &Path) -> Result<(), String> {
    // Not `exists`: a dangling link is in the way too.
    match path.symlink_metadata() {
        Ok(_) => Err(format!("{}: already exists", path.display())),
        Err(_) => Ok(()),
    }
}

fn refuse_missing_folder(output: &Path) -> Result<(), String> {
    // A bare file name has an empty parent: the current folder.
    match output.parent() {
        Some(folder) if !folder.as_os_str().is_empty() && !folder.is_dir() => {
            Err(format!("{}: its folder does not exist", output.display()))
        }
        _ => Ok(()),
    }
}

/// Writes the photo and its mask, or neither.
fn write_pair(
    output: &Path,
    mask_path: &Path,
    edited: &Output,
    png: bool,
    icc: Option<Vec<u8>>,
) -> Result<(), String> {
    let format = if png { Format::Png } else { Format::Jpeg };
    let photo =
        encode_photo(edited, format, icc).map_err(|e| format!("{}: {e}", output.display()))?;
    let mask = encode_mask(edited).map_err(|e| format!("{}: {e}", mask_path.display()))?;

    write_new(output, &photo)?;
    let Some(mask) = mask else {
        return Ok(());
    };
    write_new(mask_path, &mask).inspect_err(|_| {
        // Best effort: the mask error is the one worth reporting.
        let _ = fs::remove_file(output);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, RgbImage};

    #[test]
    fn a_mask_that_cannot_be_written_leaves_no_photo() {
        let dir = tempfile::TempDir::new().unwrap();
        let out = dir.path().join("a.png");
        let mask_path = mask_path(&out).unwrap();
        fs::write(&mask_path, "keep me").unwrap();
        let edited = Output {
            image: RgbImage::new(3, 2),
            mask: Some(GrayImage::new(3, 2)),
            dpi: 300.0,
            cuts_people: false,
        };

        let error = write_pair(&out, &mask_path, &edited, true, None).unwrap_err();

        assert!(error.contains("a-mascara.png"), "{error}");
        assert!(!out.exists());
        assert_eq!(fs::read(&mask_path).unwrap(), b"keep me");

        fs::remove_file(&mask_path).unwrap();
        write_pair(&out, &mask_path, &edited, true, None).unwrap();
        let mask = image::open(&mask_path).unwrap();
        assert_eq!((mask.color(), mask.width()), (image::ColorType::L8, 3));
    }

    #[test]
    fn boxes_need_four_numbers() {
        let parsed = parse_box("1,2,3,4").unwrap();
        assert_eq!((parsed.x0, parsed.y1), (1, 4));
        for bad in ["1,2,3", "1,2,3,4,5", "-1,2,3,4", ""] {
            assert!(parse_box(bad).is_err(), "{bad}");
        }
    }
}
