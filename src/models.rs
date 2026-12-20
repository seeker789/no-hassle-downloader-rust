use serde::{Deserialize, Serialize};

#[allow(dead_code)]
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

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[allow(dead_code)]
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

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct VideoStreamInfo {
    pub id: String,
    pub ext: String,
    pub width: u64,
    pub height: u64,
    pub fps: Option<u64>,
    pub vcodec: String,
    pub acodec: Option<String>,
    pub tbr: Option<u64>,
    pub filesize: Option<u64>,
    pub note: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AudioStreamInfo {
    pub id: String,
    pub ext: String,
    pub acodec: String,
    pub abr: Option<u64>,
    pub filesize: Option<u64>,
    pub note: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PlaylistItemInfo {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration_string: String,
    pub uploader: String,
    pub selected: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum MediaInspection {
    Single {
        id: String,
        title: String,
        uploader: String,
        duration_string: String,
        thumbnail_url: Option<String>,
        video_streams: Vec<VideoStreamInfo>,
        audio_streams: Vec<AudioStreamInfo>,
    },
    Playlist {
        id: String,
        title: String,
        uploader: String,
        video_count: usize,
        entries: Vec<PlaylistItemInfo>,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Merging,
    Completed,
    Error,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            JobStatus::Queued => "Queued",
            JobStatus::Running => "Downloading",
            JobStatus::Merging => "Merging FFmpeg",
            JobStatus::Completed => "Completed",
            JobStatus::Error => "Error",
            JobStatus::Cancelled => "Cancelled",
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub url: String,
    pub title: String,
    pub preset: String,
    pub container: String,
    pub status: JobStatus,
    pub phase: String,
    pub percent: f64,
    pub speed: String,
    pub eta: String,
    pub total_size: String,
    pub output_file: String,
    pub output_dir: String,
    pub error: Option<String>,
    pub logs: Vec<String>,
    pub show_logs: bool,
    pub stream_count: u32,
    pub last_destination: String,
    pub args: Vec<String>,
    pub child_pid: Option<u32>,
}
