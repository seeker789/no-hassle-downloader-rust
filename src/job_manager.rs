use crate::models::{DownloadRequest, JobView, SystemStatus};
use chrono::Utc;
use regex::Regex;
use std::collections::VecDeque;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{broadcast, RwLock};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const MAX_CONCURRENT_JOBS: usize = 2;

static RE_DEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[download\] Destination:\s+(.+)$").unwrap());
static RE_ALREADY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[download\]\s+(.+)\s+has already been downloaded$").unwrap());
static RE_PROG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[download\]\s+(\d+(?:\.\d+)?)%\s+of\s+~?\s*(\S+)(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?").unwrap()
});
static RE_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\[download\]\s+Downloading\s+(?:item|video)\s+(\d+)\s+of\s+(\d+)").unwrap()
});
static RE_MERGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\[Merger\] Merging formats into "(.+)""#).unwrap());
static RE_EXTRACT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[ExtractAudio\] Destination:\s+(.+)$").unwrap());
static RE_FINAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^__FINAL_FILE__:(.+)$").unwrap());

#[derive(Debug, Clone)]
pub struct Job {
    pub id: String,
    pub url: String,
    pub title: String,
    pub thumbnail: String,
    pub preset: String,
    pub container: String,
    pub status: String,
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
    pub logs: VecDeque<String>,
    pub stream_count: u32,
    pub last_destination: String,
    pub args: Vec<String>,
    pub child_pid: Option<u32>,
}

impl Job {
    pub fn to_view(&self) -> JobView {
        JobView {
            id: self.id.clone(),
            url: self.url.clone(),
            title: self.title.clone(),
            thumbnail: self.thumbnail.clone(),
            preset: self.preset.clone(),
            container: self.container.clone(),
            status: self.status.clone(),
            phase: self.phase.clone(),
            percent: self.percent,
            speed: self.speed.clone(),
            eta: self.eta.clone(),
            total_size: self.total_size.clone(),
            output_file: self.output_file.clone(),
            output_dir: self.output_dir.clone(),
            command: self.command.clone(),
            created_at: self.created_at.clone(),
            finished_at: self.finished_at.clone(),
            error: self.error.clone(),
            logs: self.logs.iter().cloned().collect(),
        }
    }

    pub fn append_log(&mut self, raw_line: &str) {
        let clean = raw_line.trim_end_matches(['\r', '\n']).trim_end();
        if clean.is_empty() {
            return;
        }

        self.logs.push_back(clean.to_string());
        if self.logs.len() > 400 {
            self.logs.pop_front();
        }

        self.parse_line(clean);
    }

    fn parse_line(&mut self, line: &str) {
        if let Some(caps) = RE_DEST.captures(line) {
            self.stream_count += 1;
            self.last_destination = caps[1].trim().to_string();
            if self.preset == "audio" {
                self.phase = "Downloading audio stream".to_string();
            } else if self.stream_count == 1 {
                self.phase = "Downloading highest-quality video stream".to_string();
            } else if self.stream_count == 2 {
                self.phase = "Downloading highest-quality audio stream".to_string();
            } else {
                self.phase = format!("Downloading stream {}", self.stream_count);
            }
            return;
        }

        if let Some(caps) = RE_ALREADY.captures(line) {
            self.output_file = caps[1].trim().to_string();
            self.percent = 100.0;
            self.phase = "Already downloaded".to_string();
            return;
        }

        if let Some(caps) = RE_PROG.captures(line) {
            if let Ok(pct) = caps[1].parse::<f64>() {
                self.percent = pct.min(100.0);
            }
            if let Some(sz) = caps.get(2) {
                self.total_size = sz.as_str().to_string();
            }
            if let Some(sp) = caps.get(3) {
                let sp_str = sp.as_str();
                if sp_str != "Unknown" {
                    self.speed = sp_str.to_string();
                }
            }
            if let Some(et) = caps.get(4) {
                let et_str = et.as_str();
                if et_str != "Unknown" {
                    self.eta = et_str.to_string();
                }
            }
            if self.status == "queued" {
                self.status = "running".to_string();
            }
            return;
        }

        if let Some(caps) = RE_ITEM.captures(line) {
            self.phase = format!("Downloading video {} of {}", &caps[1], &caps[2]);
            return;
        }

        if let Some(caps) = RE_MERGE.captures(line) {
            self.status = "merging".to_string();
            self.phase = "Combining video + audio with FFmpeg".to_string();
            self.percent = 99.0;
            self.output_file = caps[1].trim().to_string();
            self.speed.clear();
            self.eta.clear();
            return;
        }

        if let Some(caps) = RE_EXTRACT.captures(line) {
            self.status = "merging".to_string();
            self.phase = "Converting audio with FFmpeg".to_string();
            self.percent = 99.0;
            self.output_file = caps[1].trim().to_string();
            return;
        }

        if let Some(caps) = RE_FINAL.captures(line) {
            let candidate = caps[1].trim();
            if !candidate.is_empty() && candidate != "NA" {
                self.output_file = candidate.to_string();
            }
            return;
        }

        if line.starts_with("[EmbedThumbnail]") {
            self.phase = "Embedding thumbnail".to_string();
        } else if line.starts_with("[Metadata]") {
            self.phase = "Embedding metadata".to_string();
        } else if line.starts_with("[EmbedSubtitle]") {
            self.phase = "Embedding subtitles".to_string();
        } else if line.starts_with("ERROR:") {
            self.error = Some(line.trim_start_matches("ERROR:").trim().to_string());
        }
    }
}

pub fn kill_pid_tree(pid: u32) {
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(&["/pid", &pid.to_string(), "/T", "/F"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();
}

pub fn sanitize_format_id(s: Option<&str>) -> String {
    let id = s.unwrap_or("").trim();
    if id.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_' || c == '-') {
        id.to_string()
    } else {
        String::new()
    }
}

pub fn build_download_args(
    opts: &DownloadRequest,
    status: &SystemStatus,
    default_dir: &str,
) -> (Vec<String>, PathBuf) {
    let mut args = vec![
        "--newline".to_string(),
        "--no-colors".to_string(),
        "--progress".to_string(),
        "--windows-filenames".to_string(),
        "--print".to_string(),
        "after_move:__FINAL_FILE__:%(filepath)s".to_string(),
        "--js-runtimes".to_string(),
        "node".to_string(),
    ];

    if !opts.allow_playlist.unwrap_or(false) {
        args.push("--no-playlist".to_string());
    }

    if status.ffmpeg.found {
        if let Some(ref p) = status.ffmpeg.path {
            if let Some(parent) = Path::new(p).parent() {
                args.push("--ffmpeg-location".to_string());
                args.push(parent.to_string_lossy().to_string());
            }
        }
    }

    let preset = opts.preset.as_deref().unwrap_or("best");
    let container = opts.container.as_deref().unwrap_or("mkv");

    if preset == "audio" {
        let fmt = match opts.audio_format.as_deref() {
            Some("mp3") | Some("m4a") | Some("opus") | Some("flac") | Some("wav") => {
                opts.audio_format.as_deref().unwrap()
            }
            _ => "mp3",
        };
        let a_id = sanitize_format_id(opts.audio_format_id.as_deref());
        let audio_fmt = if !a_id.is_empty() {
            format!("{}/bestaudio/best", a_id)
        } else {
            "bestaudio/best".to_string()
        };

        args.push("-f".to_string());
        args.push(audio_fmt);
        args.push("-x".to_string());
        args.push("--audio-format".to_string());
        args.push(fmt.to_string());
        args.push("--audio-quality".to_string());
        args.push("0".to_string());
    } else {
        let mut format_expr = "bestvideo+bestaudio/best".to_string();

        if preset == "custom" {
            let v_id = sanitize_format_id(opts.video_format_id.as_deref());
            let a_id = sanitize_format_id(opts.audio_format_id.as_deref());

            if opts.video_only.unwrap_or(false) && !v_id.is_empty() {
                format_expr = v_id;
            } else if opts.audio_only.unwrap_or(false) && !a_id.is_empty() {
                format_expr = a_id;
            } else if !v_id.is_empty() && !a_id.is_empty() {
                format_expr = format!("{}+{}", v_id, a_id);
            } else if !v_id.is_empty() {
                format_expr = format!("{}+bestaudio/best", v_id);
            } else if !a_id.is_empty() {
                format_expr = format!("bestvideo+{}/best", a_id);
            }
        } else if matches!(preset, "2160" | "1440" | "1080" | "720" | "480") {
            format_expr = format!(
                "bestvideo[height<={}]+bestaudio/best[height<={}]/best",
                preset, preset
            );
        } else {
            format_expr = "bestvideo+bestaudio/best".to_string();
        }

        args.push("-f".to_string());
        args.push(format_expr);

        if opts.video_only.unwrap_or(false) {
            if matches!(container, "mp4" | "mkv" | "webm") {
                args.push("--recode-video".to_string());
                args.push(container.to_string());
            }
        } else if container == "mp4-compat" {
            args.push("-S".to_string());
            args.push("res,vcodec:h264,acodec:m4a".to_string());
            args.push("--merge-output-format".to_string());
            args.push("mp4".to_string());
        } else if matches!(container, "mkv" | "mp4" | "webm") {
            args.push("--merge-output-format".to_string());
            args.push(container.to_string());
        }
    }

    if opts.embed_metadata.unwrap_or(false) {
        args.push("--embed-metadata".to_string());
    }
    if opts.embed_thumbnail.unwrap_or(false) {
        args.push("--embed-thumbnail".to_string());
    }
    if opts.subtitles.unwrap_or(false) {
        args.push("--write-subs".to_string());
        args.push("--write-auto-subs".to_string());
        args.push("--sub-langs".to_string());
        args.push("en.*,en".to_string());
        args.push("--embed-subs".to_string());
    }

    let out_dir_raw = opts
        .output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_dir);

    let out_dir = PathBuf::from(out_dir_raw);
    let _ = std::fs::create_dir_all(&out_dir);

    let template = if opts.allow_playlist.unwrap_or(false) {
        "%(playlist_index)02d - %(title)s [%(id)s].%(ext)s"
    } else {
        "%(title)s [%(id)s].%(ext)s"
    };

    args.push("-o".to_string());
    args.push(out_dir.join(template).to_string_lossy().to_string());
    args.push(opts.url.trim().to_string());

    (args, out_dir)
}

#[derive(Clone)]
pub struct AppState {
    pub workspace: PathBuf,
    pub config: Arc<RwLock<crate::models::Config>>,
    pub jobs: Arc<RwLock<Vec<Job>>>,
    pub running_count: Arc<AtomicUsize>,
    pub sse_tx: broadcast::Sender<(String, serde_json::Value)>,
}

impl AppState {
    pub fn new(workspace: PathBuf, cfg: crate::models::Config) -> Self {
        let (tx, _) = broadcast::channel(128);
        Self {
            workspace,
            config: Arc::new(RwLock::new(cfg)),
            jobs: Arc::new(RwLock::new(Vec::new())),
            running_count: Arc::new(AtomicUsize::new(0)),
            sse_tx: tx,
        }
    }

    pub fn broadcast(&self, event: &str, data: serde_json::Value) {
        let _ = self.sse_tx.send((event.to_string(), data));
    }

    pub async fn get_system_status(&self) -> SystemStatus {
        let cfg = self.config.read().await;
        crate::system::get_system_status(&self.workspace, &cfg.ffmpeg_path, &cfg.output_dir).await
    }

    pub async fn queue_download_job(
        self: &Arc<Self>,
        opts: DownloadRequest,
    ) -> Result<JobView, String> {
        let status = self.get_system_status().await;
        if !status.ytdlp.found {
            return Err("yt-dlp.exe was not found in the workspace or system PATH.".to_string());
        }
        if !crate::info::is_valid_url(&opts.url) {
            return Err("Please enter a valid http:// or https:// URL.".to_string());
        }

        let cfg = self.config.read().await;
        let (args, out_dir) = build_download_args(&opts, &status, &cfg.output_dir);
        drop(cfg);

        // Generate 12-char hex ID
        let id: String = (0..6)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect();

        let command_repr = format!(
            "yt-dlp {}",
            args.iter()
                .map(|a| if a.contains(' ') {
                    format!("\"{}\"", a)
                } else {
                    a.clone()
                })
                .collect::<Vec<_>>()
                .join(" ")
        );

        let job = Job {
            id: id.clone(),
            url: opts.url.trim().to_string(),
            title: opts
                .title
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| opts.url.trim().to_string()),
            thumbnail: opts.thumbnail.unwrap_or_default(),
            preset: opts.preset.unwrap_or_else(|| "best".to_string()),
            container: opts.container.unwrap_or_else(|| "mkv".to_string()),
            status: "queued".to_string(),
            phase: "Queued in download list...".to_string(),
            percent: 0.0,
            speed: String::new(),
            eta: String::new(),
            total_size: String::new(),
            output_file: String::new(),
            output_dir: out_dir.to_string_lossy().to_string(),
            command: command_repr,
            created_at: Utc::now().to_rfc3339(),
            finished_at: None,
            error: None,
            logs: VecDeque::new(),
            stream_count: 0,
            last_destination: String::new(),
            args,
            child_pid: None,
        };

        let view = job.to_view();
        {
            let mut list = self.jobs.write().await;
            list.push(job);
        }

        self.broadcast("job-created", serde_json::to_value(&view).unwrap());
        self.process_next_job();

        Ok(view)
    }

    pub fn process_next_job(self: &Arc<Self>) {
        let current = self.running_count.load(Ordering::SeqCst);
        if current >= MAX_CONCURRENT_JOBS {
            return;
        }

        let state = Arc::clone(self);
        tokio::spawn(async move {
            let mut next_job_id = None;
            {
                let list = state.jobs.read().await;
                for j in list.iter() {
                    if j.status == "queued" {
                        next_job_id = Some(j.id.clone());
                        break;
                    }
                }
            }

            if let Some(id) = next_job_id {
                state.execute_job(&id).await;
            }
        });
    }

    async fn execute_job(self: &Arc<Self>, job_id: &str) {
        let status = self.get_system_status().await;
        let ytdlp_path = match status.ytdlp.path {
            Some(p) => p,
            None => {
                let mut list = self.jobs.write().await;
                if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                    j.status = "error".to_string();
                    j.phase = "yt-dlp.exe was not found".to_string();
                    j.error = Some("yt-dlp.exe missing".to_string());
                    j.finished_at = Some(Utc::now().to_rfc3339());
                    let view = j.to_view();
                    drop(list);
                    self.broadcast("job-update", serde_json::to_value(&view).unwrap());
                }
                return;
            }
        };

        let job_args: Vec<String>;
        {
            let mut list = self.jobs.write().await;
            let j = match list.iter_mut().find(|j| j.id == job_id) {
                Some(j) => j,
                None => return,
            };
            if j.status != "queued" {
                return;
            }
            j.status = "running".to_string();
            j.phase = "Starting yt-dlp...".to_string();
            job_args = j.args.clone();
            let view = j.to_view();
            self.broadcast("job-update", serde_json::to_value(&view).unwrap());
        }

        self.running_count.fetch_add(1, Ordering::SeqCst);

        let mut cmd = Command::new(&ytdlp_path);
        cmd.args(&job_args)
            .current_dir(&self.workspace)
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.running_count.fetch_sub(1, Ordering::SeqCst);
                let mut list = self.jobs.write().await;
                if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                    j.status = "error".to_string();
                    j.phase = "Failed to launch yt-dlp".to_string();
                    j.error = Some(e.to_string());
                    j.finished_at = Some(Utc::now().to_rfc3339());
                    let view = j.to_view();
                    drop(list);
                    self.broadcast("job-update", serde_json::to_value(&view).unwrap());
                }
                self.process_next_job();
                return;
            }
        };

        let child_pid = child.id();
        {
            let mut list = self.jobs.write().await;
            if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                j.child_pid = child_pid;
            }
        }

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let state_stdout = Arc::clone(self);
        let id_stdout = job_id.to_string();
        let stdout_handle = tokio::spawn(async move {
            if let Some(out) = stdout {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let mut list = state_stdout.jobs.write().await;
                    if let Some(j) = list.iter_mut().find(|j| j.id == id_stdout) {
                        j.append_log(&line);
                        let view = j.to_view();
                        drop(list);
                        state_stdout.broadcast("job-update", serde_json::to_value(&view).unwrap());
                    }
                }
            }
        });

        let state_stderr = Arc::clone(self);
        let id_stderr = job_id.to_string();
        let stderr_handle = tokio::spawn(async move {
            if let Some(err) = stderr {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let mut list = state_stderr.jobs.write().await;
                    if let Some(j) = list.iter_mut().find(|j| j.id == id_stderr) {
                        j.append_log(&line);
                        let view = j.to_view();
                        drop(list);
                        state_stderr.broadcast("job-update", serde_json::to_value(&view).unwrap());
                    }
                }
            }
        });

        let status_res = child.wait().await;
        let _ = stdout_handle.await;
        let _ = stderr_handle.await;

        self.running_count.fetch_sub(1, Ordering::SeqCst);

        {
            let mut list = self.jobs.write().await;
            if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                j.child_pid = None;
                j.finished_at = Some(Utc::now().to_rfc3339());

                if j.status == "cancelled" {
                    j.phase = "Cancelled by user".to_string();
                } else {
                    match status_res {
                        Ok(st) if st.success() => {
                            j.status = "completed".to_string();
                            j.percent = 100.0;
                            j.speed.clear();
                            j.eta.clear();
                            j.phase = "Completed".to_string();
                            if j.output_file.is_empty() && !j.last_destination.is_empty() {
                                j.output_file = j.last_destination.clone();
                            }
                        }
                        Ok(st) => {
                            j.status = "error".to_string();
                            j.phase = format!("Exited with code {:?}", st.code());
                            if j.error.is_none() {
                                j.error = Some("Download failed. Expand logs for details.".to_string());
                            }
                        }
                        Err(e) => {
                            j.status = "error".to_string();
                            j.phase = "Process error".to_string();
                            j.error = Some(e.to_string());
                        }
                    }
                }

                let view = j.to_view();
                drop(list);
                self.broadcast("job-update", serde_json::to_value(&view).unwrap());
            }
        }

        self.process_next_job();
    }

    pub async fn cancel_job(self: &Arc<Self>, job_id: &str) -> Option<JobView> {
        let mut list = self.jobs.write().await;
        let j = list.iter_mut().find(|j| j.id == job_id)?;

        if j.status == "queued" {
            j.status = "cancelled".to_string();
            j.phase = "Cancelled by user".to_string();
            j.finished_at = Some(Utc::now().to_rfc3339());
            let view = j.to_view();
            drop(list);
            self.broadcast("job-update", serde_json::to_value(&view).unwrap());
            self.process_next_job();
            return Some(view);
        }

        let pid_opt = j.child_pid;
        j.status = "cancelled".to_string();
        j.phase = "Cancelled by user".to_string();
        let view = j.to_view();
        drop(list);

        if let Some(pid) = pid_opt {
            kill_pid_tree(pid);
        }

        self.broadcast("job-update", serde_json::to_value(&view).unwrap());
        Some(view)
    }

    pub async fn clear_finished_jobs(self: &Arc<Self>) -> usize {
        let mut list = self.jobs.write().await;
        list.retain(|j| j.status == "running" || j.status == "merging" || j.status == "queued");
        let remaining_views: Vec<JobView> = list.iter().map(|j| j.to_view()).collect();
        let remaining_count = list.len();
        drop(list);

        self.broadcast(
            "jobs-cleared",
            serde_json::to_value(&remaining_views).unwrap(),
        );
        remaining_count
    }

    pub async fn list_downloaded_files(&self) -> crate::models::DownloadsListResponse {
        let cfg = self.config.read().await;
        let dir = PathBuf::from(&cfg.output_dir);
        drop(cfg);

        if !dir.exists() {
            return crate::models::DownloadsListResponse {
                output_dir: dir.to_string_lossy().to_string(),
                files: Vec::new(),
            };
        }

        let mut files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if let Ok(ft) = entry.file_type() {
                    if ft.is_file() {
                        let fname = entry.file_name().to_string_lossy().to_string();
                        if !fname.ends_with(".part") && !fname.ends_with(".ytdl") {
                            let metadata = entry.metadata().ok();
                            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
                            let modified_at = metadata
                                .and_then(|m| m.modified().ok())
                                .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
                                .unwrap_or_else(|| Utc::now().to_rfc3339());
                            let ext = Path::new(&fname)
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_lowercase();

                            files.push(crate::models::DownloadedFileInfo {
                                name: fname,
                                size,
                                modified_at,
                                ext,
                            });
                        }
                    }
                }
            }
        }

        files.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));

        crate::models::DownloadsListResponse {
            output_dir: dir.to_string_lossy().to_string(),
            files,
        }
    }
}
