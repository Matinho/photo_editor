use std::collections::HashMap;

use serde::Deserialize;
use thiserror::Error;

/// Frame size in millimetres, always `width_mm <= height_mm`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSize {
    pub width_mm: f32,
    pub height_mm: f32,
}

#[derive(Debug, Error)]
pub enum SizeError {
    #[error("invalid size catalog: {0}")]
    Catalog(#[from] toml::de::Error),
    #[error("invalid size '{0}': use a catalog name or WIDTHxHEIGHT in cm")]
    Invalid(String),
}

#[derive(Deserialize)]
struct CatalogFile {
    sizes: HashMap<String, [f32; 2]>,
}

/// Named frame sizes, loaded from TOML with dimensions in cm.
#[derive(Debug)]
pub struct SizeCatalog {
    sizes: HashMap<String, FrameSize>,
}

impl SizeCatalog {
    pub fn from_toml(source: &str) -> Result<Self, SizeError> {
        let file: CatalogFile = toml::from_str(source)?;
        let sizes = file
            .sizes
            .into_iter()
            .map(|(name, [a, b])| match frame_from_cm(a, b) {
                Some(size) => Ok((name, size)),
                None => Err(SizeError::Invalid(name)),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { sizes })
    }

    /// Catalog names, sorted.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<_> = self.sizes.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Looks up a catalog name, otherwise parses a custom `AxB` size in cm.
    pub fn resolve(&self, name: &str) -> Result<FrameSize, SizeError> {
        self.sizes
            .get(name)
            .copied()
            .or_else(|| parse_custom(name))
            .ok_or_else(|| SizeError::Invalid(name.to_owned()))
    }
}

fn parse_custom(name: &str) -> Option<FrameSize> {
    let (a, b) = name.split_once('x')?;
    frame_from_cm(a.parse().ok()?, b.parse().ok()?)
}

fn frame_from_cm(a: f32, b: f32) -> Option<FrameSize> {
    let (a, b) = (a * 10.0, b * 10.0);
    // Checked after scaling so a huge input cannot overflow to infinity.
    let valid = |mm: f32| mm.is_finite() && mm > 0.0;
    (valid(a) && valid(b)).then(|| FrameSize {
        width_mm: a.min(b),
        height_mm: a.max(b),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "[sizes]\n\"10x15\" = [10, 15]\n\"13x18\" = [13, 18]\n";

    #[test]
    fn resolves_catalog_and_custom_sizes() {
        let c = SizeCatalog::from_toml(TOML).unwrap();
        assert_eq!(
            c.resolve("10x15").unwrap(),
            FrameSize {
                width_mm: 100.0,
                height_mm: 150.0
            }
        );
        assert_eq!(
            c.resolve("15x9").unwrap(),
            FrameSize {
                width_mm: 90.0,
                height_mm: 150.0
            }
        );
    }

    #[test]
    fn rejects_invalid_sizes() {
        let c = SizeCatalog::from_toml(TOML).unwrap();
        for bad in ["", "10", "0x15", "-1x5", "axb", "NaNx3", "infx3"] {
            assert!(c.resolve(bad).is_err(), "{bad}");
        }
        assert!(SizeCatalog::from_toml("[sizes]\n\"x\" = [0, 1]").is_err());
    }

    #[test]
    fn shipped_catalog_has_the_default_sizes() {
        let c = SizeCatalog::from_toml(include_str!("../../../frame-sizes.toml")).unwrap();
        assert_eq!(c.names(), ["10x15", "13x18", "15x20"]);
    }
}
