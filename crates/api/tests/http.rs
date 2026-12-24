use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::Router;
use photo_editor_api::{router, App, ThreadRunner};
use photo_editor_core::{Inpainter, PortError, RgbView, Segmenter, SizeCatalog};
use photo_editor_storage::DiskStore;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

/// A person in the middle third; panics on an 80 px wide photo, fails on 90,
/// and finds nobody on 70.
struct FakePeople;

impl Segmenter for FakePeople {
    fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError> {
        let (w, h) = (image.width as usize, image.height as usize);
        match w {
            80 => panic!("model crashed"),
            90 => Err(PortError("cannot load the model".to_owned())),
            70 => Ok(vec![0; w * h]),
            _ => Ok((0..w * h)
                .map(|i| {
                    if (w / 3..2 * w / 3).contains(&(i % w)) {
                        255
                    } else {
                        0
                    }
                })
                .collect()),
        }
    }
}

struct NoFill;

impl Inpainter for NoFill {
    fn fill(&mut self, image: &RgbView, _: &[u8]) -> Result<Vec<u8>, PortError> {
        Ok(image.data.to_vec())
    }
}

fn app(dir: &Path) -> Router {
    let store = Arc::new(DiskStore::open(dir).unwrap());
    let toml = include_str!("../../../frame-sizes.toml");
    let catalog = Arc::new(SizeCatalog::from_toml(toml).unwrap());
    let runner = Arc::new(ThreadRunner::new(
        store.clone(),
        catalog.clone(),
        FakePeople,
        NoFill,
    ));
    router(
        App {
            store,
            runner,
            catalog,
        },
        None,
    )
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(width, height, image::Rgb([90, 120, 60]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, body.to_vec())
}

fn request(method: &str, uri: &str, kind: &str, body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "localhost:8000")
        .header(header::CONTENT_TYPE, kind)
        .body(Body::from(body))
        .unwrap()
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Vec<u8>) {
    send(app, request("GET", uri, "text/plain", Vec::new())).await
}

async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, Value) {
    let bytes = body.to_string().into_bytes();
    let (status, body) = send(app, request("POST", uri, "application/json", bytes)).await;
    let value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    (status, value)
}

async fn upload(app: &Router, width: u32, height: u32) -> String {
    let (status, body) = send(
        app,
        request("POST", "/api/photos", "image/png", png(width, height)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        (body["width"].clone(), body["height"].clone()),
        (json!(width), json!(height))
    );
    body["id"].as_str().unwrap().to_owned()
}

async fn finished(app: &Router, photo: &str, recipe: Value) -> Value {
    let (status, body) = post(app, "/api/edits", json!({"photo": photo, "recipe": recipe})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let uri = format!("/api/jobs/{}", body["job"].as_str().unwrap());
    for _ in 0..600 {
        let (_, body) = get(app, &uri).await;
        let job: Value = serde_json::from_slice(&body).unwrap();
        if job["state"] == "done" || job["state"] == "failed" {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("job did not finish");
}

#[tokio::test]
async fn upload_edit_save_and_sheet() {
    let dir = TempDir::new().unwrap();
    let app = app(dir.path());
    let photo = upload(&app, 300, 200).await;

    let job = finished(&app, &photo, json!({"mode": "normal", "blur": 4})).await;
    assert_eq!(job["state"], "done", "{job}");
    assert_eq!(job["cutsPeople"], false);
    let result = job["result"].as_str().unwrap();
    let (status, bytes) = get(&app, &format!("/api/images/{result}")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"\x89PNG"));
    let mask = job["mask"].as_str().unwrap();
    assert_eq!(
        get(&app, &format!("/api/images/{mask}")).await.0,
        StatusCode::OK
    );

    let save = json!({"result": result, "name": "Regalo"});
    assert_eq!(
        post(&app, "/api/saved", save.clone()).await.0,
        StatusCode::OK
    );
    assert_eq!(post(&app, "/api/saved", save).await.0, StatusCode::CONFLICT);
    let (_, names) = get(&app, "/api/saved").await;
    assert_eq!(names, br#"["Regalo"]"#);

    let save = json!({"result": result, "name": "Día 1 #%"});
    assert_eq!(post(&app, "/api/saved", save).await.0, StatusCode::OK);
    let (status, bytes) = get(&app, "/api/saved/D%C3%ADa%201%20%23%25").await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"\x89PNG"));
    assert_eq!(get(&app, "/api/saved/nada").await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        get(&app, "/api/saved/..%2Fx").await.0,
        StatusCode::BAD_REQUEST
    );

    let items = json!({"items": [{"name": "Regalo", "size": "10x15", "copies": 2}]});
    let (status, pdf) = send(
        &app,
        request(
            "POST",
            "/api/sheets",
            "application/json",
            items.to_string().into_bytes(),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(pdf.starts_with(b"%PDF"));

    let (_, sizes) = get(&app, "/api/sizes").await;
    assert_eq!(sizes, br#"["10x15","13x18","15x20"]"#);
}

#[tokio::test]
async fn other_hosts_are_refused() {
    let dir = TempDir::new().unwrap();
    let app = app(dir.path());
    for host in ["evil.example", "localhost.evil.example:8000", ""] {
        let request = Request::builder()
            .uri("/api/sizes")
            .header(header::HOST, host)
            .body(Body::empty())
            .unwrap();
        assert_eq!(send(&app, request).await.0, StatusCode::FORBIDDEN, "{host}");
    }
}

#[tokio::test]
async fn bad_uploads_leave_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let app = app(dir.path());
    let mut truncated = png(300, 200);
    truncated.truncate(truncated.len() / 2);
    let mut cut_jpeg = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_fn(300, 200, |x, y| {
        image::Rgb([x as u8, y as u8, (x * y) as u8])
    })
    .write_to(&mut cut_jpeg, image::ImageFormat::Jpeg)
    .unwrap();
    let mut cut_jpeg = cut_jpeg.into_inner();
    cut_jpeg.truncate(cut_jpeg.len() / 2);
    let cases = [
        (
            "text/plain",
            png(30, 20),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            "image/jpeg",
            b"not an image".to_vec(),
            StatusCode::BAD_REQUEST,
        ),
        ("image/png", truncated, StatusCode::BAD_REQUEST),
        ("image/jpeg", cut_jpeg, StatusCode::BAD_REQUEST),
        (
            "image/png",
            vec![0; 61 * 1024 * 1024],
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ];
    for (kind, body, expected) in cases {
        let got = send(&app, request("POST", "/api/photos", kind, body))
            .await
            .0;
        assert_eq!(got, expected, "{kind}");
    }
    assert_eq!(
        std::fs::read_dir(dir.path().join(".work")).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn failures_are_explained_and_the_next_job_still_runs() {
    let dir = TempDir::new().unwrap();
    let app = app(dir.path());
    for (width, part) in [
        (80, "no se pudo completar"),
        (90, "cannot load the model"),
        (70, "modo Sin recortar"),
    ] {
        let photo = upload(&app, width, 60).await;
        let job = finished(&app, &photo, json!({})).await;
        assert_eq!(job["state"], "failed", "{job}");
        assert!(job["error"].as_str().unwrap().contains(part), "{job}");
    }
    let photo = upload(&app, 90, 60).await;
    let job = finished(&app, &photo, json!({"mode": "whole"})).await;
    assert_eq!(job["state"], "done", "{job}");
    assert_eq!(job["mask"], Value::Null);
}

#[tokio::test]
async fn unknown_things_and_bad_requests_are_refused() {
    let dir = TempDir::new().unwrap();
    let app = app(dir.path());
    assert_eq!(get(&app, "/api/jobs/99").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, "/api/images/abc").await.0, StatusCode::NOT_FOUND);
    let edit = json!({"photo": "abc", "recipe": {}});
    assert_eq!(
        post(&app, "/api/edits", edit).await.0,
        StatusCode::NOT_FOUND
    );
    let save = json!({"result": "abc", "name": "../x"});
    assert_eq!(
        post(&app, "/api/saved", save).await.0,
        StatusCode::BAD_REQUEST
    );
    for items in [
        json!([]),
        json!([{"name": "nada", "size": "10x15", "copies": 1}]),
        json!([{"name": "nada", "size": "10x15", "copies": 0}]),
    ] {
        let (status, _) = post(&app, "/api/sheets", json!({"items": items})).await;
        assert!(status.is_client_error(), "{items}");
    }
}
