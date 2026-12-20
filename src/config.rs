use crate::models::Config;
use std::path::{Path, PathBuf};

pub fn get_default_download_dir(workspace: &Path) -> PathBuf {
    workspace.join("downloads")
}

pub fn get_config_path(workspace: &Path) -> PathBuf {
    workspace.join("config.json")
}

pub fn load_config(workspace: &Path) -> Config {
    let default_downloads = get_default_download_dir(workspace).to_string_lossy().to_string();
    let config_path = get_config_path(workspace);

    let mut cfg = Config {
        output_dir: default_downloads,
        ffmpeg_path: String::new(),
    };

    if config_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            if let Ok(parsed) = serde_json::from_str::<Config>(&content) {
                if !parsed.output_dir.trim().is_empty() {
                    cfg.output_dir = parsed.output_dir.trim().to_string();
                }
                cfg.ffmpeg_path = parsed.ffmpeg_path.trim().to_string();
            }
        }
    }

    // Ensure downloads dir exists
    let out_path = PathBuf::from(&cfg.output_dir);
    if !out_path.exists() {
        let _ = std::fs::create_dir_all(&out_path);
    }

    cfg
}

pub fn save_config(workspace: &Path, cfg: &Config) -> std::io::Result<()> {
    let config_path = get_config_path(workspace);
    let serialized = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(config_path, serialized)?;
    Ok(())
}
