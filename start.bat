@echo off
setlocal
cd /d "%~dp0"

rem Clean up any previous downloader helper processes
taskkill /F /IM yt-dlp.exe >nul 2>&1
taskkill /F /IM ffmpeg.exe >nul 2>&1

rem Launch release binary if built
if exist "%~dp0target\release\no-hassle-downloader.exe" (
  start "" "%~dp0target\release\no-hassle-downloader.exe"
  exit /b 0
)

if exist "%~dp0no-hassle-downloader.exe" (
  start "" "%~dp0no-hassle-downloader.exe"
  exit /b 0
)

echo Building and starting No-Hassle Downloader Desktop App...
cargo run --release
