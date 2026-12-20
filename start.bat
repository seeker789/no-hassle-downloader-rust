@echo off
setlocal
cd /d "%~dp0"

echo ============================================================
echo   Starting No-Hassle Downloader (Rust Windows Edition)
echo ============================================================

rem Clean up any previous instances on port 3456
for /f "tokens=5" %%a in ('netstat -aon ^| findstr ":3456" ^| findstr "LISTENING"') do (
  taskkill /F /PID %%a >nul 2>&1
)
taskkill /F /IM yt-dlp.exe >nul 2>&1
taskkill /F /IM ffmpeg.exe >nul 2>&1

rem Run precompiled release executable if available
if exist "%~dp0target\release\no-hassle-downloader.exe" (
  start "" "%~dp0target\release\no-hassle-downloader.exe"
  exit /b 0
)

if exist "%~dp0no-hassle-downloader.exe" (
  start "" "%~dp0no-hassle-downloader.exe"
  exit /b 0
)

rem Otherwise compile and run with cargo
echo Release binary not found. Building and running with Cargo...
cargo run --release

pause
