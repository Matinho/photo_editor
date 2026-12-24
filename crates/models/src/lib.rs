//! ONNX Runtime adapters for the model ports in `photo_editor_core`.

mod birefnet;
mod lama;
mod lazy;
mod runtime;

pub use birefnet::BirefNet;
pub use lama::Lama;
pub use lazy::{lazy_models, LazyInpainter, LazySegmenter};
pub use runtime::{ModelError, Runtime};

#[cfg(test)]
mod tests {
    use std::{env, path::PathBuf};

    use photo_editor_core::{Inpainter, RgbView, Segmenter};

    use super::*;

    /// Needs `PHOTO_EDITOR_MODELS` (folder with both models) and `ORT_DYLIB_PATH`.
    #[test]
    #[ignore = "needs the real models and ONNX Runtime"]
    fn real_models_cut_and_fill() {
        let models = PathBuf::from(env::var_os("PHOTO_EDITOR_MODELS").expect("models folder"));
        let dylib = PathBuf::from(env::var_os("ORT_DYLIB_PATH").expect("runtime path"));
        let runtime = Runtime::load(&dylib).unwrap();
        let mut cutout = BirefNet::open(&runtime, &models.join("birefnet-portrait.onnx")).unwrap();
        let mut lama = Lama::open(&runtime, &models.join("lama_fp32.onnx")).unwrap();

        // A black square on a flat grey frame. The hole reaches 8 px past the
        // object (`erase` grows an area by only 2 px), so no dark rim is left to
        // copy from.
        let (width, height) = (640u32, 480u32);
        let pixels = (width * height) as usize;
        let inside = |i: usize, grow: usize| {
            let (x, y) = (i % width as usize, i / width as usize);
            (270 - grow..370 + grow).contains(&x) && (190 - grow..290 + grow).contains(&y)
        };
        let data: Vec<u8> = (0..pixels)
            .flat_map(|i| [if inside(i, 0) { 0 } else { 150 }; 3])
            .collect();
        let hole: Vec<u8> = (0..pixels).map(|i| u8::from(inside(i, 8)) * 255).collect();
        let image = RgbView {
            width,
            height,
            data: &data,
        };

        assert_eq!(cutout.segment(&image).unwrap().len(), pixels);

        let filled = lama.fill(&image, &hole).unwrap();
        assert_eq!(filled.len(), data.len());
        let centre = filled[(240 * width as usize + 320) * 3];
        assert!(centre.abs_diff(150) < 30, "hole filled with {centre}");
    }
}
