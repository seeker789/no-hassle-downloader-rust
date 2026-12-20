use crate::models::{Job, JobStatus, SystemStatus};
use egui;
use regex::Regex;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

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
    url: &str,
    preset: &str,
    container: &str,
    audio_format: &str,
    video_format_id: Option<&str>,
    audio_format_id: Option<&str>,
    video_only: bool,
    audio_only: bool,
    embed_metadata: bool,
    embed_thumbnail: bool,
    subtitles: bool,
    allow_playlist: bool,
    status: &SystemStatus,
    out_dir_path: &Path,
) -> Vec<String> {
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

    if !allow_playlist {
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

    if preset == "audio" {
        let fmt = match audio_format {
            "mp3" | "m4a" | "opus" | "flac" | "wav" => audio_format,
            _ => "mp3",
        };
        let a_id = sanitize_format_id(audio_format_id);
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
            let v_id = sanitize_format_id(video_format_id);
            let a_id = sanitize_format_id(audio_format_id);

            if video_only && !v_id.is_empty() {
                format_expr = v_id;
            } else if audio_only && !a_id.is_empty() {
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
        }

        args.push("-f".to_string());
        args.push(format_expr);

        if video_only {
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

    if embed_metadata {
        args.push("--embed-metadata".to_string());
    }
    if embed_thumbnail {
        args.push("--embed-thumbnail".to_string());
    }
    if subtitles {
        args.push("--write-subs".to_string());
        args.push("--write-auto-subs".to_string());
        args.push("--sub-langs".to_string());
        args.push("en.*,en".to_string());
        args.push("--embed-subs".to_string());
    }

    let _ = std::fs::create_dir_all(out_dir_path);

    let template = if allow_playlist {
        "%(playlist_index)02d - %(title)s [%(id)s].%(ext)s"
    } else {
        "%(title)s [%(id)s].%(ext)s"
    };

    args.push("-o".to_string());
    args.push(out_dir_path.join(template).to_string_lossy().to_string());
    args.push(url.trim().to_string());

    args
}

fn parse_line(job: &mut Job, line: &str) {
    let clean = line.trim_end_matches(['\r', '\n']).trim_end();
    if clean.is_empty() {
        return;
    }

    job.logs.push(clean.to_string());
    if job.logs.len() > 400 {
        job.logs.remove(0);
    }

    if let Some(caps) = RE_DEST.captures(clean) {
        job.stream_count += 1;
        job.last_destination = caps[1].trim().to_string();
        if job.preset == "audio" {
            job.phase = "Downloading audio stream".to_string();
        } else if job.stream_count == 1 {
            job.phase = "Downloading video stream".to_string();
        } else if job.stream_count == 2 {
            job.phase = "Downloading audio stream".to_string();
        } else {
            job.phase = format!("Downloading stream {}", job.stream_count);
        }
        return;
    }

    if let Some(caps) = RE_ALREADY.captures(clean) {
        job.output_file = caps[1].trim().to_string();
        job.percent = 100.0;
        job.phase = "Already downloaded".to_string();
        return;
    }

    if let Some(caps) = RE_PROG.captures(clean) {
        if let Ok(pct) = caps[1].parse::<f64>() {
            job.percent = pct.min(100.0);
        }
        if let Some(sz) = caps.get(2) {
            job.total_size = sz.as_str().to_string();
        }
        if let Some(sp) = caps.get(3) {
            let sp_str = sp.as_str();
            if sp_str != "Unknown" {
                job.speed = sp_str.to_string();
            }
        }
        if let Some(et) = caps.get(4) {
            let et_str = et.as_str();
            if et_str != "Unknown" {
                job.eta = et_str.to_string();
            }
        }
        if job.status == JobStatus::Queued {
            job.status = JobStatus::Running;
        }
        return;
    }

    if let Some(caps) = RE_ITEM.captures(clean) {
        job.phase = format!("Downloading item {} of {}", &caps[1], &caps[2]);
        return;
    }

    if let Some(caps) = RE_MERGE.captures(clean) {
        job.status = JobStatus::Merging;
        job.phase = "Muxing video + audio with FFmpeg".to_string();
        job.percent = 99.0;
        job.output_file = caps[1].trim().to_string();
        job.speed.clear();
        job.eta.clear();
        return;
    }

    if let Some(caps) = RE_EXTRACT.captures(clean) {
        job.status = JobStatus::Merging;
        job.phase = "Converting audio with FFmpeg".to_string();
        job.percent = 99.0;
        job.output_file = caps[1].trim().to_string();
        return;
    }

    if let Some(caps) = RE_FINAL.captures(clean) {
        let candidate = caps[1].trim();
        if !candidate.is_empty() && candidate != "NA" {
            job.output_file = candidate.to_string();
        }
        return;
    }

    if clean.starts_with("ERROR:") {
        job.error = Some(clean.trim_start_matches("ERROR:").trim().to_string());
    }
}

pub struct JobManager {
    pub jobs: Arc<Mutex<Vec<Job>>>,
    pub running_count: Arc<AtomicUsize>,
    pub workspace: PathBuf,
}

impl JobManager {
    pub fn new(workspace: PathBuf) -> Self {
        Self {
            jobs: Arc::new(Mutex::new(Vec::new())),
            running_count: Arc::new(AtomicUsize::new(0)),
            workspace,
        }
    }

    pub fn queue_job(
        &self,
        job: Job,
        status: &SystemStatus,
        ctx: egui::Context,
    ) {
        {
            let mut list = self.jobs.lock().unwrap();
            list.push(job);
        }
        ctx.request_repaint();
        self.process_next(status, ctx);
    }

    pub fn cancel_job(&self, job_id: &str, ctx: egui::Context) {
        let pid_to_kill = {
            let mut list = self.jobs.lock().unwrap();
            if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                j.status = JobStatus::Cancelled;
                j.phase = "Cancelled by user".to_string();
                j.child_pid
            } else {
                None
            }
        };

        if let Some(pid) = pid_to_kill {
            kill_pid_tree(pid);
        }
        ctx.request_repaint();
    }

    pub fn clear_finished(&self, ctx: egui::Context) {
        {
            let mut list = self.jobs.lock().unwrap();
            list.retain(|j| {
                j.status == JobStatus::Running
                    || j.status == JobStatus::Merging
                    || j.status == JobStatus::Queued
            });
        }
        ctx.request_repaint();
    }

    pub fn process_next(&self, status: &SystemStatus, ctx: egui::Context) {
        let current = self.running_count.load(Ordering::SeqCst);
        if current >= MAX_CONCURRENT_JOBS {
            return;
        }

        let next_id = {
            let list = self.jobs.lock().unwrap();
            list.iter()
                .find(|j| j.status == JobStatus::Queued)
                .map(|j| j.id.clone())
        };

        if let Some(id) = next_id {
            self.execute_job(&id, status, ctx);
        }
    }

    fn execute_job(&self, job_id: &str, status: &SystemStatus, ctx: egui::Context) {
        let ytdlp_path = match status.ytdlp.path.as_deref() {
            Some(p) => p.to_string(),
            None => {
                let mut list = self.jobs.lock().unwrap();
                if let Some(j) = list.iter_mut().find(|j| j.id == job_id) {
                    j.status = JobStatus::Error;
                    j.phase = "yt-dlp.exe was not found".to_string();
                    j.error = Some("yt-dlp.exe missing".to_string());
                }
                ctx.request_repaint();
                return;
            }
        };

        let job_args: Vec<String>;
        {
            let mut list = self.jobs.lock().unwrap();
            let j = match list.iter_mut().find(|j| j.id == job_id) {
                Some(j) => j,
                None => return,
            };
            if j.status != JobStatus::Queued {
                return;
            }
            j.status = JobStatus::Running;
            j.phase = "Starting yt-dlp...".to_string();
            job_args = j.args.clone();
        }
        ctx.request_repaint();

        self.running_count.fetch_add(1, Ordering::SeqCst);

        let jobs_arc = Arc::clone(&self.jobs);
        let count_arc = Arc::clone(&self.running_count);
        let workspace = self.workspace.clone();
        let id_str = job_id.to_string();
        let status_clone = status.clone();

        tokio::spawn(async move {
            let mut cmd = Command::new(&ytdlp_path);
            cmd.args(&job_args)
                .current_dir(&workspace)
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    count_arc.fetch_sub(1, Ordering::SeqCst);
                    let mut list = jobs_arc.lock().unwrap();
                    if let Some(j) = list.iter_mut().find(|j| j.id == id_str) {
                        j.status = JobStatus::Error;
                        j.phase = "Failed to spawn yt-dlp".to_string();
                        j.error = Some(e.to_string());
                    }
                    ctx.request_repaint();
                    return;
                }
            };

            let child_pid = child.id();
            {
                let mut list = jobs_arc.lock().unwrap();
                if let Some(j) = list.iter_mut().find(|j| j.id == id_str) {
                    j.child_pid = child_pid;
                }
            }

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            let jobs_out = Arc::clone(&jobs_arc);
            let id_out = id_str.clone();
            let ctx_out = ctx.clone();
            let stdout_task = tokio::spawn(async move {
                if let Some(out) = stdout {
                    let mut reader = BufReader::new(out).lines();
                    while let Ok(Some(line)) = reader.next_line().await {
                        let mut list = jobs_out.lock().unwrap();
                        if let Some(j) = list.iter_mut().find(|j| j.id == id_out) {
                            parse_line(j, &line);
                        }
                        ctx_out.request_repaint();
                    }
                }
            });

            let jobs_err = Arc::clone(&jobs_arc);
            let id_err = id_str.clone();
            let ctx_err = ctx.clone();
            let stderr_task = tokio::spawn(async move {
                if let Some(err) = stderr {
                    let mut reader = BufReader::new(err).lines();
                    while let Ok(Some(line)) = reader.next_line().await {
                        let mut list = jobs_err.lock().unwrap();
                        if let Some(j) = list.iter_mut().find(|j| j.id == id_err) {
                            parse_line(j, &line);
                        }
                        ctx_err.request_repaint();
                    }
                }
            });

            let status_res = child.wait().await;
            let _ = stdout_task.await;
            let _ = stderr_task.await;

            count_arc.fetch_sub(1, Ordering::SeqCst);

            {
                let mut list = jobs_arc.lock().unwrap();
                if let Some(j) = list.iter_mut().find(|j| j.id == id_str) {
                    j.child_pid = None;

                    if j.status == JobStatus::Cancelled {
                        j.phase = "Cancelled by user".to_string();
                    } else {
                        match status_res {
                            Ok(st) if st.success() => {
                                j.status = JobStatus::Completed;
                                j.percent = 100.0;
                                j.speed.clear();
                                j.eta.clear();
                                j.phase = "Completed".to_string();
                                if j.output_file.is_empty() && !j.last_destination.is_empty() {
                                    j.output_file = j.last_destination.clone();
                                }
                            }
                            Ok(st) => {
                                j.status = JobStatus::Error;
                                j.phase = format!("Exited with code {:?}", st.code());
                                if j.error.is_none() {
                                    j.error = Some("Download failed. Check logs.".to_string());
                                }
                            }
                            Err(e) => {
                                j.status = JobStatus::Error;
                                j.phase = "Process error".to_string();
                                j.error = Some(e.to_string());
                            }
                        }
                    }
                }
            }

            ctx.request_repaint();

            // Check if more jobs queued
            let next_queued = {
                let list = jobs_arc.lock().unwrap();
                list.iter()
                    .find(|j| j.status == JobStatus::Queued)
                    .map(|j| j.id.clone())
            };

            if next_queued.is_some() {
                let jm = JobManager {
                    jobs: jobs_arc,
                    running_count: count_arc,
                    workspace,
                };
                jm.process_next(&status_clone, ctx);
            }
        });
    }
}
