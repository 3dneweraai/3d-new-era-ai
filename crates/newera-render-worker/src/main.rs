//! `newera-render-worker`: renders one photo, or a stretch of a video, of a
//! project, and nothing else (section 12.2 of the plan).
//!
//! It keeps no state. A job brings a presigned link to the project and one
//! for the result (the hosted service makes both, in R2); the worker fetches
//! the project, renders within the job's time limit, uploads the result and
//! answers what it took. With no job, it costs nothing: the container scales
//! to zero.
//!
//! - `GET /health`: ok.
//! - `POST /render` with `Authorization: Bearer $RENDER_WORKER_TOKEN` and a
//!   job (`job.rs`): `{ok, seconds, bytes}`, or the reason it was refused.
//!
//! Without `RENDER_WORKER_TOKEN` (32 characters or more), every job is
//! refused: a worker nobody configured renders for nobody.

mod job;

use std::time::Instant;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::json;

use crate::job::{Job, PROJECT_MAX_BYTES};

#[derive(Clone)]
struct Worker {
    token: Option<String>,
    http: reqwest::Client,
}

fn refuse(status: StatusCode, why: impl Into<String>) -> Response {
    (
        status,
        axum::Json(json!({"ok": false, "error": why.into()})),
    )
        .into_response()
}

/// Fetches the project, at most [`PROJECT_MAX_BYTES`].
async fn fetch(http: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let mut answer = http
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("the project could not be fetched: {e}"))?;
    if answer.content_length().unwrap_or(0) > PROJECT_MAX_BYTES {
        return Err(format!(
            "the project is larger than {PROJECT_MAX_BYTES} bytes"
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = answer
        .chunk()
        .await
        .map_err(|e| format!("the project could not be fetched: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > PROJECT_MAX_BYTES {
            return Err(format!(
                "the project is larger than {PROJECT_MAX_BYTES} bytes"
            ));
        }
    }
    Ok(bytes)
}

async fn render(State(worker): State<Worker>, headers: HeaderMap, body: String) -> Response {
    let Some(token) = worker.token.as_deref() else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "this worker has no RENDER_WORKER_TOKEN",
        );
    };
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if given.trim() != token {
        return refuse(StatusCode::UNAUTHORIZED, "who is asking?");
    }
    let job: Job = match serde_json::from_str(&body) {
        Ok(job) => job,
        Err(e) => return refuse(StatusCode::BAD_REQUEST, format!("the job: {e}")),
    };
    let limit = match job.check() {
        Ok(limit) => limit,
        Err(why) => return refuse(StatusCode::BAD_REQUEST, why),
    };
    let started = Instant::now();
    let project = match fetch(&worker.http, &job.project_url).await {
        Ok(bytes) => bytes,
        Err(why) => return refuse(StatusCode::BAD_GATEWAY, why),
    };
    let work = job.work.clone();
    let rendered = tokio::task::spawn_blocking(move || {
        let dir = std::env::temp_dir().join(format!("newera-job-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join("project.newera");
        std::fs::write(&file, &project).map_err(|e| e.to_string())?;
        let out = job::render(&file, &work, limit);
        let _ = std::fs::remove_dir_all(&dir);
        out
    })
    .await;
    let bytes = match rendered {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(why)) => return refuse(StatusCode::UNPROCESSABLE_ENTITY, why),
        Err(e) => return refuse(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let size = bytes.len();
    if let Err(e) = worker
        .http
        .put(&job.output_url)
        .body(bytes)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
    {
        return refuse(
            StatusCode::BAD_GATEWAY,
            format!("the result could not be uploaded: {e}"),
        );
    }
    axum::Json(json!({
        "ok": true,
        "seconds": started.elapsed().as_secs_f64(),
        "bytes": size,
    }))
    .into_response()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let token = std::env::var("RENDER_WORKER_TOKEN")
        .ok()
        .filter(|t| t.len() >= 32);
    if token.is_none() {
        tracing::warn!("no RENDER_WORKER_TOKEN: every job will be refused");
    }
    let worker = Worker {
        token,
        http: reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_mins(2))
            .build()?,
    };
    let app = axum::Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/render", post(render))
        .with_state(worker);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("newera-render-worker on :{port}");
    axum::serve(listener, app).await?;
    Ok(())
}
