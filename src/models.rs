use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub output_dir: String,
    #[serde(default)]
    pub ffmpeg_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            output_dir: String::new(),
            ffmpeg_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub ytdlp: ToolStatus,
    pub ffmpeg: ToolStatus,
    pub ffprobe: ToolStatus,
    pub can_merge_high_quality: bool,
    pub workspace_dir: String,
    pub output_dir: String,
    pub custom_ffmpeg_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub video_format_id: Option<String>,
    #[serde(default)]
    pub audio_format_id: Option<String>,
    #[serde(default)]
    pub video_only: Option<bool>,
    #[serde(default)]
    pub audio_only: Option<bool>,
    #[serde(default)]
    pub audio_format: Option<String>,
    #[serde(default)]
    pub embed_metadata: Option<bool>,
    #[serde(default)]
    pub embed_thumbnail: Option<bool>,
    #[serde(default)]
    pub subtitles: Option<bool>,
    #[serde(default)]
    pub allow_playlist: Option<bool>,
    #[serde(default)]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItem {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchDownloadRequest {
    #[serde(default)]
    pub items: Option<Vec<BatchItem>>,
    #[serde(default)]
    pub urls: Option<Vec<String>>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub audio_format: Option<String>,
    #[serde(default)]
    pub embed_metadata: Option<bool>,
    #[serde(default)]
    pub embed_thumbnail: Option<bool>,
    #[serde(default)]
    pub subtitles: Option<bool>,
    #[serde(default)]
    pub allow_playlist: Option<bool>,
    #[serde(default)]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsRequest {
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default)]
    pub ffmpeg_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: String,
    pub url: String,
    pub title: String,
    pub thumbnail: String,
    pub preset: String,
    pub container: String,
    pub status: String, // queued | running | merging | completed | error | cancelled
    pub phase: String,
    pub percent: f64,
    pub speed: String,
    pub eta: String,
    pub total_size: String,
    pub output_file: String,
    pub output_dir: String,
    pub command: String,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub error: Option<String>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedFileInfo {
    pub name: String,
    pub size: u64,
    pub modified_at: String,
    pub ext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsListResponse {
    pub output_dir: String,
    pub files: Vec<DownloadedFileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStreamInfo {
    pub id: String,
    pub ext: String,
    pub width: u64,
    pub height: u64,
    pub fps: Option<u64>,
    pub vcodec: String,
    pub acodec: Option<String>,
    pub tbr: Option<u64>,
    pub vbr: Option<u64>,
    pub filesize: Option<u64>,
    pub dynamic_range: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStreamInfo {
    pub id: String,
    pub ext: String,
    pub acodec: String,
    pub abr: Option<u64>,
    pub asr: Option<u64>,
    pub filesize: Option<u64>,
    pub note: String,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistItemInfo {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration: Option<f64>,
    pub duration_string: String,
    pub uploader: String,
    pub thumbnail: String,
}
