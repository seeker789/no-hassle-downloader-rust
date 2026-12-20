use crate::config::save_config;
use crate::info::{fetch_media_info, is_valid_url};
use crate::job_manager::{build_download_args, JobManager};
use crate::models::{Config, Job, JobStatus, MediaInspection, SystemStatus};
use egui::{Color32, CornerRadius, Margin, Rect, RichText, Stroke, Vec2};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ActiveTab {
    SingleDownload,
    BatchDownload,
    Inspector,
    Queue,
    Library,
}

pub struct DesktopApp {
    pub workspace: PathBuf,
    pub config: Config,
    pub status: SystemStatus,
    pub job_manager: JobManager,
    pub active_tab: ActiveTab,

    // Single download inputs
    pub single_url: String,
    pub preset_index: usize,
    pub container_index: usize,
    pub audio_format_index: usize,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    pub subtitles: bool,
    pub allow_playlist: bool,

    // Batch download inputs
    pub batch_text: String,

    // Inspector
    pub inspector_url: String,
    pub is_inspecting: bool,
    pub inspection_result: Option<Result<MediaInspection, String>>,

    // Settings modal
    pub show_settings: bool,
    pub settings_output_dir: String,
    pub settings_ffmpeg_path: String,

    // Library cache
    pub library_files: Vec<LibraryItem>,
    pub library_search: String,

    // App logo texture
    pub logo_texture: Option<egui::TextureHandle>,
}

#[derive(Clone)]
pub struct LibraryItem {
    pub name: String,
    pub full_path: PathBuf,
    pub size_mb: f64,
    pub modified_str: String,
}

const PRESETS: &[(&str, &str)] = &[
    ("best", "Best Video + Audio (Up to 4K / 8K)"),
    ("2160", "4K Ultra HD (2160p)"),
    ("1440", "2K Quad HD (1440p)"),
    ("1080", "1080p Full HD"),
    ("720", "720p HD"),
    ("480", "480p SD"),
    ("audio", "Audio Only (Extract Audio Track)"),
];

const CONTAINERS: &[(&str, &str)] = &[
    ("mkv", "MKV (Universal Container - Recommended)"),
    ("mp4-compat", "MP4 (Universal Playback: H.264 + AAC)"),
    ("mp4", "MP4 (Lossless Merge)"),
    ("webm", "WebM"),
];

const AUDIO_FORMATS: &[&str] = &["mp3", "m4a", "opus", "flac", "wav"];

impl DesktopApp {
    pub fn new(cc: &eframe::CreationContext<'_>, workspace: PathBuf) -> Self {
        let cfg = crate::config::load_config(&workspace);
        let jm = JobManager::new(workspace.clone());

        // Configure industrial tactile theme
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(18, 18, 22);
        visuals.window_fill = Color32::from_rgb(24, 24, 28);
        visuals.override_text_color = Some(Color32::from_rgb(238, 238, 242));
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(24, 24, 28);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 48));
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        visuals.widgets.inactive.bg_fill = Color32::from_rgb(32, 32, 38);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 56));
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(45, 45, 54);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 92, 0));
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

        visuals.widgets.active.bg_fill = Color32::from_rgb(255, 92, 0);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);

        cc.egui_ctx.set_visuals(visuals);

        let status = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(crate::system::get_system_status(
                &workspace,
                &cfg.ffmpeg_path,
                &cfg.output_dir,
            ))
        });

        let logo_texture = {
            let icon_bytes = include_bytes!("../icon.png");
            if let Ok(img) = image::load_from_memory(icon_bytes) {
                let rgba = img.to_rgba8();
                let (width, height) = (rgba.width() as usize, rgba.height() as usize);
                let color_image =
                    egui::ColorImage::from_rgba_unmultiplied([width, height], rgba.as_raw());
                Some(cc.egui_ctx.load_texture("app_logo", color_image, egui::TextureOptions::LINEAR))
            } else {
                None
            }
        };

        let mut app = Self {
            workspace,
            settings_output_dir: cfg.output_dir.clone(),
            settings_ffmpeg_path: cfg.ffmpeg_path.clone(),
            config: cfg,
            status,
            job_manager: jm,
            active_tab: ActiveTab::SingleDownload,

            single_url: String::new(),
            preset_index: 0,
            container_index: 0,
            audio_format_index: 0,
            embed_metadata: true,
            embed_thumbnail: true,
            subtitles: false,
            allow_playlist: false,

            batch_text: String::new(),

            inspector_url: String::new(),
            is_inspecting: false,
            inspection_result: None,

            show_settings: false,
            library_files: Vec::new(),
            library_search: String::new(),
            logo_texture,
        };

        app.refresh_library();
        app
    }

    pub fn refresh_tools(&mut self) {
        let ws = self.workspace.clone();
        let ffmpeg_p = self.config.ffmpeg_path.clone();
        let out_d = self.config.output_dir.clone();
        self.status = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(crate::system::get_system_status(
                &ws, &ffmpeg_p, &out_d,
            ))
        });
    }

    pub fn refresh_library(&mut self) {
        let dir = PathBuf::from(&self.config.output_dir);
        let mut list = Vec::new();
        if dir.exists() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    if let Ok(ft) = e.file_type() {
                        if ft.is_file() {
                            let name = e.file_name().to_string_lossy().to_string();
                            if !name.ends_with(".part") && !name.ends_with(".ytdl") {
                                let meta = e.metadata().ok();
                                let size_mb = meta
                                    .as_ref()
                                    .map(|m| m.len() as f64 / (1024.0 * 1024.0))
                                    .unwrap_or(0.0);
                                let mod_str = meta
                                    .and_then(|m| m.modified().ok())
                                    .map(|t| {
                                        let dt: chrono::DateTime<chrono::Local> = t.into();
                                        dt.format("%Y-%m-%d %H:%M").to_string()
                                    })
                                    .unwrap_or_default();

                                list.push(LibraryItem {
                                    name,
                                    full_path: e.path(),
                                    size_mb,
                                    modified_str: mod_str,
                                });
                            }
                        }
                    }
                }
            }
        }
        list.sort_by(|a, b| b.modified_str.cmp(&a.modified_str));
        self.library_files = list;
    }

    pub fn open_output_folder(&self) {
        let dir = PathBuf::from(&self.config.output_dir);
        let _ = std::fs::create_dir_all(&dir);
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.arg(&dir);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }

    pub fn open_file(&self, path: &Path) {
        let mut cmd = std::process::Command::new("explorer.exe");
        cmd.arg(path);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }

    pub fn delete_library_file(&mut self, path: &Path) {
        let _ = std::fs::remove_file(path);
        self.refresh_library();
    }

    pub fn start_single_download(&mut self, ctx: egui::Context) {
        let url = self.single_url.trim().to_string();
        if !is_valid_url(&url) {
            return;
        }

        let preset_id = PRESETS[self.preset_index].0;
        let container = CONTAINERS[self.container_index].0;
        let audio_format = AUDIO_FORMATS[self.audio_format_index];
        let out_dir = PathBuf::from(&self.config.output_dir);

        let args = build_download_args(
            &url,
            preset_id,
            container,
            audio_format,
            None,
            None,
            false,
            false,
            self.embed_metadata,
            self.embed_thumbnail,
            self.subtitles,
            self.allow_playlist,
            &self.status,
            &out_dir,
        );

        let id: String = (0..6)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect();

        let job = Job {
            id,
            url: url.clone(),
            title: url.clone(),
            preset: preset_id.to_string(),
            container: container.to_string(),
            status: JobStatus::Queued,
            phase: "Queued in download list...".to_string(),
            percent: 0.0,
            speed: String::new(),
            eta: String::new(),
            total_size: String::new(),
            output_file: String::new(),
            output_dir: out_dir.to_string_lossy().to_string(),
            error: None,
            logs: Vec::new(),
            show_logs: false,
            stream_count: 0,
            last_destination: String::new(),
            args,
            child_pid: None,
        };

        self.job_manager.queue_job(job, &self.status, ctx);
        self.single_url.clear();
        self.active_tab = ActiveTab::Queue;
    }

    pub fn start_custom_download(
        &mut self,
        url: &str,
        title: &str,
        video_id: Option<&str>,
        audio_id: Option<&str>,
        video_only: bool,
        audio_only: bool,
        ctx: egui::Context,
    ) {
        let out_dir = PathBuf::from(&self.config.output_dir);
        let preset_id = if audio_only { "audio" } else { "custom" };
        let container = CONTAINERS[self.container_index].0;
        let audio_format = AUDIO_FORMATS[self.audio_format_index];

        let args = build_download_args(
            url,
            preset_id,
            container,
            audio_format,
            video_id,
            audio_id,
            video_only,
            audio_only,
            self.embed_metadata,
            self.embed_thumbnail,
            self.subtitles,
            false,
            &self.status,
            &out_dir,
        );

        let id: String = (0..6)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect();

        let job = Job {
            id,
            url: url.to_string(),
            title: title.to_string(),
            preset: preset_id.to_string(),
            container: container.to_string(),
            status: JobStatus::Queued,
            phase: "Queued in download list...".to_string(),
            percent: 0.0,
            speed: String::new(),
            eta: String::new(),
            total_size: String::new(),
            output_file: String::new(),
            output_dir: out_dir.to_string_lossy().to_string(),
            error: None,
            logs: Vec::new(),
            show_logs: false,
            stream_count: 0,
            last_destination: String::new(),
            args,
            child_pid: None,
        };

        self.job_manager.queue_job(job, &self.status, ctx);
        self.active_tab = ActiveTab::Queue;
    }

    pub fn start_batch_download(&mut self, ctx: egui::Context) {
        let lines: Vec<String> = self
            .batch_text
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| is_valid_url(l))
            .collect();

        if lines.is_empty() {
            return;
        }

        let preset_id = PRESETS[self.preset_index].0;
        let container = CONTAINERS[self.container_index].0;
        let audio_format = AUDIO_FORMATS[self.audio_format_index];
        let out_dir = PathBuf::from(&self.config.output_dir);

        for url in lines {
            let args = build_download_args(
                &url,
                preset_id,
                container,
                audio_format,
                None,
                None,
                false,
                false,
                self.embed_metadata,
                self.embed_thumbnail,
                self.subtitles,
                self.allow_playlist,
                &self.status,
                &out_dir,
            );

            let id: String = (0..6)
                .map(|_| format!("{:02x}", rand::random::<u8>()))
                .collect();

            let job = Job {
                id,
                url: url.clone(),
                title: url.clone(),
                preset: preset_id.to_string(),
                container: container.to_string(),
                status: JobStatus::Queued,
                phase: "Queued in download list...".to_string(),
                percent: 0.0,
                speed: String::new(),
                eta: String::new(),
                total_size: String::new(),
                output_file: String::new(),
                output_dir: out_dir.to_string_lossy().to_string(),
                error: None,
                logs: Vec::new(),
                show_logs: false,
                stream_count: 0,
                last_destination: String::new(),
                args,
                child_pid: None,
            };

            self.job_manager.queue_job(job, &self.status, ctx.clone());
        }

        self.batch_text.clear();
        self.active_tab = ActiveTab::Queue;
    }

    pub fn inspect_url(&mut self, url: String, ctx: egui::Context) {
        if !is_valid_url(&url) {
            self.inspection_result = Some(Err("Invalid URL".to_string()));
            return;
        }

        let ytdlp_path = match self.status.ytdlp.path.as_deref() {
            Some(p) => PathBuf::from(p),
            None => {
                self.inspection_result = Some(Err("yt-dlp.exe not found".to_string()));
                return;
            }
        };

        self.is_inspecting = true;
        self.inspection_result = None;
        self.inspector_url = url.clone();
        self.active_tab = ActiveTab::Inspector;

        let ws = self.workspace.clone();

        tokio::spawn(async move {
            let res = fetch_media_info(&url, &ytdlp_path, &ws).await;
            INSPECTION_SLOT.lock().unwrap().replace(res);
            ctx.request_repaint();
        });
    }

    /// Renders a sleek, tactile progress bar without any stuck circles or spinners
    fn render_clean_progress_bar(&self, ui: &mut egui::Ui, percent: f64, status: &JobStatus) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), egui::Sense::hover());
        let corner_radius = CornerRadius::same(4);

        // Background track (dark recessed groove)
        ui.painter().rect_filled(rect, corner_radius, Color32::from_rgb(14, 14, 18));
        ui.painter().rect_stroke(rect, corner_radius, Stroke::new(1.0_f32, Color32::from_rgb(36, 36, 44)), egui::StrokeKind::Inside);

        let fill_color = match status {
            JobStatus::Queued => Color32::from_rgb(120, 120, 130),
            JobStatus::Running => Color32::from_rgb(255, 92, 0),      // Warm neon orange
            JobStatus::Merging => Color32::from_rgb(70, 170, 255),    // Cyan
            JobStatus::Completed => Color32::from_rgb(60, 210, 120),  // Green
            JobStatus::Error => Color32::from_rgb(255, 70, 70),       // Red
            JobStatus::Cancelled => Color32::from_rgb(130, 130, 140),
        };

        let fraction = (percent / 100.0).clamp(0.0, 1.0) as f32;
        if fraction > 0.005 {
            let filled_width = rect.width() * fraction;
            let filled_rect = Rect::from_min_size(rect.min, Vec2::new(filled_width, rect.height()));
            ui.painter().rect_filled(filled_rect, corner_radius, fill_color);
        }

        // Percentage text centered cleanly over the bar
        let text = format!("{:.1}%", percent);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::monospace(11.0),
            Color32::WHITE,
        );
    }
}

static INSPECTION_SLOT: std::sync::LazyLock<
    std::sync::Mutex<Option<Result<MediaInspection, String>>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(None));

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check if async inspection finished
        if let Some(res) = INSPECTION_SLOT.lock().unwrap().take() {
            self.inspection_result = Some(res);
            self.is_inspecting = false;
        }

        // Top Hardware Header
        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(14, 14, 18))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // App Icon Artwork
                    if let Some(ref tex) = self.logo_texture {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(Vec2::new(36.0, 36.0))
                                .corner_radius(CornerRadius::same(6)),
                        );
                    } else {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(255, 92, 0));
                    }

                    ui.add_space(8.0);

                    ui.vertical(|ui| {
                        ui.heading(
                            RichText::new("NO-HASSLE DOWNLOADER")
                                .strong()
                                .color(Color32::WHITE)
                                .size(16.0),
                        );
                        ui.label(
                            RichText::new("Universal Media Downloader (YouTube, X, TikTok, 1000+ sites)")
                                .color(Color32::from_rgb(160, 160, 170))
                                .size(11.0),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("⚙ Settings").size(12.0))
                            .clicked()
                        {
                            self.settings_output_dir = self.config.output_dir.clone();
                            self.settings_ffmpeg_path = self.config.ffmpeg_path.clone();
                            self.show_settings = true;
                        }

                        if ui
                            .button(RichText::new("📂 Open Folder").size(12.0))
                            .clicked()
                        {
                            self.open_output_folder();
                        }

                        ui.add_space(8.0);

                        // Tool badges
                        if self.status.ffmpeg.found {
                            ui.label(
                                RichText::new("● FFmpeg Ready")
                                    .color(Color32::from_rgb(60, 210, 120))
                                    .size(11.0),
                            );
                        } else {
                            if ui
                                .button(
                                    RichText::new("▲ FFmpeg Missing (Set Path)")
                                        .color(Color32::from_rgb(255, 180, 50))
                                        .size(11.0),
                                )
                                .clicked()
                            {
                                self.show_settings = true;
                            }
                        }

                        if self.status.ytdlp.found {
                            let ver = self.status.ytdlp.version.as_deref().unwrap_or("OK");
                            ui.label(
                                RichText::new(format!("● yt-dlp {}", ver))
                                    .color(Color32::from_rgb(60, 210, 120))
                                    .size(11.0),
                            );
                        } else {
                            ui.label(
                                RichText::new("✕ yt-dlp Missing")
                                    .color(Color32::from_rgb(255, 70, 70))
                                    .size(11.0),
                            );
                        }
                    });
                });
            });

        // Navigation Bar
        let active_jobs_count = {
            let list = self.job_manager.jobs.lock().unwrap();
            list.iter()
                .filter(|j| {
                    j.status == JobStatus::Running
                        || j.status == JobStatus::Merging
                        || j.status == JobStatus::Queued
                })
                .count()
        };

        let lib_count = self.library_files.len();

        let mut tab_to_switch = None;

        egui::TopBottomPanel::top("nav_panel")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(22, 22, 28))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let mut render_btn = |target: ActiveTab, label: &str| {
                        let is_selected = self.active_tab == target;
                        let text = if is_selected {
                            RichText::new(label)
                                .color(Color32::WHITE)
                                .strong()
                        } else {
                            RichText::new(label).color(Color32::from_rgb(160, 160, 175))
                        };

                        let fill = if is_selected {
                            Color32::from_rgb(255, 92, 0)
                        } else {
                            Color32::from_rgb(32, 32, 40)
                        };

                        let btn = egui::Button::new(text)
                            .fill(fill)
                            .min_size(Vec2::new(125.0, 30.0));

                        if ui.add(btn).clicked() {
                            tab_to_switch = Some(target);
                        }
                    };

                    render_btn(ActiveTab::SingleDownload, "⬇ Single URL");
                    render_btn(ActiveTab::BatchDownload, "📋 Batch List");
                    render_btn(ActiveTab::Inspector, "🔍 Stream Inspector");

                    let queue_label = if active_jobs_count > 0 {
                        format!("⚡ Queue ({})", active_jobs_count)
                    } else {
                        "⚡ Queue".to_string()
                    };
                    render_btn(ActiveTab::Queue, &queue_label);

                    let lib_label = format!("📂 Files ({})", lib_count);
                    render_btn(ActiveTab::Library, &lib_label);
                });
            });

        if let Some(target) = tab_to_switch {
            self.active_tab = target;
            if target == ActiveTab::Library {
                self.refresh_library();
            }
        }

        // Warning banner if FFmpeg is missing
        if !self.status.ffmpeg.found {
            egui::TopBottomPanel::top("warning_panel")
                .frame(
                    egui::Frame::new()
                        .fill(Color32::from_rgb(45, 30, 10))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(120, 80, 20)))
                        .inner_margin(Margin::symmetric(14, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("▲ FFmpeg is missing — High-quality video merging (1080p, 4K) requires ffmpeg.exe.")
                                .color(Color32::from_rgb(255, 190, 60))
                                .size(12.0),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Locate FFmpeg in Settings").clicked() {
                                self.show_settings = true;
                            }
                            if ui.button("Re-check").clicked() {
                                self.refresh_tools();
                            }
                        });
                    });
                });
        }

        // Main Content Deck
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(18, 18, 22))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                match self.active_tab {
                    ActiveTab::SingleDownload => self.ui_single_download(ui, ctx.clone()),
                    ActiveTab::BatchDownload => self.ui_batch_download(ui, ctx.clone()),
                    ActiveTab::Inspector => self.ui_inspector(ui, ctx.clone()),
                    ActiveTab::Queue => self.ui_queue(ui, ctx.clone()),
                    ActiveTab::Library => self.ui_library(ui),
                }
            });

        // Settings Dialog Modal
        if self.show_settings {
            self.ui_settings_modal(ctx);
        }
    }
}

impl DesktopApp {
    fn ui_single_download(&mut self, ui: &mut egui::Ui, ctx: egui::Context) {
        ui.vertical(|ui| {
            // URL Input Card
            egui::Frame::new()
                .fill(Color32::from_rgb(26, 26, 32))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.label(RichText::new("MEDIA URL").monospace().size(11.0).color(Color32::from_rgb(255, 122, 41)));
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        let text_edit = egui::TextEdit::singleline(&mut self.single_url)
                            .hint_text("Paste YouTube, X/Twitter, TikTok, Instagram, Reddit, Twitch URL...")
                            .font(egui::TextStyle::Body)
                            .desired_width(ui.available_width() - 220.0);
                        ui.add(text_edit);

                        if ui.button(RichText::new("📋 Paste").size(12.0)).clicked() {
                            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                if let Ok(text) = clipboard.get_text() {
                                    self.single_url = text.trim().to_string();
                                }
                            }
                        }

                        if ui.button(RichText::new("✕ Clear").size(12.0)).clicked() {
                            self.single_url.clear();
                        }

                        if ui.button(RichText::new("🔍 Inspect").size(12.0)).clicked() {
                            let url = self.single_url.trim().to_string();
                            if !url.is_empty() {
                                self.inspect_url(url, ctx.clone());
                            }
                        }
                    });
                });

            ui.add_space(12.0);

            // Format Configuration Card
            egui::Frame::new()
                .fill(Color32::from_rgb(26, 26, 32))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.label(RichText::new("DOWNLOAD PRESETS & QUALITY").monospace().size(11.0).color(Color32::from_rgb(255, 122, 41)));
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label("Preset:");
                        egui::ComboBox::from_id_salt("preset_combo")
                            .width(300.0)
                            .selected_text(PRESETS[self.preset_index].1)
                            .show_ui(ui, |ui| {
                                for (idx, (_, label)) in PRESETS.iter().enumerate() {
                                    ui.selectable_value(&mut self.preset_index, idx, *label);
                                }
                            });

                        ui.add_space(16.0);

                        if PRESETS[self.preset_index].0 == "audio" {
                            ui.label("Audio Format:");
                            egui::ComboBox::from_id_salt("audio_fmt_combo")
                                .width(120.0)
                                .selected_text(AUDIO_FORMATS[self.audio_format_index].to_uppercase())
                                .show_ui(ui, |ui| {
                                    for (idx, fmt) in AUDIO_FORMATS.iter().enumerate() {
                                        ui.selectable_value(&mut self.audio_format_index, idx, fmt.to_uppercase());
                                    }
                                });
                        } else {
                            ui.label("Container:");
                            egui::ComboBox::from_id_salt("container_combo")
                                .width(280.0)
                                .selected_text(CONTAINERS[self.container_index].1)
                                .show_ui(ui, |ui| {
                                    for (idx, (_, label)) in CONTAINERS.iter().enumerate() {
                                        ui.selectable_value(&mut self.container_index, idx, *label);
                                    }
                                });
                        }
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.embed_metadata, "Embed Metadata & Tags");
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.embed_thumbnail, "Embed Thumbnail Artwork");
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.subtitles, "Download Subtitles");
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.allow_playlist, "Allow Full Playlist");
                    });
                });

            ui.add_space(16.0);

            // Large tactile start download button
            let can_start = is_valid_url(&self.single_url);
            let btn_text = RichText::new("⚡ START DOWNLOAD")
                .size(16.0)
                .strong()
                .color(if can_start { Color32::WHITE } else { Color32::from_rgb(120, 120, 130) });

            let btn = egui::Button::new(btn_text)
                .fill(if can_start { Color32::from_rgb(255, 92, 0) } else { Color32::from_rgb(40, 40, 48) })
                .min_size(Vec2::new(ui.available_width(), 46.0))
                .corner_radius(CornerRadius::same(6));

            if ui.add_enabled(can_start, btn).clicked() {
                self.start_single_download(ctx);
            }
        });
    }

    fn ui_batch_download(&mut self, ui: &mut egui::Ui, ctx: egui::Context) {
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(26, 26, 32))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.label(RichText::new("BATCH URLS (ONE PER LINE)").monospace().size(11.0).color(Color32::from_rgb(255, 122, 41)));
                    ui.add_space(6.0);

                    let edit = egui::TextEdit::multiline(&mut self.batch_text)
                        .hint_text("Paste multiple video links here (one per line)...\nhttps://...\nhttps://...")
                        .desired_width(ui.available_width())
                        .desired_rows(8);
                    ui.add(edit);

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let count = self.batch_text.lines().filter(|l| is_valid_url(l)).count();
                        ui.label(format!("Detected valid URLs: {}", count));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Clear").clicked() {
                                self.batch_text.clear();
                            }
                        });
                    });
                });

            ui.add_space(12.0);

            let count = self.batch_text.lines().filter(|l| is_valid_url(l)).count();
            let can_batch = count > 0;

            let btn_text = RichText::new(format!("⚡ QUEUE BATCH ({} VIDEOS)", count))
                .size(15.0)
                .strong()
                .color(if can_batch { Color32::WHITE } else { Color32::from_rgb(120, 120, 130) });

            let btn = egui::Button::new(btn_text)
                .fill(if can_batch { Color32::from_rgb(255, 92, 0) } else { Color32::from_rgb(40, 40, 48) })
                .min_size(Vec2::new(ui.available_width(), 44.0))
                .corner_radius(CornerRadius::same(6));

            if ui.add_enabled(can_batch, btn).clicked() {
                self.start_batch_download(ctx);
            }
        });
    }

    fn ui_inspector(&mut self, ui: &mut egui::Ui, ctx: egui::Context) {
        let mut custom_dl_to_start = None;
        let mut single_dl_to_start = None;
        let mut batch_dl_to_start = None;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("URL to Inspect:").size(13.0));
                let edit = egui::TextEdit::singleline(&mut self.inspector_url)
                    .hint_text("Paste any video or playlist link to inspect available streams...")
                    .desired_width(ui.available_width() - 120.0);
                ui.add(edit);

                if ui.button("🔍 Probe").clicked() {
                    let u = self.inspector_url.clone();
                    self.inspect_url(u, ctx.clone());
                }
            });

            ui.add_space(10.0);

            if self.is_inspecting {
                ui.vertical_centered(|ui| {
                    ui.add_space(30.0);
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label(RichText::new("Probing available video & audio codecs with yt-dlp...").size(14.0));
                });
                return;
            }

            if let Some(ref mut res) = self.inspection_result {
                match res {
                    Ok(MediaInspection::Single {
                        id,
                        title,
                        uploader,
                        duration_string,
                        thumbnail_url: _,
                        video_streams,
                        audio_streams,
                    }) => {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(26, 26, 32))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.heading(title.as_str());
                                ui.horizontal(|ui| {
                                    ui.label(format!("Channel: {}", uploader));
                                    ui.separator();
                                    ui.label(format!("Duration: {}", duration_string));
                                    ui.separator();
                                    ui.label(format!("ID: {}", id));
                                });
                            });

                        ui.add_space(10.0);

                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.label(RichText::new("AVAILABLE VIDEO STREAMS").strong().color(Color32::from_rgb(255, 122, 41)));
                            ui.add_space(4.0);

                            for v in video_streams {
                                ui.horizontal(|ui| {
                                    let res_str = format!("{}x{} ({}p)", v.width, v.height, v.height);
                                    ui.label(RichText::new(res_str).monospace().strong());
                                    if let Some(fps) = v.fps {
                                        ui.label(format!("{}fps", fps));
                                    }
                                    ui.label(format!("Codec: {}", v.vcodec));
                                    if let Some(tbr) = v.tbr {
                                        ui.label(format!("{}k", tbr));
                                    }
                                    if let Some(sz) = v.filesize {
                                        ui.label(format!("{:.1} MB", sz as f64 / 1_048_576.0));
                                    }

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Download (Merged Audio)").clicked() {
                                            custom_dl_to_start = Some((
                                                title.clone(),
                                                Some(v.id.clone()),
                                                None,
                                                false,
                                                false,
                                            ));
                                        }
                                        if ui.button("Video Only").clicked() {
                                            custom_dl_to_start = Some((
                                                title.clone(),
                                                Some(v.id.clone()),
                                                None,
                                                true,
                                                false,
                                            ));
                                        }
                                    });
                                });
                                ui.separator();
                            }

                            ui.add_space(12.0);
                            ui.label(RichText::new("AVAILABLE AUDIO TRACKS").strong().color(Color32::from_rgb(255, 122, 41)));
                            ui.add_space(4.0);

                            for a in audio_streams {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("{}.{}", a.id, a.ext)).monospace());
                                    ui.label(format!("Codec: {}", a.acodec));
                                    if let Some(abr) = a.abr {
                                        ui.label(format!("Bitrate: {}kbps", abr));
                                    }
                                    if let Some(sz) = a.filesize {
                                        ui.label(format!("{:.1} MB", sz as f64 / 1_048_576.0));
                                    }

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Download Audio Track").clicked() {
                                            custom_dl_to_start = Some((
                                                title.clone(),
                                                None,
                                                Some(a.id.clone()),
                                                false,
                                                true,
                                            ));
                                        }
                                    });
                                });
                                ui.separator();
                            }
                        });
                    }
                    Ok(MediaInspection::Playlist {
                        id: _,
                        title,
                        uploader,
                        video_count,
                        entries,
                    }) => {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(26, 26, 32))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.heading(format!("Playlist: {}", title));
                                ui.horizontal(|ui| {
                                    ui.label(format!("Channel: {}", uploader));
                                    ui.separator();
                                    ui.label(format!("Total Videos: {}", video_count));

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let selected_count = entries.iter().filter(|e| e.selected).count();
                                        if ui.button(format!("⚡ Queue Selected ({} Videos)", selected_count)).clicked() {
                                            let urls: Vec<String> = entries.iter().filter(|e| e.selected).map(|e| e.url.clone()).collect();
                                            batch_dl_to_start = Some(urls);
                                        }

                                        if ui.button("Deselect All").clicked() {
                                            for e in entries.iter_mut() {
                                                e.selected = false;
                                            }
                                        }

                                        if ui.button("Select All").clicked() {
                                            for e in entries.iter_mut() {
                                                e.selected = true;
                                            }
                                        }
                                    });
                                });
                            });

                        ui.add_space(10.0);

                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for item in entries.iter_mut() {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut item.selected, "");
                                    ui.label(format!("{}.", item.index));
                                    ui.label(&item.title);
                                    ui.label(format!("({})", item.duration_string));

                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Download This Video").clicked() {
                                            single_dl_to_start = Some(item.url.clone());
                                        }
                                    });
                                });
                                ui.separator();
                            }
                        });
                    }
                    Err(err) => {
                        ui.colored_label(Color32::from_rgb(255, 80, 80), format!("Inspection error: {}", err));
                    }
                }
            }
        });

        if let Some((title, v_id, a_id, v_only, a_only)) = custom_dl_to_start {
            let url = self.inspector_url.clone();
            self.start_custom_download(
                &url,
                &title,
                v_id.as_deref(),
                a_id.as_deref(),
                v_only,
                a_only,
                ctx,
            );
        } else if let Some(url) = single_dl_to_start {
            self.single_url = url;
            self.start_single_download(ctx);
        } else if let Some(urls) = batch_dl_to_start {
            self.batch_text = urls.join("\n");
            self.start_batch_download(ctx);
        }
    }

    fn ui_queue(&mut self, ui: &mut egui::Ui, ctx: egui::Context) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("DOWNLOAD QUEUE & ACTIVITY").strong().color(Color32::WHITE));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Clear Finished").clicked() {
                        self.job_manager.clear_finished(ctx.clone());
                    }
                });
            });

            ui.add_space(8.0);

            let mut jobs_to_cancel = Vec::new();
            let mut toggle_log_ids = Vec::new();

            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut list = self.job_manager.jobs.lock().unwrap();

                if list.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(RichText::new("No downloads queued or running.").color(Color32::from_rgb(140, 140, 150)));
                        ui.label(RichText::new("Paste a URL in the Download tab to get started!").color(Color32::from_rgb(100, 100, 110)));
                    });
                    return;
                }

                for job in list.iter_mut() {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(26, 26, 32))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&job.title).strong().size(13.0));
                                    ui.label(RichText::new(&job.phase).size(11.0).color(Color32::from_rgb(180, 180, 190)));
                                });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let status_color = match job.status {
                                        JobStatus::Queued => Color32::from_rgb(160, 160, 170),
                                        JobStatus::Running => Color32::from_rgb(255, 140, 0),
                                        JobStatus::Merging => Color32::from_rgb(70, 170, 255),
                                        JobStatus::Completed => Color32::from_rgb(60, 210, 120),
                                        JobStatus::Error => Color32::from_rgb(255, 70, 70),
                                        JobStatus::Cancelled => Color32::from_rgb(180, 180, 180),
                                    };

                                    ui.label(RichText::new(job.status.as_str()).strong().color(status_color));

                                    if job.status == JobStatus::Running || job.status == JobStatus::Queued || job.status == JobStatus::Merging {
                                        if ui.button(RichText::new("Cancel").color(Color32::from_rgb(255, 100, 100))).clicked() {
                                            jobs_to_cancel.push(job.id.clone());
                                        }
                                    }
                                });
                            });

                            ui.add_space(6.0);

                            // Custom sleek progress bar without stuck circles or spinners
                            self.render_clean_progress_bar(ui, job.percent, &job.status);

                            ui.add_space(4.0);

                            ui.horizontal(|ui| {
                                if !job.speed.is_empty() {
                                    ui.label(format!("Speed: {}", job.speed));
                                    ui.separator();
                                }
                                if !job.eta.is_empty() {
                                    ui.label(format!("ETA: {}", job.eta));
                                    ui.separator();
                                }
                                if !job.total_size.is_empty() {
                                    ui.label(format!("Size: {}", job.total_size));
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let log_btn_text = if job.show_logs { "Hide Logs" } else { "Show Logs" };
                                    if ui.button(RichText::new(log_btn_text).size(10.0)).clicked() {
                                        toggle_log_ids.push(job.id.clone());
                                    }
                                });
                            });

                            if job.show_logs {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(14, 14, 18))
                                    .inner_margin(Margin::same(6))
                                    .corner_radius(CornerRadius::same(4))
                                    .show(ui, |ui| {
                                        egui::ScrollArea::vertical()
                                            .max_height(120.0)
                                            .stick_to_bottom(true)
                                            .show(ui, |ui| {
                                                for line in job.logs.iter().rev().take(20).rev() {
                                                    ui.label(RichText::new(line).monospace().size(10.0).color(Color32::from_rgb(170, 170, 180)));
                                                }
                                            });
                                    });
                            }
                        });

                    ui.add_space(8.0);
                }
            });

            for id in jobs_to_cancel {
                self.job_manager.cancel_job(&id, ctx.clone());
            }

            {
                let mut list = self.job_manager.jobs.lock().unwrap();
                for id in toggle_log_ids {
                    if let Some(j) = list.iter_mut().find(|j| j.id == id) {
                        j.show_logs = !j.show_logs;
                    }
                }
            }
        });
    }

    fn ui_library(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("DOWNLOADED FILES LIBRARY").strong().color(Color32::WHITE));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("📂 Open Folder in Explorer").clicked() {
                        self.open_output_folder();
                    }
                    if ui.button("🔄 Refresh").clicked() {
                        self.refresh_library();
                    }
                });
            });

            ui.add_space(6.0);

            // Search Filter Bar
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.library_search)
                        .hint_text("Filter files by name...")
                        .desired_width(ui.available_width() - 80.0),
                );
                if ui.button("Clear").clicked() {
                    self.library_search.clear();
                }
            });

            ui.add_space(8.0);

            let search_term = self.library_search.trim().to_lowercase();
            let filtered_files: Vec<LibraryItem> = self
                .library_files
                .iter()
                .filter(|f| search_term.is_empty() || f.name.to_lowercase().contains(&search_term))
                .cloned()
                .collect();

            if filtered_files.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(RichText::new("No files match your search.").color(Color32::from_rgb(140, 140, 150)));
                });
                return;
            }

            let mut file_to_open = None;
            let mut file_to_delete = None;

            egui::ScrollArea::vertical().show(ui, |ui| {
                for item in &filtered_files {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(26, 26, 32))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(42, 42, 52)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&item.name).strong().size(13.0));
                                    ui.label(format!("{:.2} MB | {}", item.size_mb, item.modified_str));
                                });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("🗑 Delete").clicked() {
                                        file_to_delete = Some(item.full_path.clone());
                                    }
                                    if ui.button("▶ Play / Open").clicked() {
                                        file_to_open = Some(item.full_path.clone());
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            });

            if let Some(p) = file_to_open {
                self.open_file(&p);
            }
            if let Some(p) = file_to_delete {
                self.delete_library_file(&p);
            }
        });
    }

    fn ui_settings_modal(&mut self, ctx: &egui::Context) {
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .min_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("Downloads Output Directory").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_output_dir)
                            .desired_width(ui.available_width() - 90.0),
                    );
                    if ui.button("Browse...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.settings_output_dir = path.to_string_lossy().to_string();
                        }
                    }
                });

                ui.add_space(10.0);
                ui.label(RichText::new("Custom FFmpeg Path (or leave empty for auto-detect)").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_ffmpeg_path)
                            .desired_width(ui.available_width() - 90.0),
                    );
                    if ui.button("Browse...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.settings_ffmpeg_path = path.to_string_lossy().to_string();
                        }
                    }
                });

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Save Settings").strong()).clicked() {
                        let trimmed_out = self.settings_output_dir.trim().to_string();
                        if !trimmed_out.is_empty() {
                            let _ = std::fs::create_dir_all(&trimmed_out);
                            self.config.output_dir = trimmed_out;
                        }
                        self.config.ffmpeg_path = self.settings_ffmpeg_path.trim().to_string();

                        let _ = save_config(&self.workspace, &self.config);
                        self.refresh_tools();
                        self.refresh_library();
                        self.show_settings = false;
                    }

                    if ui.button("Cancel").clicked() {
                        self.show_settings = false;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Re-check Tools").clicked() {
                            self.refresh_tools();
                        }
                    });
                });
            });
    }
}
