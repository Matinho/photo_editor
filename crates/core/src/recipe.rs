use serde::Deserialize;
use thiserror::Error;

const MAX_BLUR: u32 = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Normal,
    Natural,
    Whole,
}

/// Pixel box, half-open: `x1` and `y1` are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

/// Area outlined by its vertices, in pixels.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Polygon(pub Vec<(i32, i32)>);

/// How to edit one photo. Coordinates refer to the original image.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recipe {
    pub mode: Mode,
    /// Frame size name, resolved by the size catalog.
    pub size: String,
    pub blur: u32,
    /// Horizontal centre of the crop.
    pub center: Option<u32>,
    pub people_boxes: Vec<Rect>,
    pub background: Vec<Polygon>,
    pub front: Vec<Polygon>,
    pub calm: Vec<Polygon>,
    pub erase: Vec<Polygon>,
    pub light: bool,
    pub haze: bool,
    pub glare: bool,
    pub detail: bool,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            mode: Mode::Normal,
            size: "10x15".to_owned(),
            blur: 14,
            center: None,
            people_boxes: Vec::new(),
            background: Vec::new(),
            front: Vec::new(),
            calm: Vec::new(),
            erase: Vec::new(),
            light: false,
            haze: false,
            glare: false,
            detail: false,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RecipeError {
    #[error("blur {0} is above {MAX_BLUR}")]
    Blur(u32),
    #[error("center {0} is outside the image")]
    Center(u32),
    #[error("box {},{},{},{} is empty or outside the image", .0.x0, .0.y0, .0.x1, .0.y1)]
    Box(Rect),
    #[error("an area needs at least 3 points")]
    TooFewPoints,
    #[error("point ({0}, {1}) is outside the image")]
    Point(i32, i32),
}

impl Recipe {
    /// Checks the recipe against an image of `width` x `height` pixels.
    /// Areas may reach the right and bottom edges (`x == width`).
    pub fn validate(&self, width: u32, height: u32) -> Result<(), RecipeError> {
        if self.blur > MAX_BLUR {
            return Err(RecipeError::Blur(self.blur));
        }
        if let Some(center) = self.center.filter(|&c| c > width) {
            return Err(RecipeError::Center(center));
        }
        let bad_box = |r: &&Rect| r.x0 >= r.x1 || r.y0 >= r.y1 || r.x1 > width || r.y1 > height;
        if let Some(r) = self.people_boxes.iter().find(bad_box) {
            return Err(RecipeError::Box(*r));
        }
        let inside = |v: i32, max: u32| u32::try_from(v).is_ok_and(|v| v <= max);
        let polygons = [&self.background, &self.front, &self.calm, &self.erase];
        for Polygon(points) in polygons.into_iter().flatten() {
            if points.len() < 3 {
                return Err(RecipeError::TooFewPoints);
            }
            if let Some(&(x, y)) = points
                .iter()
                .find(|&&(x, y)| !inside(x, width) || !inside(y, height))
            {
                return Err(RecipeError::Point(x, y));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipe_defaults_from_empty_json() {
        let r: Recipe = serde_json::from_str("{}").unwrap();
        assert_eq!(r, Recipe::default());
        assert_eq!(
            (r.mode, r.size.as_str(), r.blur, r.center),
            (Mode::Normal, "10x15", 14, None)
        );
        assert!(r.people_boxes.is_empty() && r.background.is_empty() && r.front.is_empty());
        assert!(r.calm.is_empty() && r.erase.is_empty());
        assert!(!(r.light || r.haze || r.glare || r.detail));
        assert_eq!(r.validate(100, 80), Ok(()));
    }

    #[test]
    fn recipe_accepts_areas_up_to_the_image_edges() {
        let r: Recipe = serde_json::from_str(
            r#"{"mode":"whole","blur":50,"center":100,
                "people_boxes":[{"x0":0,"y0":0,"x1":100,"y1":80}],
                "erase":[[[0,0],[100,0],[100,80]]]}"#,
        )
        .unwrap();
        assert_eq!(r.mode, Mode::Whole);
        assert_eq!(r.validate(100, 80), Ok(()));
    }

    #[test]
    fn a_bad_box_is_shown_as_the_person_flag_takes_it() {
        let bad = Rect {
            x0: 5,
            y0: 0,
            x1: 101,
            y1: 80,
        };
        assert_eq!(
            RecipeError::Box(bad).to_string(),
            "box 5,0,101,80 is empty or outside the image"
        );
    }

    #[test]
    fn recipe_rejects_unknown_fields_and_bad_areas() {
        for json in [
            r#"{"blurr":1}"#,
            r#"{"people_boxes":[{"x0":0,"y0":0,"x1":1,"y1":1,"z":1}]}"#,
            r#"{"mode":"other"}"#,
        ] {
            assert!(serde_json::from_str::<Recipe>(json).is_err(), "{json}");
        }
        for json in [
            r#"{"blur":51}"#,
            r#"{"center":101}"#,
            r#"{"people_boxes":[{"x0":0,"y0":0,"x1":101,"y1":80}]}"#,
            r#"{"people_boxes":[{"x0":0,"y0":0,"x1":100,"y1":81}]}"#,
            r#"{"people_boxes":[{"x0":5,"y0":0,"x1":5,"y1":80}]}"#,
            r#"{"people_boxes":[{"x0":0,"y0":9,"x1":5,"y1":8}]}"#,
            r#"{"background":[[[0,0],[1,1]]]}"#,
            r#"{"front":[[[0,0],[101,0],[1,1]]]}"#,
            r#"{"calm":[[[0,0],[1,81],[1,1]]]}"#,
            r#"{"erase":[[[-1,0],[1,0],[1,1]]]}"#,
        ] {
            let r: Recipe = serde_json::from_str(json).unwrap();
            assert!(r.validate(100, 80).is_err(), "{json}");
        }
    }
}
