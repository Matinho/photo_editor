use std::borrow::Cow;
use std::cell::OnceCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{GrayImage, ImageEncoder, RgbImage};
use photo_editor_core::{Inpainter, Mode, Polygon, PortError, Recipe, Rect, RgbView, Segmenter};
use photo_editor_imaging::{load_rgb, Output};
use photo_editor_models::{BirefNet, Lama, Runtime};

use crate::sheet::{catalog, write_new};

const CUTOUT_MODEL: &str = "birefnet-portrait.onnx";
const FILL_MODEL: &str = "lama_fp32.onnx";
const JPEG_QUALITY: u8 = 95;
const INCHES_PER_METRE: f32 = 39.3701;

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
    let models = Models {
        dir: args.models.as_deref(),
        library: args.runtime.as_deref(),
        runtime: OnceCell::new(),
    };
    let edited = photo_editor_imaging::run(
        image,
        &recipe,
        frame,
        &mut Cutout(&models, None),
        &mut Fill(&models, None),
    )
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

/// The runtime and the models, loaded only when an effect first needs them.
struct Models<'a> {
    dir: Option<&'a Path>,
    library: Option<&'a Path>,
    runtime: OnceCell<Runtime>,
}

impl Models<'_> {
    fn runtime_and_file(&self, name: &str) -> Result<(&Runtime, PathBuf), PortError> {
        let unset = |what: &str| PortError(format!("this edit needs a model: set {what}"));
        let dir = self
            .dir
            .ok_or_else(|| unset("--models or PHOTO_EDITOR_MODELS to the model folder"))?;
        let runtime = match self.runtime.get() {
            Some(runtime) => runtime,
            None => {
                let library = self
                    .library
                    .ok_or_else(|| unset("--runtime or ORT_DYLIB_PATH to ONNX Runtime"))?;
                let loaded = Runtime::load(library).map_err(|e| PortError(e.to_string()))?;
                self.runtime.get_or_init(|| loaded)
            }
        };
        Ok((runtime, dir.join(name)))
    }
}

struct Cutout<'a>(&'a Models<'a>, Option<BirefNet>);

impl Segmenter for Cutout<'_> {
    fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError> {
        let model = match &mut self.1 {
            Some(model) => model,
            empty => {
                let (runtime, file) = self.0.runtime_and_file(CUTOUT_MODEL)?;
                let model = BirefNet::open(runtime, &file).map_err(|e| PortError(e.to_string()))?;
                empty.insert(model)
            }
        };
        model.segment(image)
    }
}

struct Fill<'a>(&'a Models<'a>, Option<Lama>);

impl Inpainter for Fill<'_> {
    fn fill(&mut self, image: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError> {
        let model = match &mut self.1 {
            Some(model) => model,
            empty => {
                let (runtime, file) = self.0.runtime_and_file(FILL_MODEL)?;
                let model = Lama::open(runtime, &file).map_err(|e| PortError(e.to_string()))?;
                empty.insert(model)
            }
        };
        model.fill(image, hole)
    }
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
    let photo = if png {
        png_bytes(
            &edited.image,
            png::ColorType::Rgb,
            edited.image.dimensions(),
            edited.dpi,
            icc,
        )
    } else {
        jpeg_bytes(&edited.image, edited.dpi, icc)
    }
    .map_err(|e| format!("{}: {e}", output.display()))?;
    let mask = edited
        .mask
        .as_ref()
        .map(|mask: &GrayImage| {
            png_bytes(
                mask,
                png::ColorType::Grayscale,
                mask.dimensions(),
                edited.dpi,
                None,
            )
        })
        .transpose()
        .map_err(|e| format!("{}: {e}", mask_path.display()))?;

    write_new(output, &photo)?;
    let Some(mask) = mask else {
        return Ok(());
    };
    write_new(mask_path, &mask).inspect_err(|_| {
        // Best effort: the mask error is the one worth reporting.
        let _ = fs::remove_file(output);
    })
}

fn jpeg_bytes(image: &RgbImage, dpi: f32, icc: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    // This encoder samples every channel 1x1 (4:4:4).
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
    // JFIF stores whole dots per inch.
    encoder.set_pixel_density(PixelDensity::dpi(dpi.round() as u16));
    if let Some(icc) = icc {
        encoder.set_icc_profile(icc).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
