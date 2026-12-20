use crate::models::{SystemStatus, ToolStatus};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn execute_cmd(cmd: &str, args: &[&str]) -> (bool, String, String) {
    let mut command = Command::new(cmd);
    command.args(args);
    command.creation_flags(CREATE_NO_WINDOW);

    match command.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            (out.status.success(), stdout, stderr)
        }
        Err(err) => (false, String::new(), err.to_string()),
    }
}

pub fn resolve_binary(names: &[&str], custom_path: &str, workspace: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    let clean_custom = custom_path.trim().trim_matches('"');
    if !clean_custom.is_empty() {
        let p = PathBuf::from(clean_custom);
        if p.exists() {
            if p.is_dir() {
                for name in names {
                    candidates.push(p.join(name));
                }
            } else if p.is_file() {
                candidates.push(p);
            }
        }
    }

    for name in names {
        candidates.push(workspace.join(name));
    }

    let subdirs = ["bin", "ffmpeg", "ffmpeg\\bin"];
    for sub in subdirs {
        for name in names {
            candidates.push(workspace.join(sub).join(name));
        }
    }

    // Check parent directory and common sibling folders (e.g. downloads folder or youtube downloader)
    if let Some(parent) = workspace.parent() {
        for name in names {
            candidates.push(parent.join(name));
            candidates.push(parent.join("youtube downloader").join(name));
            candidates.push(parent.join("bin").join(name));
            candidates.push(parent.join("ffmpeg").join(name));
            candidates.push(parent.join("ffmpeg-master-latest-win64-gpl-shared").join("bin").join(name));
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for name in names {
                candidates.push(exe_dir.join(name));
            }
            for sub in subdirs {
                for name in names {
                    candidates.push(exe_dir.join(sub).join(name));
                }
            }
        }
    }

    for candidate in candidates {
        if candidate.exists() && candidate.is_file() {
            return Some(candidate);
        }
    }

    // Fallback: where.exe
    for name in names {
        let (ok, stdout, _) = execute_cmd("where.exe", &[name]);
        if ok && !stdout.trim().is_empty() {
            if let Some(first_line) = stdout.lines().next() {
                let p = PathBuf::from(first_line.trim());
                if p.exists() && p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    None
}

pub async fn get_system_status(
    workspace: &Path,
    custom_ffmpeg_path: &str,
    output_dir: &str,
) -> SystemStatus {
    let ytdlp_path = resolve_binary(&["yt-dlp.exe", "yt-dlp"], "", workspace);
    let ffmpeg_path = resolve_binary(&["ffmpeg.exe", "ffmpeg"], custom_ffmpeg_path, workspace);
    let ffprobe_path = resolve_binary(&["ffprobe.exe", "ffprobe"], custom_ffmpeg_path, workspace);

    let mut ytdlp_version = None;
    if let Some(ref path) = ytdlp_path {
        let (ok, stdout, _) = execute_cmd(&path.to_string_lossy(), &["--version"]);
        if ok && !stdout.trim().is_empty() {
            ytdlp_version = Some(stdout.trim().to_string());
        }
    }

    let mut ffmpeg_version = None;
    if let Some(ref path) = ffmpeg_path {
        let (ok, stdout, _) = execute_cmd(&path.to_string_lossy(), &["-version"]);
        if ok && !stdout.trim().is_empty() {
            if let Some(first_line) = stdout.lines().next() {
                let re = regex::Regex::new(r"(?i)ffmpeg version\s+(\S+)").unwrap();
                if let Some(caps) = re.captures(first_line) {
                    ffmpeg_version = Some(caps[1].to_string());
                } else {
                    ffmpeg_version = Some(first_line.chars().take(60).collect());
                }
            }
        }
    }

    let can_merge = ytdlp_path.is_some() && ffmpeg_path.is_some();

    SystemStatus {
        ytdlp: ToolStatus {
            found: ytdlp_path.is_some(),
            path: ytdlp_path.map(|p| p.to_string_lossy().to_string()),
            version: ytdlp_version,
        },
        ffmpeg: ToolStatus {
            found: ffmpeg_path.is_some(),
            path: ffmpeg_path.map(|p| p.to_string_lossy().to_string()),
            version: ffmpeg_version,
        },
        ffprobe: ToolStatus {
            found: ffprobe_path.is_some(),
            path: ffprobe_path.map(|p| p.to_string_lossy().to_string()),
            version: None,
        },
        can_merge_high_quality: can_merge,
        workspace_dir: workspace.to_string_lossy().to_string(),
        output_dir: output_dir.to_string(),
        custom_ffmpeg_path: custom_ffmpeg_path.to_string(),
    }
}
