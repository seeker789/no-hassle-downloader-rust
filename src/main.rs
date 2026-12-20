mod assets;
mod config;
mod info;
mod job_manager;
mod models;
mod routes;
mod system;

use job_manager::AppState;
use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::CorsLayer;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const DEFAULT_PORT: u16 = 3456;

fn free_port_if_in_use(port: u16) {
    let mut cmd = std::process::Command::new("netstat");
    cmd.args(&["-aon"]);
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Ok(output) = cmd.output() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let port_pattern = format!(":{}", port);
        for line in stdout.lines() {
            if line.contains(&port_pattern) && line.contains("LISTENING") {
                if let Some(pid_str) = line.split_whitespace().last() {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        if pid > 0 {
                            let mut kill_cmd = std::process::Command::new("taskkill");
                            kill_cmd.args(&["/F", "/PID", &pid.to_string()]);
                            kill_cmd.creation_flags(CREATE_NO_WINDOW);
                            let _ = kill_cmd.output();
                        }
                    }
                }
            }
        }
    }
}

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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,no_hassle_downloader=debug".into()),
        )
        .init();

    println!("============================================================");
    println!("       No-Hassle Downloader — Universal Media (Rust Win64)   ");
    println!("============================================================");

    // Initial orphan process cleanup
    cleanup_orphan_processes();

    // Determine workspace dir: prefer current_dir, fall back to exe dir
    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let workspace = if current_dir.join("public").exists() || current_dir.join("yt-dlp.exe").exists() {
        current_dir
    } else if let Ok(exe) = std::env::current_exe() {
        exe.parent().map(|p| p.to_path_buf()).unwrap_or(current_dir)
    } else {
        current_dir
    };

    println!("Workspace directory: {}", workspace.display());

    let cfg = config::load_config(&workspace);
    println!("Downloads directory: {}", cfg.output_dir);

    let state = Arc::new(AppState::new(workspace.clone(), cfg));

    // Verify initial tool discovery
    let initial_status = state.get_system_status().await;
    if initial_status.ytdlp.found {
        println!(
            "-> yt-dlp: Found ({}) - {}",
            initial_status.ytdlp.version.as_deref().unwrap_or("Ready"),
            initial_status.ytdlp.path.as_deref().unwrap_or("")
        );
    } else {
        println!("-> yt-dlp: [WARNING] yt-dlp.exe not found in workspace or PATH.");
    }

    if initial_status.ffmpeg.found {
        println!(
            "-> FFmpeg: Found ({}) - {}",
            initial_status.ffmpeg.version.as_deref().unwrap_or("Ready"),
            initial_status.ffmpeg.path.as_deref().unwrap_or("")
        );
    } else {
        println!("-> FFmpeg: [NOTE] ffmpeg.exe not found. Muxing 4K/best video requires FFmpeg.");
    }

    // Build Axum router
    let workspace_for_static = workspace.clone();
    let app = axum::Router::new()
        .route("/api/status", axum::routing::get(routes::get_status))
        .route("/api/settings", axum::routing::post(routes::post_settings))
        .route("/api/info", axum::routing::post(routes::post_info))
        .route("/api/jobs", axum::routing::get(routes::get_jobs))
        .route("/api/download", axum::routing::post(routes::post_download))
        .route("/api/download-batch", axum::routing::post(routes::post_download_batch))
        .route("/api/jobs/:id/cancel", axum::routing::post(routes::post_cancel_job))
        .route("/api/jobs/clear", axum::routing::post(routes::post_clear_jobs))
        .route("/api/downloads", axum::routing::get(routes::get_downloads))
        .route("/api/open-folder", axum::routing::post(routes::post_open_folder))
        .route("/api/downloads/file/*filename", axum::routing::get(routes::get_download_file))
        .route("/api/events", axum::routing::get(routes::get_events))
        .fallback(move |uri| {
            let ws = workspace_for_static.clone();
            async move { assets::serve_static(uri, &ws).await }
        })
        .layer(CorsLayer::permissive())
        .with_state(Arc::clone(&state));

    let mut port = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);

    let mut addr = SocketAddr::from(([127, 0, 0, 1], port));

    // Attempt to bind listener; if busy, try freeing port. If still busy, fallback to next port.
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            println!("Port {} is in use ({}). Freeing previous listener...", port, e);
            free_port_if_in_use(port);
            tokio::time::sleep(Duration::from_millis(600)).await;

            match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(_) => {
                    port += 1;
                    addr = SocketAddr::from(([127, 0, 0, 1], port));
                    println!("Binding fallback port {}...", port);
                    tokio::net::TcpListener::bind(addr)
                        .await
                        .expect("Failed to bind TCP listener to fallback port")
                }
            }
        }
    };

    let server_url = format!("http://127.0.0.1:{}", port);
    println!("No-Hassle Downloader is running at: {}", server_url);
    println!("Press Ctrl+C to stop.");

    // Launch browser automatically in background
    let url_to_open = server_url.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let _ = open::that(&url_to_open);
    });

    // Graceful shutdown handling
    let shutdown_state = Arc::clone(&state);
    let server_future = axum::serve(listener, app).with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        println!("\nShutting down No-Hassle Downloader...");
        let list = shutdown_state.jobs.read().await;
        for j in list.iter() {
            if let Some(pid) = j.child_pid {
                job_manager::kill_pid_tree(pid);
            }
        }
        cleanup_orphan_processes();
    });

    if let Err(e) = server_future.await {
        eprintln!("Server error: {}", e);
    }
}
