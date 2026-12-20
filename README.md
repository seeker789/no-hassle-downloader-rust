# No-Hassle Downloader (Rust Windows Edition)

A blisteringly fast, lightweight, and completely **ad-free** universal media downloader for **YouTube, X (Twitter), TikTok, Instagram, Reddit, and 1000+ supported websites** at their absolute highest quality with zero hassle.

Re-engineered from the ground up in **Rust** for Windows, powered by **Tokio**, **Axum**, [yt-dlp](https://github.com/yt-dlp/yt-dlp), and [FFmpeg](https://ffmpeg.org/).

---

## 🌟 Highlights & Advantages of the Rust Edition

- **⚡ Blazing Fast & Ultra-Lightweight**: Built with a multithreaded asynchronous Tokio runtime and Axum web engine. Minimal RAM footprint and instant startup.
- **📦 Standalone Single-Binary Architecture**: The full web dashboard (HTML5, modern CSS, and JavaScript) is embedded directly into the standalone Windows executable (`no-hassle-downloader.exe`) using `rust-embed`. It runs anywhere without needing external asset folders.
- **🪟 True Windows Native Integration**:
  - **No Console Flashes**: Child processes (`yt-dlp.exe`, `ffmpeg.exe`, `where.exe`, `taskkill.exe`) are launched with `CREATE_NO_WINDOW (0x08000000)` so no intrusive black command prompt windows ever flicker on your screen.
  - **Clean Process Tree Termination**: When cancelling downloads or exiting, Windows process trees are cleanly killed with `taskkill /T /F`, preventing orphan FFmpeg processes from consuming CPU.
  - **Smart Tool Discovery**: Automatically finds `yt-dlp.exe` and `ffmpeg.exe` in the workspace directory, `bin/`, `ffmpeg/`, `ffmpeg/bin/`, sibling directories, or the system PATH.
  - **Automatic Browser Launch & Port Guard**: Opens your default browser to `http://127.0.0.1:3456` immediately upon launch, with automatic conflict resolution if the port is busy.
- **🌐 1000+ Platforms Supported**: Download seamlessly from **YouTube**, **X / Twitter**, **TikTok**, **Instagram**, **Reddit**, **Twitch**, **Vimeo**, and over 1,000 other sites without watermarks or third-party web bots.
- **🚫 100% Ad-Free & Private**: Runs entirely locally on your machine. Say goodbye to shady video-converter websites packed with pop-ups, redirects, and subscription paywalls.
- **🎬 Highest Quality Video + Audio (Up to 4K / 8K)**: Automatically retrieves the best adaptive video and audio streams and losslessly merges them using FFmpeg into single `.mp4` or `.mkv` files.
- **📋 Playlist & Multi-Line Batch Downloads**: Inspect playlists (download all or pick individual items) or paste multiple URLs at once with intelligent concurrent queue management (2 concurrent downloads).
- **🔍 Stream Inspector with Direct Downloads**: Inspect any URL to view all available video resolutions, codecs (AV1, VP9, H.264), and audio formats—with direct one-click download buttons for each specific stream (merged with best audio, video-only, or audio-only).
- **🎵 One-Click Audio Extraction**: Switch presets to extract pristine audio tracks in MP3, M4A, Opus, FLAC, or WAV.
- **🎛️ Tactile Hardware-Inspired Interface**: Designed with industrial warm-matte chassis styling, mechanical tactile buttons, recessed dark LCD displays, and VU-meter progress bars.
- **📡 Real-Time Progress via SSE**: Monitor live downloads with download speed, ETA, percentage progress bar, and real-time logs streamed over Server-Sent Events.
- **📂 One-Click Explorer Access**: Open your downloaded files directly in Windows Explorer right from the web dashboard.

---

## 🚀 Setup & Usage

### 1. Prerequisites
- **Windows 10 / 11 (64-bit)**
- **[Rust](https://rustup.rs/)** (v1.75 or higher) if building from source.

### 2. Download yt-dlp & FFmpeg
Place `yt-dlp.exe` and `ffmpeg.exe` / `ffprobe.exe` either:
- Directly in this folder, or
- In a `bin/` or `ffmpeg/` subfolder, or
- In your system PATH, or
- In a custom path configured in the app's **Settings** dialog.

1. **`yt-dlp.exe`**: Download from [yt-dlp Releases](https://github.com/yt-dlp/yt-dlp/releases/latest).
2. **`ffmpeg.exe` and `ffprobe.exe`**: Download Windows static build from [yt-dlp/FFmpeg-Builds](https://github.com/yt-dlp/FFmpeg-Builds/releases/latest) or [gyan.dev](https://www.gyan.dev/ffmpeg/builds/).

### 3. Launch the App

- **One-Click Launch**: Double-click **`start.bat`**.
- **Or via Cargo**:
  ```powershell
  cargo run --release
  ```

Your browser will automatically open:
```
http://127.0.0.1:3456
```

---

## 📁 Project Structure

```text
no-hassle-downloader-rust/
├── src/
│   ├── main.rs             # Application entry point, router, port management & signal handling
│   ├── models.rs           # Request/response structs and JSON data contracts
│   ├── system.rs           # Tool discovery (yt-dlp, ffmpeg, ffprobe) & version detection
│   ├── info.rs             # URL inspection & playlist/video stream extraction
│   ├── job_manager.rs      # Queue management, process spawning, progress parsing & cancellation
│   ├── routes.rs           # Axum REST API handlers and SSE event stream
│   ├── config.rs           # Configuration persistence (config.json)
│   └── assets.rs           # Dual-mode asset server (disk-first with embedded fallback)
├── public/                 # Hardware-inspired web dashboard
│   ├── index.html          # Clean dashboard layout
│   ├── style.css           # Industrial hardware aesthetic
│   └── app.js              # Client logic and live SSE listener
├── downloads/              # Downloaded video & audio files (git-ignored)
├── start.bat               # Windows one-click launcher
├── Cargo.toml              # Rust crate manifest and dependencies
├── .gitignore              # Git ignore rules for binaries, media, and target builds
└── README.md               # Documentation & setup guide
```

---

## ⚙️ Technologies Used

- **Rust**: Systems programming language providing memory safety, high performance, and zero-cost abstractions.
- **Axum & Tokio**: Modern, robust asynchronous HTTP web framework and runtime.
- **rust-embed**: Bundles frontend assets into the binary for zero-configuration standalone distribution.
- **yt-dlp**: The premier command-line audio/video downloader supporting 1000+ sites.
- **FFmpeg**: Multimedia framework for lossless stream muxing and audio conversion.
