use axum::{
    http::{header, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
use std::path::Path;

#[derive(RustEmbed)]
#[folder = "public/"]
pub struct EmbeddedAssets;

pub async fn serve_static(uri: Uri, workspace: &Path) -> Response {
    let mut path = uri.path().trim_start_matches('/').to_string();
    if path.is_empty() {
        path = "index.html".to_string();
    }

    // 1. Check if file exists in workspace/public/
    let local_path = workspace.join("public").join(&path);
    if local_path.is_file() {
        if let Ok(bytes) = tokio::fs::read(&local_path).await {
            let mime = mime_guess::from_path(&local_path).first_or_octet_stream();
            let mut content_type = mime.to_string();
            if content_type.starts_with("text/") || content_type == "application/javascript" {
                content_type.push_str("; charset=utf-8");
            }

            return (
                StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_str(&content_type).unwrap(),
                    ),
                    (
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("no-cache"),
                    ),
                ],
                bytes,
            )
                .into_response();
        }
    }

    // 2. Check embedded assets in the binary
    if let Some(file) = EmbeddedAssets::get(&path) {
        let mime = mime_guess::from_path(&path).first_or_octet_stream();
        let mut content_type = mime.to_string();
        if content_type.starts_with("text/") || content_type == "application/javascript" {
            content_type.push_str("; charset=utf-8");
        }

        return (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_str(&content_type).unwrap(),
                ),
                (
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("no-cache"),
                ),
            ],
            file.data,
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "Not Found").into_response()
}
