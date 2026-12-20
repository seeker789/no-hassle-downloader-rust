use crate::job_manager::AppState;
use crate::models::{
    BatchDownloadRequest, DownloadRequest, DownloadsListResponse, JobView, SettingsRequest,
};
use axum::{
    body::Body,
    extract::{Path as AxumPath, State},
    http::{header, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use futures_util::stream::{self, Stream};
use futures_util::StreamExt;
use serde_json::Value;
use std::convert::Infallible;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_stream::wrappers::BroadcastStream;
use tokio_util::io::ReaderStream;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub async fn get_status(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let status = state.get_system_status().await;
    Json(status)
}

pub async fn post_settings(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SettingsRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    {
        let mut cfg = state.config.write().await;
        if let Some(dir) = payload.output_dir {
            let trimmed = dir.trim();
            if !trimmed.is_empty() {
                let _ = std::fs::create_dir_all(trimmed);
                cfg.output_dir = trimmed.to_string();
            }
        }
        if let Some(ffmpeg) = payload.ffmpeg_path {
            cfg.ffmpeg_path = ffmpeg.trim().to_string();
        }
        if let Err(e) = crate::config::save_config(&state.workspace, &cfg) {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            ));
        }
    }

    let status = state.get_system_status().await;
    Ok(Json(serde_json::json!({ "ok": true, "status": status })))
}

pub async fn post_info(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let url = payload
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    let status = state.get_system_status().await;
    let ytdlp_path = match status.ytdlp.path {
        Some(ref p) => PathBuf::from(p),
        None => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "yt-dlp.exe was not found." })),
            ));
        }
    };

    match crate::info::fetch_media_info(url, &ytdlp_path, &state.workspace).await {
        Ok(info) => Ok(Json(info)),
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e })),
        )),
    }
}

pub async fn get_jobs(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let list = state.jobs.read().await;
    let mut views: Vec<JobView> = list.iter().map(|j| j.to_view()).collect();
    views.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Json(serde_json::json!({ "jobs": views }))
}

pub async fn post_download(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<DownloadRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    match state.queue_download_job(payload).await {
        Ok(job) => Ok((StatusCode::CREATED, Json(serde_json::json!({ "job": job })))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

pub async fn post_download_batch(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<BatchDownloadRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let mut items = Vec::new();

    if let Some(it_list) = payload.items {
        for it in it_list {
            if crate::info::is_valid_url(&it.url) {
                items.push((it.url, it.title, it.thumbnail));
            }
        }
    } else if let Some(urls) = payload.urls {
        for u in urls {
            if crate::info::is_valid_url(&u) {
                items.push((u, None, None));
            }
        }
    }

    if items.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "No valid URLs provided in batch request." })),
        ));
    }

    let mut queued_jobs = Vec::new();
    for (url, title, thumb) in items {
        let req = DownloadRequest {
            url,
            title,
            thumbnail: thumb,
            preset: payload.preset.clone(),
            container: payload.container.clone(),
            video_format_id: None,
            audio_format_id: None,
            video_only: None,
            audio_only: None,
            audio_format: payload.audio_format.clone(),
            embed_metadata: payload.embed_metadata,
            embed_thumbnail: payload.embed_thumbnail,
            subtitles: payload.subtitles,
            allow_playlist: payload.allow_playlist,
            output_dir: payload.output_dir.clone(),
        };

        match state.queue_download_job(req).await {
            Ok(job) => queued_jobs.push(job),
            Err(e) => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": e })),
                ));
            }
        }
    }

    let count = queued_jobs.len();
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "ok": true, "queued": count, "jobs": queued_jobs })),
    ))
}

pub async fn post_cancel_job(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    match state.cancel_job(&id).await {
        Some(job) => Ok(Json(serde_json::json!({ "ok": true, "job": job }))),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Job not found" })),
        )),
    }
}

pub async fn post_clear_jobs(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let remaining = state.clear_finished_jobs().await;
    Json(serde_json::json!({ "ok": true, "remaining": remaining }))
}

pub async fn get_downloads(State(state): State<Arc<AppState>>) -> Json<DownloadsListResponse> {
    let resp = state.list_downloaded_files().await;
    Json(resp)
}

pub async fn post_open_folder(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let cfg = state.config.read().await;
    let dir = PathBuf::from(&cfg.output_dir);
    drop(cfg);

    let _ = std::fs::create_dir_all(&dir);

    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.arg(&dir);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.spawn();

    Json(serde_json::json!({ "ok": true, "dir": dir.to_string_lossy().to_string() }))
}

pub async fn get_download_file(
    State(state): State<Arc<AppState>>,
    AxumPath(filename): AxumPath<String>,
) -> Response {
    let cfg = state.config.read().await;
    let out_dir = PathBuf::from(&cfg.output_dir);
    drop(cfg);

    let target_file = out_dir.join(&filename);
    let base_canonical = match out_dir.canonicalize() {
        Ok(p) => p,
        Err(_) => return (StatusCode::NOT_FOUND, "Downloads folder not found").into_response(),
    };

    let target_canonical = match target_file.canonicalize() {
        Ok(p) => p,
        Err(_) => return (StatusCode::NOT_FOUND, "File not found").into_response(),
    };

    if !target_canonical.starts_with(&base_canonical) || !target_canonical.is_file() {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    }

    let file = match tokio::fs::File::open(&target_canonical).await {
        Ok(f) => f,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Cannot open file").into_response(),
    };

    let metadata = match file.metadata().await {
        Ok(m) => m,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Cannot read file metadata").into_response(),
    };

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let safe_name = target_canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("downloaded_file")
        .replace('"', "");

    let disposition = format!("attachment; filename=\"{}\"", safe_name);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, metadata.len().to_string())
        .header(header::CONTENT_DISPOSITION, disposition)
        .body(body)
        .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Failed to build response").into_response())
}

pub async fn get_events(
    State(state): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let initial_views: Vec<JobView> = {
        let list = state.jobs.read().await;
        list.iter().map(|j| j.to_view()).collect()
    };

    let init_json = serde_json::to_string(&initial_views).unwrap_or_else(|_| "[]".to_string());
    let init_event = Ok(Event::default().event("init").data(init_json));

    let rx = state.sse_tx.subscribe();
    let broadcast_stream = BroadcastStream::new(rx).filter_map(|msg| async move {
        match msg {
            Ok((event_name, data)) => {
                let json_data = serde_json::to_string(&data).unwrap_or_default();
                Some(Ok(Event::default().event(event_name).data(json_data)))
            }
            Err(_) => None,
        }
    });

    let s = stream::once(async move { init_event }).chain(broadcast_stream);

    Sse::new(s).keep_alive(KeepAlive::default())
}
