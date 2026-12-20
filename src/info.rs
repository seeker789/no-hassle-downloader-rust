use crate::models::{AudioStreamInfo, MediaInspection, PlaylistItemInfo, VideoStreamInfo};
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn is_valid_url(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.starts_with("http://") || trimmed.starts_with("https://")
}

pub async fn fetch_media_info(
    target_url: &str,
    ytdlp_path: &Path,
    workspace: &Path,
) -> Result<MediaInspection, String> {
    if !is_valid_url(target_url) {
        return Err("Please enter a valid http:// or https:// URL.".to_string());
    }

    let is_playlist = target_url.contains("/playlist?")
        || target_url.contains("&list=")
        || target_url.contains("?list=");

    let mut args = vec![
        "--dump-single-json".to_string(),
        "--no-warnings".to_string(),
        "--no-colors".to_string(),
        "--js-runtimes".to_string(),
        "node".to_string(),
    ];

    if is_playlist {
        args.push("--flat-playlist".to_string());
    } else {
        args.push("--no-playlist".to_string());
    }

    args.push(target_url.trim().to_string());

    let mut cmd = Command::new(ytdlp_path);
    cmd.args(&args)
        .current_dir(workspace)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch yt-dlp: {}", e))?;

    let child_task = async {
        let output = child
            .wait_with_output()
            .await
            .map_err(|e| format!("Failed waiting on yt-dlp: {}", e))?;
        Ok::<_, String>(output)
    };

    let output = tokio::time::timeout(Duration::from_secs(45), child_task)
        .await
        .map_err(|_| "Timed out while fetching video info.".to_string())?
        .map_err(|e| e)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            "Failed to inspect URL with yt-dlp.".to_string()
        });
    }

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let info: Value = serde_json::from_str(&stdout_str)
        .map_err(|e| format!("Failed to parse metadata JSON: {}", e))?;

    let is_playlist_val = info.get("_type").and_then(|v| v.as_str()) == Some("playlist")
        || info
            .get("entries")
            .and_then(|e| e.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);

    if is_playlist_val {
        let raw_entries = info
            .get("entries")
            .and_then(|e| e.as_array())
            .cloned()
            .unwrap_or_default();

        let entries: Vec<PlaylistItemInfo> = raw_entries
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let id = e.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let title = e
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&format!("Video {}", idx + 1))
                    .to_string();
                let item_url = e
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        if !id.is_empty() {
                            format!("https://www.youtube.com/watch?v={}", id)
                        } else {
                            String::new()
                        }
                    });
                let duration = e.get("duration").and_then(|v| v.as_f64());
                let duration_string = e
                    .get("duration_string")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        duration
                            .map(|d| {
                                format!("{}:{:02}", (d / 60.0).floor() as u64, (d % 60.0).floor() as u64)
                            })
                            .unwrap_or_default()
                    });
                let uploader = e
                    .get("uploader")
                    .or_else(|| e.get("channel"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                PlaylistItemInfo {
                    index: idx + 1,
                    id,
                    title,
                    url: item_url,
                    duration_string,
                    uploader,
                    selected: true,
                }
            })
            .collect();

        return Ok(MediaInspection::Playlist {
            id: info.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            title: info.get("title").and_then(|v| v.as_str()).unwrap_or("Playlist").to_string(),
            uploader: info.get("uploader").or_else(|| info.get("channel")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
            video_count: entries.len(),
            entries,
        });
    }

    // Single video formats
    let formats = info
        .get("formats")
        .and_then(|f| f.as_array())
        .cloned()
        .unwrap_or_default();

    let mut video_streams: Vec<VideoStreamInfo> = formats
        .iter()
        .filter(|f| {
            f.get("vcodec")
                .and_then(|v| v.as_str())
                .map(|v| v != "none")
                .unwrap_or(false)
        })
        .map(|f| {
            let id = f.get("format_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let width = f.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
            let height = f.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
            let fps = f.get("fps").and_then(|v| v.as_f64()).map(|n| n.round() as u64);
            let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let acodec = f
                .get("acodec")
                .and_then(|v| v.as_str())
                .filter(|v| *v != "none")
                .map(|v| v.to_string());
            let tbr = f.get("tbr").and_then(|v| v.as_f64()).map(|n| n.round() as u64);
            let filesize = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|v| v.as_u64());
            let note = f
                .get("format_note")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            VideoStreamInfo {
                id,
                ext,
                width,
                height,
                fps,
                vcodec,
                acodec,
                tbr,
                filesize,
                note,
            }
        })
        .collect();

    video_streams.sort_by(|a, b| {
        b.height
            .cmp(&a.height)
            .then_with(|| b.fps.unwrap_or(0).cmp(&a.fps.unwrap_or(0)))
            .then_with(|| b.tbr.unwrap_or(0).cmp(&a.tbr.unwrap_or(0)))
    });

    let mut audio_streams: Vec<AudioStreamInfo> = formats
        .iter()
        .filter(|f| {
            let has_audio = f
                .get("acodec")
                .and_then(|v| v.as_str())
                .map(|v| v != "none")
                .unwrap_or(false);
            let no_video = f
                .get("vcodec")
                .and_then(|v| v.as_str())
                .map(|v| v == "none")
                .unwrap_or(true);
            has_audio && no_video
        })
        .map(|f| {
            let id = f.get("format_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ext = f.get("ext").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let abr = f
                .get("abr")
                .or_else(|| f.get("tbr"))
                .and_then(|v| v.as_f64())
                .map(|n| n.round() as u64);
            let filesize = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|v| v.as_u64());
            let note = f
                .get("format_note")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            AudioStreamInfo {
                id,
                ext,
                acodec,
                abr,
                filesize,
                note,
            }
        })
        .collect();

    audio_streams.sort_by(|a, b| b.abr.unwrap_or(0).cmp(&a.abr.unwrap_or(0)));

    let duration_string = info
        .get("duration_string")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            info.get("duration")
                .and_then(|v| v.as_f64())
                .map(|d| format!("{}:{:02}", (d / 60.0).floor() as u64, (d % 60.0).floor() as u64))
                .unwrap_or_default()
        });

    let thumbnail_url = info
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Ok(MediaInspection::Single {
        id: info.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        title: info.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled").to_string(),
        uploader: info.get("uploader").or_else(|| info.get("channel")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
        duration_string,
        thumbnail_url,
        video_streams: video_streams.into_iter().take(30).collect(),
        audio_streams: audio_streams.into_iter().take(20).collect(),
    })
}
