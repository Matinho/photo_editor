//! Turns a recipe into an edited photo. The order of the effects lives here.

use image::imageops::{self, FilterType};
use image::{GrayImage, ImageBuffer, Pixel, RgbImage};
use photo_editor_core::{
    crop_box, cuts, FrameSize, Inpainter, Mode, Polygon, PortError, Recipe, RecipeError, Rect,
    Segmenter,
};
use thiserror::Error;

use crate::source::MAX_PIXELS;
use crate::{
    blur_background, bounds, composite, curve, drop_loose_blobs, erase, fit_whole,
    force_background, gaussian, min_filter, people_mask, polygons_mask, unsharp,
};

const PRINT_DPI: f32 = 300.0;

/// What an effect needs besides the image.
pub struct Context<'a> {
    pub mask: &'a GrayImage,
}

/// One pure effect.
pub trait Step {
    fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage;
}

#[derive(Debug)]
pub struct Output {
    pub image: RgbImage,
    pub mask: Option<GrayImage>,
    pub dpi: f32,
    pub cuts_people: bool,
}

#[derive(Debug, Error)]
pub enum EditError {
    #[error(transparent)]
    Recipe(#[from] RecipeError),
    #[error("model failed: {0}")]
    Model(#[from] PortError),
    #[error("no people found in the photo")]
    NoPeople,
    #[error("the image or the frame size leaves nothing printable")]
    Size,
}

/// Edits `image` as the recipe says, for a print in a frame of size `frame`.
pub fn run(
    image: RgbImage,
    recipe: &Recipe,
    frame: FrameSize,
    segmenter: &mut dyn Segmenter,
    inpainter: &mut dyn Inpainter,
) -> Result<Output, EditError> {
    let (width, height) = image.dimensions();
    recipe.validate(width, height)?;
    let size = print_size(frame, width >= height)?;
    if width == 0 || height == 0 {
        return Err(EditError::Size);
    }
    let image = erase(&image, &recipe.erase, inpainter)?;
    if recipe.mode == Mode::Whole {
        return Ok(Output {
            image: fit_whole(&sharpen(&image), size),
            mask: None,
            dpi: PRINT_DPI,
            cuts_people: false,
        });
    }

    let mask = people_mask(&image, &recipe.people_boxes, segmenter)?;
    let mask = drop_loose_blobs(&force_background(&mask, &recipe.background));
    let people = bounds(&mask).ok_or(EditError::NoPeople)?;
    let area = crop_box((width, height), people, frame, recipe.center);
    if area.x0 == area.x1 || area.y0 == area.y1 {
        return Err(EditError::Size);
    }
    let cuts_people = cuts(area, people);

    if recipe.mode == Mode::Natural {
        // the model rarely answers exactly 255, and people must stay untouched
        let mut solid = mask;
        solid
            .pixels_mut()
            .filter(|p| p[0] >= 250)
            .for_each(|p| p[0] = 255);
        let step = Natural {
            radius: recipe.blur,
            front: &recipe.front,
            calm: &recipe.calm,
        };
        let edited = step.apply(image, &Context { mask: &solid });
        // not resampled: the dpi says how large the crop prints
        let cropped = crop(&edited, area);
        let dpi = cropped.width() as f32 / size.0 as f32 * PRINT_DPI;
        return Ok(Output {
            image: cropped,
            mask: Some(crop(&solid, area)),
            dpi,
            cuts_people,
        });
    }

    let context = Context { mask: &mask };
    let edited = normal_steps(recipe)
        .iter()
        .fold(image, |image, step| step.apply(image, &context));
    let mut printed = resize(&crop(&edited, area), size);
    // sharpening before a big downscale is mostly lost, so repeat it at print size
    if recipe.detail {
        printed = unsharp(&printed, 2.0, 90, 2);
    }
    Ok(Output {
        image: printed,
        mask: Some(resize(&crop(&mask, area), size)),
        dpi: PRINT_DPI,
        cuts_people,
    })
}

/// The effects of the normal mode, in order.
fn normal_steps(recipe: &Recipe) -> Vec<Box<dyn Step>> {
    let mut steps: Vec<Box<dyn Step>> = vec![Box::new(Sharpen)];
    if recipe.blur > 0 {
        steps.push(Box::new(Blur(recipe.blur)));
    }
    if recipe.light {
        steps.push(Box::new(Relight));
    }
    if recipe.haze {
        steps.push(Box::new(RemoveHaze));
    }
    if recipe.glare {
        steps.push(Box::new(TameLight));
    }
    steps
}

/// Pixels of the frame at `PRINT_DPI`, in the photo's orientation.
fn print_size(frame: FrameSize, landscape: bool) -> Result<(u32, u32), EditError> {
    let pixels = |mm: f32| (f64::from(mm) / 25.4 * f64::from(PRINT_DPI)).round() as u32;
    let (short, long) = (pixels(frame.width_mm), pixels(frame.height_mm));
    if short == 0 || u64::from(short).saturating_mul(u64::from(long)) > MAX_PIXELS {
        return Err(EditError::Size);
    }
    Ok(if landscape {
        (long, short)
    } else {
        (short, long)
    })
}

fn crop<P: Pixel<Subpixel = u8> + 'static>(
    image: &ImageBuffer<P, Vec<u8>>,
    r: Rect,
) -> ImageBuffer<P, Vec<u8>> {
    imageops::crop_imm(image, r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0).to_image()
}

// shortcut: `image`'s Lanczos3, close to Pillow's but not bit-exact
fn resize<P: Pixel<Subpixel = u8> + 'static>(
    image: &ImageBuffer<P, Vec<u8>>,
    (width, height): (u32, u32),
) -> ImageBuffer<P, Vec<u8>> {
    imageops::resize(image, width, height, FilterType::Lanczos3)
}

fn sharpen(image: &RgbImage) -> RgbImage {
    unsharp(image, 1.2, 70, 2)
}

/// Curve with one point per level, for shapes that are not piecewise linear.
fn tone(image: &RgbImage, f: impl Fn(f64) -> f64) -> RgbImage {
    let points: Vec<(u8, u8)> = (0..=255)
        .map(|v| (v, f(f64::from(v)).round_ties_even() as u8))
        .collect();
    curve(image, &points)
}

struct Sharpen;

impl Step for Sharpen {
    fn apply(&self, image: RgbImage, _: &Context) -> RgbImage {
        sharpen(&image)
    }
}

struct Blur(u32);

impl Step for Blur {
    fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage {
        blur_background(&image, ctx.mask, self.0)
    }
}

/// Opens up the people a little and pulls down glare around them.
struct Relight;

impl Step for Relight {
    fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage {
        let people = tone(&image, |v| 255.0 * (v / 255.0).powf(0.9));
        let around = tone(&image, |v| v * 0.86);
        let soft = gaussian(ctx.mask, image.width() as f32 / 200.0);
        composite(&people, &around, &soft)
    }
}

/// One curve everywhere: deeper blacks, softer highlights.
struct RemoveHaze;

impl Step for RemoveHaze {
    fn apply(&self, image: RgbImage, _: &Context) -> RgbImage {
        curve(
            &image,
            &[(0, 0), (40, 26), (128, 122), (220, 205), (255, 246)],
        )
    }
}

/// Strong backlight: dims around the people and leaves them as shot.
struct TameLight;

impl Step for TameLight {
    fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage {
        let around = curve(
            &image,
            &[(0, 0), (60, 50), (130, 92), (190, 126), (255, 168)],
        );
        let inside = gaussian(&min_filter(ctx.mask, 7), image.width() as f32 / 600.0);
        composite(&image, &around, &inside)
    }
}

/// Softer, dimmer background and calmer `calm` areas; people keep their
/// original pixels. `front` areas (a table, say) are not background.
struct Natural<'a> {
    radius: u32,
    front: &'a [Polygon],
    calm: &'a [Polygon],
}

impl Step for Natural<'_> {
    fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage {
        let blurred = (self.radius > 0).then(|| blur_background(&image, ctx.mask, self.radius));
        let background = curve(
            blurred.as_ref().unwrap_or(&image),
            &[(0, 6), (64, 66), (128, 118), (200, 170), (255, 220)],
        );
        let size = image.dimensions();
        let keep = gaussian(
            &polygons_mask(size, self.front),
            image.width() as f32 / 300.0,
        );
        let result = composite(&image, &background, &keep);
        let softer = curve(&image, &[(0, 28), (128, 124), (255, 222)]);
        let calm = gaussian(&polygons_mask(size, self.calm), 2.0);
        let result = composite(&softer, &result, &calm);
        composite(&image, &result, ctx.mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{imageops, Luma, Rgb};
    use photo_editor_core::{Mode, Polygon, Rect, RgbView};

    const FRAME: FrameSize = FrameSize {
        width_mm: 100.0,
        height_mm: 150.0,
    };

    /// Answers every segmentation with one value inside `person`.
    struct Person {
        person: Rect,
        value: u8,
        calls: usize,
    }

    impl Segmenter for Person {
        fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError> {
            self.calls += 1;
            let p = self.person;
            Ok((0..image.height)
                .flat_map(|y| (0..image.width).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let inside = (p.x0..p.x1).contains(&x) && (p.y0..p.y1).contains(&y);
                    if inside {
                        self.value
                    } else {
                        0
                    }
                })
                .collect())
        }
    }

    struct Unused;

    impl Segmenter for Unused {
        fn segment(&mut self, _: &RgbView) -> Result<Vec<u8>, PortError> {
            panic!("segmenter called")
        }
    }

    impl Inpainter for Unused {
        fn fill(&mut self, _: &RgbView, _: &[u8]) -> Result<Vec<u8>, PortError> {
            panic!("inpainter called")
        }
    }

    struct Broken;

    impl Segmenter for Broken {
        fn segment(&mut self, _: &RgbView) -> Result<Vec<u8>, PortError> {
            Err(PortError("down".to_owned()))
        }
    }

    struct Red;

    impl Inpainter for Red {
        fn fill(&mut self, _: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError> {
            Ok([255, 0, 0].repeat(hole.len()))
        }
    }

    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    fn square(x0: i32, y0: i32, x1: i32, y1: i32) -> Polygon {
        Polygon(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    fn noise(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let v = (x * 7919 + y * 104_729 + x * y * 31) % 251;
            Rgb([v as u8, (v * 3 % 256) as u8, (255 - v) as u8])
        })
    }

    fn person(person: Rect) -> Person {
        Person {
            person,
            value: 255,
            calls: 0,
        }
    }

    fn edit(image: RgbImage, recipe: &Recipe, area: Rect) -> Output {
        run(image, recipe, FRAME, &mut person(area), &mut Unused).unwrap()
    }

    fn scene(recipe: &Recipe) -> Output {
        edit(noise(400, 300), recipe, rect(100, 80, 300, 300))
    }

    /// Mean difference between horizontal neighbours.
    fn edges(image: &RgbImage, area: Rect) -> f64 {
        let mut total = 0u64;
        for y in area.y0..area.y1 {
            for x in area.x0 + 1..area.x1 {
                total += u64::from(image.get_pixel(x, y)[0].abs_diff(image.get_pixel(x - 1, y)[0]));
            }
        }
        total as f64 / f64::from((area.x1 - area.x0 - 1) * (area.y1 - area.y0))
    }

    fn part(image: &RgbImage, r: Rect) -> RgbImage {
        imageops::crop_imm(image, r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0).to_image()
    }

    #[test]
    fn normal_mode_writes_print_size_at_300_dpi() {
        let out = scene(&Recipe::default());
        assert_eq!(out.image.dimensions(), (1772, 1181));
        assert_eq!(out.mask.unwrap().dimensions(), (1772, 1181));
        assert_eq!((out.dpi, out.cuts_people), (300.0, false));
    }

    #[test]
    fn vertical_photo_gets_a_vertical_print() {
        let out = edit(noise(300, 400), &Recipe::default(), rect(50, 80, 250, 400));
        assert_eq!(out.image.dimensions(), (1181, 1772));
    }

    #[test]
    fn natural_keeps_people_pixels_and_native_size() {
        let recipe = Recipe {
            mode: Mode::Natural,
            blur: 3,
            ..Recipe::default()
        };
        // the model rarely answers exactly 255
        let mut model = Person {
            value: 253,
            ..person(rect(100, 80, 300, 300))
        };
        let image = noise(400, 300);
        let out = run(image.clone(), &recipe, FRAME, &mut model, &mut Unused).unwrap();
        assert_eq!(out.image.dimensions(), (400, 267));
        assert!((out.dpi - 400.0 / 1772.0 * 300.0).abs() < 0.01);
        // headroom asks for row 53, but the crop must stay inside: it starts at 33
        let before = part(&image, rect(0, 33, 400, 300));
        let inside = rect(120, 60, 280, 200);
        assert_eq!(part(&out.image, inside), part(&before, inside));
        let corner = rect(0, 0, 60, 40);
        assert_ne!(part(&out.image, corner), part(&before, corner));
        let mask = out.mask.unwrap();
        assert_eq!(mask.dimensions(), (400, 267));
        assert_eq!(mask.get_pixel(200, 100), &Luma([255]));
    }

    #[test]
    fn front_stays_and_calm_is_softened() {
        let recipe = Recipe {
            mode: Mode::Natural,
            blur: 3,
            front: vec![square(0, 250, 99, 299)],
            calm: vec![square(0, 270, 40, 299)],
            ..Recipe::default()
        };
        let image = noise(400, 300);
        let out = scene(&recipe);
        let before = part(&image, rect(0, 33, 400, 300));
        let front = rect(60, 258 - 3, 90, 260);
        assert_eq!(part(&out.image, front), part(&before, front));
        let calm = rect(0, 255, 30, 260);
        assert_ne!(part(&out.image, calm), part(&before, calm));
    }

    #[test]
    fn blur_zero_keeps_background() {
        let sharpness = |blur| {
            let out = scene(&Recipe {
                blur,
                ..Recipe::default()
            });
            edges(&out.image, rect(0, 0, 300, 200))
        };
        assert!(sharpness(0) > sharpness(8) * 2.0);
    }

    #[test]
    fn detail_sharpens_at_print_size() {
        let image = imageops::blur(&noise(2400, 1600), 2.0);
        let sharpness = |detail| {
            let recipe = Recipe {
                blur: 0,
                detail,
                ..Recipe::default()
            };
            let out = edit(image.clone(), &recipe, rect(400, 400, 2000, 1600));
            edges(&out.image, rect(0, 0, 400, 400))
        };
        assert!(sharpness(true) > sharpness(false) * 1.2);
    }

    #[test]
    fn light_haze_and_glare_each_change_the_print() {
        let base = Recipe::default();
        let plain = scene(&base).image;
        for recipe in [
            Recipe {
                light: true,
                ..base.clone()
            },
            Recipe {
                haze: true,
                ..base.clone()
            },
            Recipe {
                glare: true,
                ..base.clone()
            },
        ] {
            assert_ne!(scene(&recipe).image, plain, "{recipe:?}");
        }
    }

    #[test]
    fn whole_mode_never_calls_the_segmenter() {
        let recipe = Recipe {
            mode: Mode::Whole,
            ..Recipe::default()
        };
        let out = run(noise(400, 300), &recipe, FRAME, &mut Unused, &mut Unused).unwrap();
        assert_eq!(out.image.dimensions(), (1772, 1181));
        assert!(out.mask.is_none() && !out.cuts_people);
        assert_eq!(out.dpi, 300.0);
    }

    #[test]
    fn erase_happens_before_everything_else() {
        let recipe = Recipe {
            mode: Mode::Whole,
            erase: vec![square(100, 100, 200, 200)],
            ..Recipe::default()
        };
        let image = RgbImage::from_pixel(400, 300, Rgb([10, 10, 10]));
        let out = run(image, &recipe, FRAME, &mut Unused, &mut Red).unwrap();
        let centre = out.image.get_pixel(150 * 1772 / 400, 150 * 1181 / 300);
        assert_eq!(centre, &Rgb([255, 0, 0]));
    }

    #[test]
    fn no_people_is_an_error() {
        let mut model = person(rect(0, 0, 0, 0));
        let result = run(
            noise(40, 30),
            &Recipe::default(),
            FRAME,
            &mut model,
            &mut Unused,
        );
        assert!(matches!(result, Err(EditError::NoPeople)));
        assert_eq!(model.calls, 1);
    }

    #[test]
    fn reports_a_cut_person() {
        let out = edit(noise(600, 300), &Recipe::default(), rect(0, 50, 600, 300));
        assert!(out.cuts_people);
    }

    #[test]
    fn invalid_recipe_calls_no_model() {
        let recipe = Recipe {
            erase: vec![square(0, 0, 500, 5)],
            ..Recipe::default()
        };
        let result = run(noise(40, 30), &recipe, FRAME, &mut Unused, &mut Unused);
        assert!(matches!(result, Err(EditError::Recipe(_))));
    }

    #[test]
    fn unprintable_sizes_are_errors_not_empty_images() {
        let frame = |width_mm, height_mm| FrameSize {
            width_mm,
            height_mm,
        };
        let area = rect(0, 0, 40, 30);
        // no printed pixels, an absurdly big print, and a crop thinner than a pixel
        for bad in [
            frame(0.01, 0.01),
            frame(10_000.0, 10_000.0),
            frame(1.0, 1000.0),
        ] {
            let image = noise(30, 40);
            let result = run(
                image,
                &Recipe::default(),
                bad,
                &mut person(area),
                &mut Unused,
            );
            assert!(matches!(result, Err(EditError::Size)), "{bad:?}");
        }
        let empty = RgbImage::new(0, 0);
        let result = run(empty, &Recipe::default(), FRAME, &mut Unused, &mut Unused);
        assert!(matches!(result, Err(EditError::Size)));
    }

    #[test]
    fn model_errors_are_returned() {
        let result = run(
            noise(40, 30),
            &Recipe::default(),
            FRAME,
            &mut Broken,
            &mut Unused,
        );
        assert!(matches!(result, Err(EditError::Model(_))));
    }
}
