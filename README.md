# No-Hassle Downloader (Windows Desktop App)

A blisteringly fast, tactile, and completely **ad-free** universal media downloader **native desktop app for Windows** (YouTube, X / Twitter, TikTok, Instagram, Reddit, and 1000+ supported sites) at their absolute highest quality with zero hassle.

Re-engineered from the ground up as a **100% native Windows desktop application** in **Rust**, powered by **eframe / egui**, **Tokio**, [yt-dlp](https://github.com/yt-dlp/yt-dlp), and [FFmpeg](https://ffmpeg.org/).

---

## 🌟 Highlights of the Native Desktop App

- **🖥️ 100% Native Desktop Window**: Standalone Windows desktop GUI application rendered with hardware acceleration.
- **🎛️ Tactile Hardware-Inspired Interface**: Industrial matte chassis aesthetic with mechanical buttons, recessed LCD panels, and sleek progress bars.
- **⚡ Blazing Fast & Lightweight**: Backed by a multithreaded Tokio asynchronous engine for instant UI responsiveness even while downloading multiple 4K/8K media streams concurrently.
- **📦 Single Standalone Executable**: Generates a self-contained native `.exe` (`no-hassle-downloader.exe`) with the custom app icon embedded into the Windows binary resources.
- **🪟 Deep Windows Integration**:
  - **Zero Console Flicker**: All helper utilities (`yt-dlp.exe`, `ffmpeg.exe`, `where.exe`, `taskkill.exe`) execute with `CREATE_NO_WINDOW (0x08000000)` so no command prompts flash on screen.
  - **Clean Process Hierarchy Termination**: When cancelling downloads or exiting the app, the process tree is cleanly terminated with `taskkill /T /F` so orphaned FFmpeg processes never linger.
  - **Smart Tool Discovery**: Automatically searches for `yt-dlp.exe` and `ffmpeg.exe` in the workspace directory, `bin/`, `ffmpeg/`, sibling directories (such as `youtube downloader`), and system `PATH`.
  - **One-Click Play & Explorer Access**: Direct buttons to play downloaded files in your default Windows media player and reveal files in Windows Explorer.
  - **Native Folder Browser Dialog**: Browse for custom download and FFmpeg folders using native Windows dialogs.
- **🔍 Stream Inspector with Direct Download**: Inspect any video to see all available resolutions (4K, 1440p, 1080p, 720p, etc.), codecs (AV1, VP9, H.264), and audio bitrates—with one-click direct download buttons for each specific stream.
- **📋 Playlist & Multi-Line Batch Downloads**: Full support for playlist inspection with select/deselect checkboxes and multiline batch link queues.
- **🎵 Audio Extraction**: Extract pristine audio in MP3, M4A, Opus, FLAC, or WAV.
- **🚫 100% Ad-Free & Private**: Completely local and open. No ads, no popups, no tracking.

---

## 🚀 Setup & Launch

### 1. Prerequisites
- **Windows 10 / 11 (64-bit)**
- **`yt-dlp.exe`** and **`ffmpeg.exe`** (place in the app directory, a `bin/` subfolder, or specify a custom path in Settings).

### 2. Launch the Desktop App
- Simply double-click **`no-hassle-downloader.exe`**.
- Or via Cargo:
  ```powershell
  cargo run --release
  ```

---

## 📁 Project Structure

```text
no-hassle-downloader-rust/
├── src/
│   ├── main.rs             # Application entry point, window configuration & Tokio runtime
│   ├── app.rs              # Hardware-inspired egui desktop GUI interface & tabs
│   ├── models.rs           # Data contracts, jobs, streams, and system status
│   ├── system.rs           # Executable discovery (yt-dlp, ffmpeg, ffprobe) & version detection
│   ├── info.rs             # Metadata inspection & playlist/video stream extraction
│   ├── job_manager.rs      # Queue management, process execution, progress parsing & cancellation
│   └── config.rs           # Configuration persistence (config.json)
├── build.rs                # Windows PE resource compiler (embeds icon.ico into the executable)
├── icon.ico                # Multi-resolution Windows app icon
├── icon.png                # High-res app logo artwork
├── Cargo.toml              # Rust crate manifest
├── .gitignore              # Git ignore rules for binaries, media, and target builds
└── README.md               # Documentation & setup guide
```

---

## ⚙️ Technologies Used

- **Rust**: Memory-safe, high-performance systems programming language.
- **eframe / egui**: Immediate mode GUI framework for responsive, native desktop applications.
- **Tokio**: Asynchronous multi-threaded runtime managing background processes.
- **yt-dlp**: The premier command-line audio/video downloader supporting 1000+ sites.
- **FFmpeg**: Multimedia framework for lossless stream muxing and audio conversion.
