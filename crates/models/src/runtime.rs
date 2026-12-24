use std::path::{Path, PathBuf};

use ort::{
    environment::Environment,
    ep::CPU,
    session::{Session, SessionInputValue},
    value::TensorRef,
};
use photo_editor_core::{PortError, RgbView};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("file not found: {}", .0.display())]
    Missing(PathBuf),
    #[error("could not start ONNX Runtime from {}", .0.display())]
    Runtime(PathBuf),
    #[error("could not load model {}", .0.display())]
    Load(PathBuf),
}

/// The loaded ONNX Runtime library. There can only be one per process.
pub struct Runtime {
    environment: Environment,
}

impl Runtime {
    /// `path` is the ONNX Runtime shared library.
    pub fn load(path: &Path) -> Result<Self, ModelError> {
        require_file(path)?;
        let failed = || ModelError::Runtime(path.to_owned());
        // A bare name would be searched in the system, finding another library.
        let absolute = std::path::absolute(path).map_err(|_| failed())?;
        let environment = ort::init_from(absolute)
            .map_err(|_| failed())?
            .build()
            .map_err(|_| failed())?;
        Ok(Self { environment })
    }

    pub(crate) fn open(&self, model: &Path) -> Result<Session, ModelError> {
        require_file(model)?;
        let failed = || ModelError::Load(model.to_owned());
        // without these, ONNX keeps every working buffer: several GB while idle
        Session::builder(&self.environment)
            .map_err(|_| failed())?
            .with_memory_pattern(false)
            .map_err(|_| failed())?
            .with_execution_providers([CPU::default().with_arena_allocator(false).build()])
            .map_err(|_| failed())?
            .commit_from_file(model)
            .map_err(|_| failed())
    }
}

fn require_file(path: &Path) -> Result<(), ModelError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(ModelError::Missing(path.to_owned()))
    }
}

pub(crate) type Borrowed<'a> = image::ImageBuffer<image::Rgb<u8>, &'a [u8]>;

pub(crate) fn borrow<'a>(view: &RgbView<'a>) -> Result<Borrowed<'a>, PortError> {
    let expected = view.width as usize * view.height as usize * 3;
    Borrowed::from_raw(view.width, view.height, view.data)
        .filter(|_| expected > 0 && view.data.len() == expected)
        .ok_or_else(|| PortError("image size does not match its pixels".to_owned()))
}

/// Runs the model and returns its first output, which must hold `length` values.
/// Each input is a name, a shape and the values in that order.
pub(crate) fn infer(
    session: &mut Session,
    inputs: &[(&str, [usize; 4], &[f32])],
    length: usize,
) -> Option<Vec<f32>> {
    let mut feed = Vec::new();
    for &(name, shape, data) in inputs {
        let tensor = TensorRef::from_array_view((shape, data)).ok()?;
        feed.push((name.to_owned(), SessionInputValue::from(tensor)));
    }
    let outputs = session.run(feed).ok()?;
    let (_, data) = outputs[0].try_extract_tensor::<f32>().ok()?;
    (data.len() == length).then(|| data.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_model_is_a_clear_error() {
        let path = Path::new("nowhere/lama_fp32.onnx");
        let error = require_file(path).unwrap_err();
        assert!(error.to_string().contains("lama_fp32.onnx"), "{error}");
    }

    #[test]
    fn missing_runtime_is_a_clear_error() {
        let error = Runtime::load(Path::new("nowhere/onnxruntime.dll"))
            .err()
            .expect("no runtime there");
        assert!(matches!(error, ModelError::Missing(_)), "{error}");
        assert!(error.to_string().contains("onnxruntime.dll"), "{error}");
    }
}
