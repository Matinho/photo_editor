//! The runtime and the models, loaded only when an effect first needs them.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use photo_editor_core::{Inpainter, PortError, RgbView, Segmenter};

use crate::{BirefNet, Lama, Runtime};

const CUTOUT_MODEL: &str = "birefnet-portrait.onnx";
const FILL_MODEL: &str = "lama_fp32.onnx";

struct Shared {
    dir: Option<PathBuf>,
    library: Option<PathBuf>,
    runtime: OnceLock<Runtime>,
}

impl Shared {
    fn runtime_and_file(&self, name: &str) -> Result<(&Runtime, PathBuf), PortError> {
        let unset = |what: &str| PortError(format!("this edit needs a model: set {what}"));
        let dir = self
            .dir
            .as_ref()
            .ok_or_else(|| unset("--models or PHOTO_EDITOR_MODELS to the model folder"))?;
        let runtime = match self.runtime.get() {
            Some(runtime) => runtime,
            None => {
                let library = self
                    .library
                    .as_ref()
                    .ok_or_else(|| unset("--runtime or ORT_DYLIB_PATH to ONNX Runtime"))?;
                let loaded = Runtime::load(library).map_err(|e| PortError(e.to_string()))?;
                self.runtime.get_or_init(|| loaded)
            }
        };
        Ok((runtime, dir.join(name)))
    }
}

pub struct LazySegmenter(Arc<Shared>, Option<BirefNet>);

pub struct LazyInpainter(Arc<Shared>, Option<Lama>);

/// Both ports over one runtime; each model is loaded once and kept.
pub fn lazy_models(
    dir: Option<PathBuf>,
    library: Option<PathBuf>,
) -> (LazySegmenter, LazyInpainter) {
    let shared = Arc::new(Shared {
        dir,
        library,
        runtime: OnceLock::new(),
    });
    (
        LazySegmenter(Arc::clone(&shared), None),
        LazyInpainter(shared, None),
    )
}

impl Segmenter for LazySegmenter {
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

impl Inpainter for LazyInpainter {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_that_was_not_configured_says_what_to_set() {
        let (mut segmenter, _) = lazy_models(None, None);
        let view = RgbView {
            width: 1,
            height: 1,
            data: &[0; 3],
        };
        let error = segmenter.segment(&view).unwrap_err();
        assert!(error.to_string().contains("PHOTO_EDITOR_MODELS"), "{error}");
    }
}
