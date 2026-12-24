use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use photo_editor_api::{router, App, ThreadRunner};
use photo_editor_core::SizeCatalog;
use photo_editor_models::lazy_models;
use photo_editor_storage::DiskStore;

const DEFAULT_SIZES: &str = include_str!("../../../frame-sizes.toml");
const DEFAULT_BIND: &str = "127.0.0.1:8000";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = |name: &str| env::var_os(name).map(PathBuf::from);
    let data = path("PHOTO_EDITOR_DATA").unwrap_or_else(|| PathBuf::from("data"));
    let store = Arc::new(DiskStore::open(&data)?);
    let catalog = Arc::new(SizeCatalog::from_toml(DEFAULT_SIZES)?);
    let (segmenter, inpainter) = lazy_models(path("PHOTO_EDITOR_MODELS"), path("ORT_DYLIB_PATH"));
    let runner = Arc::new(ThreadRunner::new(
        store.clone(),
        catalog.clone(),
        segmenter,
        inpainter,
    ));
    let app = App {
        store,
        runner,
        catalog,
    };

    let bind = env::var("PHOTO_EDITOR_BIND").unwrap_or_else(|_| DEFAULT_BIND.to_owned());
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("listening on {bind}");
    axum::serve(listener, router(app, path("PHOTO_EDITOR_WEB"))).await?;
    Ok(())
}
