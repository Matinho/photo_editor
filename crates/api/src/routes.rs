//! HTTP on one side, the store, the runner and the sheet builder on the other.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{from_fn, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use photo_editor_core::{
    EditJob, JobRunner, JobState, Kind, Paper, PhotoStore, Recipe, SizeCatalog, StoreError,
};
use photo_editor_imaging::{build_sheet, decode_rgb, SheetError, SheetItem};
use serde::Deserialize;
use serde_json::json;
use tower_http::services::ServeDir;

const MAX_UPLOAD: usize = 60 * 1024 * 1024;
const MAX_ITEMS: usize = 100;
const MAX_COPIES: u32 = 100;
const MARGIN_MM: f32 = 5.0;

#[derive(Clone)]
pub struct App {
    pub store: Arc<dyn PhotoStore>,
    pub runner: Arc<dyn JobRunner>,
    pub catalog: Arc<SizeCatalog>,
}

/// Status and the one short message the page shows.
struct Failure(StatusCode, String);

impl Failure {
    fn new(status: StatusCode, message: &str) -> Self {
        Self(status, message.to_owned())
    }

    fn internal(detail: impl std::fmt::Display) -> Self {
        eprintln!("request failed: {detail}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "no se pudo completar")
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NotFound => Self::new(StatusCode::NOT_FOUND, "no existe esa foto"),
            StoreError::BadName => Self::new(StatusCode::BAD_REQUEST, "nombre no válido"),
            StoreError::Exists => Self::new(StatusCode::CONFLICT, "ya hay una foto con ese nombre"),
            StoreError::Io(e) => Self::internal(e.kind()),
        }
    }
}

/// The API under `/api`; the built page, if given, everywhere else.
pub fn router(app: App, web: Option<PathBuf>) -> Router {
    let router = Router::new()
        .route(
            "/api/photos",
            post(upload).layer(DefaultBodyLimit::max(MAX_UPLOAD)),
        )
        .route("/api/edits", post(edit))
        .route("/api/jobs/{id}", get(job))
        .route("/api/images/{id}", get(image))
        .route("/api/saved", get(saved).post(save))
        .route("/api/saved/{name}", get(saved_photo))
        .route("/api/sheets", post(sheet))
        .route("/api/sizes", get(sizes))
        .with_state(app);
    let router = match web {
        Some(folder) => router.fallback_service(ServeDir::new(folder)),
        None => router,
    };
    router.layer(from_fn(local_only))
}

/// Only this PC: a page on another name must not reach the app through DNS tricks.
async fn local_only(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    if name != "localhost" && name != "127.0.0.1" {
        return Failure::new(StatusCode::FORBIDDEN, "solo desde esta PC").into_response();
    }
    next.run(request).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(Failure::internal)?
}

async fn upload(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    let kind = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        Some("image/jpeg") => Kind::Jpeg,
        Some("image/png") => Kind::Png,
        _ => {
            return Err(Failure::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "solo se aceptan fotos JPG o PNG",
            ))
        }
    };
    let photo = blocking(move || {
        // decoded whole, so that a broken file is refused before it is kept
        let (image, _) = decode_rgb(&body).map_err(|_| {
            Failure::new(StatusCode::BAD_REQUEST, "el archivo no es una foto válida")
        })?;
        let id = app.store.add(&body, kind)?;
        Ok(json!({ "id": id, "width": image.width(), "height": image.height() }))
    })
    .await?;
    Ok(Json(photo).into_response())
}

#[derive(Deserialize)]
struct EditRequest {
    photo: String,
    recipe: Recipe,
}

async fn edit(
    State(app): State<App>,
    Json(request): Json<EditRequest>,
) -> Result<Response, Failure> {
    app.store.path(&request.photo)?;
    let job = app.runner.submit(EditJob {
        photo: request.photo,
        recipe: request.recipe,
    });
    Ok(Json(json!({ "job": job })).into_response())
}

async fn job(State(app): State<App>, Path(id): Path<String>) -> Result<Response, Failure> {
    let state = app
        .runner
        .state(&id)
        .ok_or_else(|| Failure::new(StatusCode::NOT_FOUND, "no existe ese trabajo"))?;
    let body = match state {
        JobState::Queued => json!({ "state": "queued" }),
        JobState::Running => json!({ "state": "running" }),
        JobState::Done {
            result,
            mask,
            cuts_people,
        } => json!({
            "state": "done", "result": result, "mask": mask, "cutsPeople": cuts_people
        }),
        JobState::Failed(error) => json!({ "state": "failed", "error": error }),
    };
    Ok(Json(body).into_response())
}

async fn image(State(app): State<App>, Path(id): Path<String>) -> Result<Response, Failure> {
    send_file(app.store.path(&id)?).await
}

async fn saved_photo(
    State(app): State<App>,
    Path(name): Path<String>,
) -> Result<Response, Failure> {
    send_file(app.store.saved_path(&name)?).await
}

async fn send_file(path: PathBuf) -> Result<Response, Failure> {
    let png = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let kind = if png { "image/png" } else { "image/jpeg" };
    let bytes = blocking(move || std::fs::read(path).map_err(|e| Failure::internal(e.kind())));
    Ok(([(header::CONTENT_TYPE, kind)], bytes.await?).into_response())
}

#[derive(Deserialize)]
struct SaveRequest {
    result: String,
    name: String,
}

async fn save(
    State(app): State<App>,
    Json(request): Json<SaveRequest>,
) -> Result<Response, Failure> {
    let name = request.name.trim().to_owned();
    blocking(move || Ok(app.store.save(&request.result, &name)?)).await?;
    Ok(Json(json!({})).into_response())
}

async fn saved(State(app): State<App>) -> Result<Response, Failure> {
    Ok(Json(app.store.saved()?).into_response())
}

async fn sizes(State(app): State<App>) -> Response {
    Json(app.catalog.names()).into_response()
}

#[derive(Deserialize)]
struct SheetRequest {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    size: String,
    copies: u32,
}

async fn sheet(
    State(app): State<App>,
    Json(request): Json<SheetRequest>,
) -> Result<Response, Failure> {
    let bad = |message| Failure::new(StatusCode::BAD_REQUEST, message);
    if request.items.is_empty() || request.items.len() > MAX_ITEMS {
        return Err(bad("elige entre 1 y 100 fotos"));
    }
    let pdf = blocking(move || {
        let items = request
            .items
            .into_iter()
            .map(|item| {
                if !(1..=MAX_COPIES).contains(&item.copies) {
                    return Err(bad("las copias van de 1 a 100"));
                }
                Ok(SheetItem {
                    path: app.store.saved_path(&item.name)?,
                    size: app
                        .catalog
                        .resolve(&item.size)
                        .map_err(|_| bad("ese tamaño no existe"))?,
                    copies: item.copies,
                    label: item.name,
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        build_sheet(&items, &Paper::letter(MARGIN_MM)).map_err(|e| {
            let named = |path: &PathBuf, what: &str| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                Failure(StatusCode::BAD_REQUEST, format!("{name}: {what}"))
            };
            match &e {
                SheetError::Ratio { path, .. } => named(path, "la proporción no es de ese tamaño"),
                SheetError::DoesNotFit { path } => named(path, "no entra en una hoja carta"),
                SheetError::Load(_) => Failure::internal("a saved photo cannot be read"),
            }
        })
    })
    .await?
    .0;
    Ok(([(header::CONTENT_TYPE, "application/pdf")], pdf).into_response())
}
