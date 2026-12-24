//! Compares each pixel operation with Pillow's output (see fixtures/generate.py).

use std::path::Path;

use image::{GrayImage, RgbImage};
use photo_editor_core::Polygon;
use photo_editor_imaging::{
    composite, curve, gaussian, max_filter, min_filter, polygons_mask, unsharp,
};

const MAX_MEAN_DIFFERENCE: f64 = 2.0;

fn open(name: &str) -> image::DynamicImage {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.png"));
    image::open(path).unwrap()
}

fn input() -> RgbImage {
    open("input").into_rgb8()
}

fn mask() -> GrayImage {
    open("mask").into_luma8()
}

fn assert_parity(name: &str, ours: &[u8], theirs: &[u8]) {
    assert_eq!(ours.len(), theirs.len(), "{name}");
    let diffs = ours.iter().zip(theirs).map(|(a, b)| a.abs_diff(*b));
    let mean = diffs.clone().map(f64::from).sum::<f64>() / ours.len() as f64;
    let max = diffs.max().unwrap_or(0);
    println!("{name}: mean {mean:.4}, max {max}");
    assert!(mean <= MAX_MEAN_DIFFERENCE, "{name}: mean {mean}");
}

fn assert_rgb(name: &str, ours: RgbImage) {
    assert_parity(name, &ours, &open(name).into_rgb8());
}

fn assert_gray(name: &str, ours: GrayImage) {
    assert_parity(name, &ours, &open(name).into_luma8());
}

#[test]
fn curve_matches_pillow() {
    type Points = &'static [(u8, u8)];
    let curves: [(&str, Points); 4] = [
        (
            "haze",
            &[(0, 0), (40, 26), (128, 122), (220, 205), (255, 246)],
        ),
        (
            "glare",
            &[(0, 0), (60, 50), (130, 92), (190, 126), (255, 168)],
        ),
        (
            "natural",
            &[(0, 6), (64, 66), (128, 118), (200, 170), (255, 220)],
        ),
        ("calm", &[(0, 28), (128, 124), (255, 222)]),
    ];
    for (name, points) in curves {
        assert_rgb(&format!("curve_{name}"), curve(&input(), points));
    }
}

#[test]
fn curve_with_every_level_matches_gamma_and_dimming() {
    let table = |f: fn(f64) -> f64| -> Vec<(u8, u8)> {
        (0..=255u8)
            .map(|v| (v, f(f64::from(v)).round_ties_even() as u8))
            .collect()
    };
    let gamma = table(|v| 255.0 * (v / 255.0).powf(0.9));
    assert_rgb("gamma", curve(&input(), &gamma));
    assert_rgb("dim", curve(&input(), &table(|v| v * 0.86)));
}

#[test]
fn gaussian_matches_pillow() {
    for radius in ["1.2", "2", "4.7", "14", "42"] {
        let ours = gaussian(&input(), radius.parse().unwrap());
        assert_rgb(&format!("gaussian_{radius}"), ours);
    }
    assert_gray("gaussian_mask", gaussian(&mask(), 2.5));
}

#[test]
fn unsharp_matches_pillow() {
    assert_rgb("unsharp_1.2", unsharp(&input(), 1.2, 70, 2));
    assert_rgb("unsharp_2", unsharp(&input(), 2.0, 90, 2));
}

#[test]
fn rank_filters_match_pillow() {
    assert_gray("max_5", max_filter(&mask(), 5));
    assert_gray("max_9", max_filter(&mask(), 9));
    assert_gray("min_7", min_filter(&mask(), 7));
}

#[test]
fn composite_takes_top_where_the_mask_is_white() {
    let top = RgbImage::from_pixel(3, 1, image::Rgb([200, 100, 0]));
    let bottom = RgbImage::from_pixel(3, 1, image::Rgb([0, 100, 250]));
    let mask = GrayImage::from_raw(3, 1, vec![0, 255, 51]).unwrap();
    let out = composite(&top, &bottom, &mask);
    assert_eq!(out.as_raw(), &[0, 100, 250, 200, 100, 0, 40, 100, 200]);
}

#[test]
fn composite_matches_pillow() {
    let blurred = gaussian(&input(), 4.0);
    assert_rgb("composite", composite(&input(), &blurred, &mask()));
}

fn polygon(points: &[(i32, i32)]) -> Polygon {
    Polygon(points.to_vec())
}

#[test]
fn polygons_mask_fills_inside_and_edges_only() {
    let square = polygon(&[(1, 1), (3, 1), (3, 2), (1, 2)]);
    let out = polygons_mask((5, 4), &[square]);
    #[rustfmt::skip]
    let expected = [
        0, 0, 0, 0, 0,
        0, 255, 255, 255, 0,
        0, 255, 255, 255, 0,
        0, 0, 0, 0, 0,
    ];
    assert_eq!(out.as_raw(), &expected);
}

#[test]
fn polygons_mask_clips_to_the_image_and_accepts_none() {
    assert!(polygons_mask((4, 4), &[]).iter().all(|&v| v == 0));
    let whole = polygon(&[(-5, -5), (9, -5), (9, 9), (-5, 9)]);
    assert!(polygons_mask((4, 4), &[whole]).iter().all(|&v| v == 255));
}

#[test]
fn polygons_mask_matches_pillow() {
    let polygons = [
        polygon(&[(2, 2), (14, 2), (14, 12), (2, 12)]),
        polygon(&[(20, 3), (45, 9), (30, 14), (44, 29), (18, 25)]),
        polygon(&[(0, 31), (9, 17), (16, 31)]),
        polygon(&[(48, 0), (48, 7), (37, 0)]),
    ];
    assert_gray("polygons", polygons_mask((48, 32), &polygons));
}
