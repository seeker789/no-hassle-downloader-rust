#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod info;
mod job_manager;
mod models;
mod system;

use app::DesktopApp;
use eframe::egui::{IconData, Vec2, ViewportBuilder};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn cleanup_orphan_processes() {
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(&["/F", "/IM", "yt-dlp.exe"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();

    let mut cmd2 = std::process::Command::new("taskkill");
    cmd2.args(&["/F", "/IM", "ffmpeg.exe"]);
    cmd2.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd2.output();
}

fn load_app_icon() -> Option<IconData> {
    let bytes = include_bytes!("../icon.png");
    if let Ok(img) = image::load_from_memory(bytes) {
        let rgba = img.to_rgba8();
        let (width, height) = (rgba.width(), rgba.height());
        Some(IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        })
    } else {
        None
    }
}

fn main() -> eframe::Result<()> {
    cleanup_orphan_processes();

    // Initialize multi-threaded Tokio runtime for async background tasks
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to initialize Tokio runtime");
    let _enter = rt.enter();

    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let workspace = if current_dir.join("yt-dlp.exe").exists() || current_dir.join("Cargo.toml").exists() {
        current_dir
    } else if let Ok(exe) = std::env::current_exe() {
        exe.parent().map(|p| p.to_path_buf()).unwrap_or(current_dir)
    } else {
        current_dir
    };

    let mut viewport = ViewportBuilder::default()
        .with_title("No-Hassle Downloader — Universal Media (Windows)")
        .with_inner_size(Vec2::new(1020.0, 720.0))
        .with_min_inner_size(Vec2::new(840.0, 560.0));

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "No-Hassle Downloader",
        native_options,
        Box::new(move |cc| Ok(Box::new(DesktopApp::new(cc, workspace)))),
    )
}
