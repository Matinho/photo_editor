use crate::{FrameSize, Rect};

/// Air kept above the heads, as a fraction of the crop height.
const HEADROOM: f64 = 0.1;

/// Largest box with the frame's proportion, in the image's orientation, inside
/// the image and centred on `people` (or on `center`).
pub fn crop_box(image: (u32, u32), people: Rect, frame: FrameSize, center: Option<u32>) -> Rect {
    let (width, height) = image;
    let (short, long) = (f64::from(frame.width_mm), f64::from(frame.height_mm));
    let ratio = if width >= height {
        long / short
    } else {
        short / long
    };
    let w = width.min((f64::from(height) * ratio).round_ties_even() as u32);
    let h = height.min((f64::from(width) / ratio).round_ties_even() as u32);
    let middle = center.map_or((i64::from(people.x0) + i64::from(people.x1)) / 2, i64::from);
    let left = middle - i64::from(w / 2);
    let top = i64::from(people.y0) - (f64::from(h) * HEADROOM).round_ties_even() as i64;
    let x0 = left.clamp(0, i64::from(width - w)) as u32;
    let y0 = top.clamp(0, i64::from(height - h)) as u32;
    Rect {
        x0,
        y0,
        x1: x0 + w,
        y1: y0 + h,
    }
}

/// Whether the crop loses part of the people at the sides or the top.
/// The bottom is ignored: a body leaving the frame there is expected.
pub fn cuts(crop: Rect, people: Rect) -> bool {
    people.x0 < crop.x0 || people.x1 > crop.x1 || people.y0 < crop.y0
}

#[cfg(test)]
mod tests {
    use super::*;

    const F10X15: FrameSize = FrameSize {
        width_mm: 100.0,
        height_mm: 150.0,
    };

    fn rect(x0: u32, y0: u32, x1: u32, y1: u32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn crop_3_by_2_keeps_headroom() {
        let got = crop_box((1280, 960), rect(60, 188, 1280, 960), F10X15, None);
        assert_eq!(got, rect(0, 103, 1280, 956));
    }

    #[test]
    fn crop_2_by_3_stays_inside() {
        let got = crop_box((900, 1600), rect(500, 100, 900, 1600), F10X15, None);
        assert_eq!((got.x1 - got.x0, got.y1 - got.y0), (900, 1350));
        assert!(got.x1 <= 900 && got.y1 <= 1600);
    }

    #[test]
    fn crop_follows_a_manual_center() {
        let got = crop_box((1600, 900), rect(0, 0, 1600, 900), F10X15, Some(700));
        assert_eq!(got.x0, 25);
        let far = crop_box((1600, 900), rect(0, 0, 1600, 900), F10X15, Some(u32::MAX));
        assert_eq!(far.x1, 1600);
    }

    #[test]
    fn crop_uses_the_frame_ratio() {
        let frame = FrameSize {
            width_mm: 130.0,
            height_mm: 180.0,
        };
        let got = crop_box((2000, 2000), rect(0, 0, 2000, 2000), frame, None);
        assert_eq!((got.x1 - got.x0, got.y1 - got.y0), (2000, 1444));
    }

    #[test]
    fn cuts_reports_sides_and_top_but_not_the_bottom() {
        let crop = rect(10, 10, 90, 90);
        assert!(!cuts(crop, rect(10, 10, 90, 100)));
        for people in [
            rect(9, 10, 90, 90),
            rect(10, 9, 90, 90),
            rect(10, 10, 91, 90),
        ] {
            assert!(cuts(crop, people), "{people:?}");
        }
    }
}
