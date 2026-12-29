use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Vec2};
use robius_file_picker::{FileDialog, LocalFile};
use serde::{Deserialize, Serialize};
use alhazen_core::{Player, VideoFrame};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(8, 8, 9);
const PANEL: Color32 = Color32::from_rgb(22, 22, 24);
const PANEL_ALT: Color32 = Color32::from_rgb(36, 36, 39);
const PANEL_HI: Color32 = Color32::from_rgb(55, 55, 59);
const PURPLE: Color32 = Color32::from_rgb(45, 164, 255);
const CYAN: Color32 = Color32::from_rgb(95, 198, 255);
const GREEN: Color32 = Color32::from_rgb(108, 220, 177);
const TEXT: Color32 = Color32::from_rgb(239, 242, 250);
const MUTED: Color32 = Color32::from_rgb(151, 162, 183);
const RED: Color32 = Color32::from_rgb(255, 126, 140);

const DEFAULT_CLIP_LENGTH_MS: u64 = 8_000;
const MAX_TRIM_MS: u64 = 60_000;
const MIN_CLIP_MS: u64 = 250;

// Desktop picker filters use these extensions. On Android, the native video
// picker uses the system-wide video category and is not restricted to this list.
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "qt", "avi", "mkv", "webm", "wmv", "asf", "flv",
    "f4v", "ogv", "ogm", "mpg", "mpeg", "mpe", "m2v", "mp2", "mts", "m2ts",
    "m2t", "ts", "3gp", "3g2", "mxf", "vob", "rm", "rmvb", "divx", "m4p",
    "m1v", "mpv", "mjpeg", "mjpg", "dv", "y4m", "ivf", "h264", "264",
    "h265", "265", "hevc", "av1", "nut",
];
const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "aac", "m4a", "flac", "wav", "ogg", "oga", "opus", "aiff", "aif",
    "alac", "mid", "midi", "wma", "amr",
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum MediaAssetKind { Video, Audio, Image }

impl Default for MediaAssetKind {
    fn default() -> Self { Self::Video }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MobileTab { Home, Edit, Media, Audio, Text, Stickers, Effects, Overlay, Captions, Filters, Favorites, Sequence, Transitions, Ai, Canvas, Export }

impl MobileTab {
    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Edit => "Edit",
            Self::Media => "Media",
            Self::Audio => "Audio",
            Self::Text => "Text",
            Self::Stickers => "Stickers",
            Self::Effects => "Effects",
            Self::Overlay => "Overlay",
            Self::Captions => "Captions",
            Self::Filters => "Filters",
            Self::Favorites => "Favorites",
            Self::Sequence => "Sequence",
            Self::Transitions => "Transitions",
            Self::Ai => "AI",
            Self::Canvas => "Canvas",
            Self::Export => "Export",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Home => "⌂",
            Self::Edit => "✂",
            Self::Media => "＋",
            Self::Audio => "♫",
            Self::Text => "T",
            Self::Stickers => "☺",
            Self::Effects => "✧",
            Self::Overlay => "▧",
            Self::Captions => "▤",
            Self::Filters => "◉",
            Self::Favorites => "★",
            Self::Sequence => "☷",
            Self::Transitions => "⇄",
            Self::Ai => "✦",
            Self::Canvas => "▣",
            Self::Export => "⇧",
        }
    }
}struct ImportedMedia {
    name: String,
    path: PathBuf,
    duration_ms: Option<u64>,
    kind: MediaAssetKind,
    _backing_file: Option<LocalFile>,
}

#[derive(Clone, Serialize, Deserialize)]
struct TransformKeyframe {
    time_ms: u64,
    position_x: f32,
    position_y: f32,
    scale: f32,
    opacity: f32,
}

#[derive(Clone, Serialize, Deserialize)]
struct TimelineClip {
    asset_index: usize,
    track_index: usize,
    timeline_start_ms: u64,
    trim_in_ms: u64,
    trim_out_ms: u64,
    #[serde(default = "default_speed")]
    speed: f32,
    #[serde(default = "default_volume")]
    volume: f32,
    #[serde(default)]
    muted: bool,
    #[serde(default = "default_contrast")]
    contrast: f32,
    #[serde(default = "default_saturation")]
    saturation: f32,
    #[serde(default)]
    brightness: f32,
    #[serde(default)]
    fade_in_ms: u64,
    #[serde(default)]
    fade_out_ms: u64,
    #[serde(default)]
    overlay_text: String,
    #[serde(default = "default_overlay_size")]
    overlay_size: f32,
    #[serde(default)]
    overlay_y: f32,
    #[serde(default)]
    overlay_gradient: bool,
    #[serde(default)]
    overlay_shadow: bool,
    #[serde(default)]
    overlay_stroke: f32,
    #[serde(default)]
    favorite: bool,
    #[serde(default = "default_scale")]
    scale: f32,
    #[serde(default)]
    position_x: f32,
    #[serde(default)]
    position_y: f32,
    #[serde(default = "default_opacity")]
    opacity: f32,
    #[serde(default)]
    keyframes: Vec<TransformKeyframe>,
    #[serde(default)]
    chroma_key_strength: f32,
    #[serde(default)]
    crop_left: f32,
    #[serde(default)]
    crop_right: f32,
    #[serde(default)]
    crop_top: f32,
    #[serde(default)]
    crop_bottom: f32,
}

impl TimelineClip {
    fn duration_ms(&self) -> u64 {
        let source_duration = self.trim_out_ms.saturating_sub(self.trim_in_ms);
        (source_duration as f64 / self.speed.clamp(0.25, 4.0) as f64)
            .round().clamp(0.0, u64::MAX as f64) as u64
    }

    fn timeline_end_ms(&self) -> u64 {
        self.timeline_start_ms.saturating_add(self.duration_ms())
    }

    fn transform_at(&self, time_ms: u64) -> (f32, f32, f32, f32) {
        if self.keyframes.is_empty() {
            return (self.scale, self.position_x, self.position_y, self.opacity);
        }
        let mut frames = self.keyframes.iter().collect::<Vec<_>>();
        frames.sort_by_key(|frame| frame.time_ms);
        let Some(first) = frames.first() else {
            return (self.scale, self.position_x, self.position_y, self.opacity);
        };
        if time_ms <= first.time_ms {
            return (first.scale, first.position_x, first.position_y, first.opacity);
        }
        let Some(last) = frames.last() else { unreachable!() };
        if time_ms >= last.time_ms {
            return (last.scale, last.position_x, last.position_y, last.opacity);
        }
        for pair in frames.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if time_ms >= left.time_ms && time_ms <= right.time_ms {
                let span = right.time_ms.saturating_sub(left.time_ms).max(1) as f32;
                let t = (time_ms.saturating_sub(left.time_ms) as f32 / span).clamp(0.0, 1.0);
                return (
                    lerp(left.scale, right.scale, t),
                    lerp(left.position_x, right.position_x, t),
                    lerp(left.position_y, right.position_y, t),
                    lerp(left.opacity, right.opacity, t),
                );
            }
        }
        (last.scale, last.position_x, last.position_y, last.opacity)
    }
}

#[derive(Serialize, Deserialize)]
struct ProjectMedia {
    name: String,
    path: PathBuf,
    duration_ms: Option<u64>,
    #[serde(default)]
    kind: MediaAssetKind,
}

#[derive(Serialize, Deserialize)]
struct ProjectDocument {
    schema_version: u32,
    project_name: String,
    media: Vec<ProjectMedia>,
    clips: Vec<TimelineClip>,
    tracks: Vec<String>,
    playhead_ms: u64,
    zoom: f32,
    #[serde(default)]
    bookmarks: Vec<u64>,
    export: ExportSettings,
}

#[derive(Clone)]
struct EditorSnapshot {
    clips: Vec<TimelineClip>,
    tracks: Vec<String>,
    selected_media: Option<usize>,
    selected_clip: Option<usize>,
    playhead_ms: u64,
    zoom: f32,
}

enum PickerMessage {
    Imported(String, PathBuf, LocalFile, MediaAssetKind),
    ProjectLoaded(Result<ProjectDocument, String>),
    ProjectSaved(String),
    PlaybackOpened(Result<(usize, Player, u64, f32, f32, bool), String>),
    ImagePreviewLoaded(Result<(usize, u32, u32, Vec<u8>), String>),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ExportFormat {
    Mp4,
    Mkv,
    Mov,
    WebM,
    Avi,
    Gif,
    Mp3,
    Wav,
}

impl ExportFormat {
    fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Mov => "MOV",
            Self::WebM => "WebM",
            Self::Avi => "AVI",
            Self::Gif => "GIF",
            Self::Mp3 => "MP3 audio",
            Self::Wav => "WAV audio",
        }
    }

    fn is_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Mkv | Self::Mov | Self::WebM | Self::Avi | Self::Gif)
    }

    fn video_codecs(self) -> &'static [VideoCodec] {
        use VideoCodec::*;
        match self {
            Self::Mp4 => &[H264, H265, Av1],
            Self::Mkv => &[H264, H265, Av1, Vp9],
            Self::Mov => &[H264, H265, ProRes],
            Self::WebM => &[Vp9, Av1],
            Self::Avi => &[H264, Mpeg4, Mjpeg],
            Self::Gif | Self::Mp3 | Self::Wav => &[],
        }
    }

    fn audio_codecs(self) -> &'static [AudioCodec] {
        use AudioCodec::*;
        match self {
            Self::Mp4 => &[Aac, Mp3],
            Self::Mkv => &[Aac, Opus, Flac, Pcm, Mp3],
            Self::Mov => &[Aac, Pcm],
            Self::WebM => &[Opus, Vorbis],
            Self::Avi => &[Mp3, Pcm],
            Self::Gif => &[],
            Self::Mp3 => &[Mp3],
            Self::Wav => &[Pcm],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum VideoCodec {
    H264,
    H265,
    Av1,
    Vp9,
    ProRes,
    Mpeg4,
    Mjpeg,
}

impl VideoCodec {
    fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264 / AVC",
            Self::H265 => "H.265 / HEVC",
            Self::Av1 => "AV1",
            Self::Vp9 => "VP9",
            Self::ProRes => "Apple ProRes",
            Self::Mpeg4 => "MPEG-4 Part 2",
            Self::Mjpeg => "Motion JPEG",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum AudioCodec {
    Aac,
    Opus,
    Mp3,
    Flac,
    Pcm,
    Vorbis,
}

impl AudioCodec {
    fn label(self) -> &'static str {
        match self {
            Self::Aac => "AAC",
            Self::Opus => "Opus",
            Self::Mp3 => "MP3",
            Self::Flac => "FLAC",
            Self::Pcm => "PCM",
            Self::Vorbis => "Vorbis",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ResolutionPreset {
    P480,
    P720,
    P1080,
    P1440,
    P2160,
    Portrait720,
    Portrait1080,
    Square1080,
    Custom,
}

impl ResolutionPreset {
    fn label(self) -> &'static str {
        match self {
            Self::P480 => "854 × 480 (480p)",
            Self::P720 => "1280 × 720 (720p)",
            Self::P1080 => "1920 × 1080 (1080p)",
            Self::P1440 => "2560 × 1440 (1440p / 2K)",
            Self::P2160 => "3840 × 2160 (2160p / 4K)",
            Self::Portrait720 => "720 × 1280 (720p portrait)",
            Self::Portrait1080 => "1080 × 1920 (1080p portrait)",
            Self::Square1080 => "1080 × 1080 (square)",
            Self::Custom => "Custom dimensions",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum EncoderMode {
    Auto,
    Hardware,
    Software,
}

impl EncoderMode {
    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic (recommended)",
            Self::Hardware => "Hardware encoder",
            Self::Software => "Software encoder",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum AudioChannels {
    Mono,
    Stereo,
    Surround51,
}

impl AudioChannels {
    fn label(self) -> &'static str {
        match self {
            Self::Mono => "Mono",
            Self::Stereo => "Stereo",
            Self::Surround51 => "5.1 surround",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct ExportSettings {
    format: ExportFormat,
    fps: u32,
    resolution: ResolutionPreset,
    custom_width: u32,
    custom_height: u32,
    video_codec: VideoCodec,
    audio_codec: AudioCodec,
    encoder: EncoderMode,
    quality: u32,
    video_bitrate_mbps: f32,
    include_audio: bool,
    audio_bitrate_kbps: u32,
    audio_sample_rate: u32,
    audio_channels: AudioChannels,
    output_name: String,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: ExportFormat::Mp4,
            fps: 60,
            resolution: ResolutionPreset::P1080,
            custom_width: 1920,
            custom_height: 1080,
            video_codec: VideoCodec::H264,
            audio_codec: AudioCodec::Aac,
            encoder: EncoderMode::Auto,
            quality: 85,
            video_bitrate_mbps: 12.0,
            include_audio: true,
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48_000,
            audio_channels: AudioChannels::Stereo,
            output_name: "CatCup Export".to_owned(),
        }
    }
}

impl ExportSettings {
    fn normalize_codecs(&mut self) {
        let video_codecs = self.format.video_codecs();
        if let Some(first) = video_codecs.first() {
            if !video_codecs.contains(&self.video_codec) {
                self.video_codec = *first;
            }
        }

        let audio_codecs = self.format.audio_codecs();
        if let Some(first) = audio_codecs.first() {
            if !audio_codecs.contains(&self.audio_codec) {
                self.audio_codec = *first;
            }
        }

        if self.format == ExportFormat::Gif {
            self.include_audio = false;
        }
    }
}

pub struct CatCup {
    project_name: String,
    media: Vec<ImportedMedia>,
    clips: Vec<TimelineClip>,
    tracks: Vec<String>,
    selected_media: Option<usize>,
    selected_clip: Option<usize>,
    clip_clipboard: Option<TimelineClip>,
    bookmarks: Vec<u64>,
    playhead_ms: u64,
    zoom: f32,
    is_playing: bool,
    show_export_settings: bool,
    export: ExportSettings,
    status: String,
    import_tx: Sender<PickerMessage>,
    import_rx: Receiver<PickerMessage>,
    undo_stack: Vec<EditorSnapshot>,
    redo_stack: Vec<EditorSnapshot>,
    drag_origin: Option<(usize, u64, usize)>,
    media_storage_dir: PathBuf,
    autosave_path: PathBuf,
    last_autosave: Instant,
    is_dirty: bool,
    mobile_tab: MobileTab,
    player: Option<Player>,
    player_asset_index: Option<usize>,
    preview_texture: Option<egui::TextureHandle>,
    preview_aspect: f32,
    last_preview_pts: Option<Duration>,
}

impl CatCup {
    pub fn new() -> Self {
        let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::with_media_dir(base.join(".catcup").join("media"))
    }

    pub fn with_media_dir(media_storage_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&media_storage_dir);
        let autosave_path = media_storage_dir.join("autosave.catcup");
        let (import_tx, import_rx) = mpsc::channel();
        let mut app = Self {
            project_name: "Untitled project".to_owned(),
            media: Vec::new(),
            clips: Vec::new(),
            tracks: vec!["V2".to_owned(), "V1".to_owned(), "A1".to_owned()],
            selected_media: None,
            selected_clip: None,
            clip_clipboard: None,
            bookmarks: Vec::new(),
            playhead_ms: 0,
            zoom: 1.0,
            is_playing: false,
            show_export_settings: false,
            export: ExportSettings::default(),
            status: "Import a video or photo to start your first CatCup project.".to_owned(),
            import_tx,
            import_rx,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag_origin: None,
            media_storage_dir,
            autosave_path,
            last_autosave: Instant::now(),
            is_dirty: false,
            mobile_tab: MobileTab::Home,
            player: None,
            player_asset_index: None,
            preview_texture: None,
            preview_aspect: 16.0 / 9.0,
            last_preview_pts: None,
        };

        if let Ok(bytes) = std::fs::read(&app.autosave_path) {
            if let Ok(document) = serde_json::from_slice::<ProjectDocument>(&bytes) {
                if document.schema_version == 1 {
                    app.restore_project_document(document);
                    app.mobile_tab = MobileTab::Edit;
                    app.status = "Recovered the last autosaved CatCup project.".to_owned();
                }
            }
        }
        app
    }



    fn project_document(&self) -> ProjectDocument {
        ProjectDocument {
            schema_version: 1,
            project_name: self.project_name.clone(),
            media: self.media.iter().map(|asset| ProjectMedia {
                name: asset.name.clone(),
                path: asset.path.clone(),
                duration_ms: asset.duration_ms,
                kind: asset.kind,
            }).collect(),
            clips: self.clips.clone(),
            tracks: self.tracks.clone(),
            playhead_ms: self.playhead_ms,
            zoom: self.zoom,
            bookmarks: self.bookmarks.clone(),
            export: self.export.clone(),
        }
    }

    fn restore_project_document(&mut self, document: ProjectDocument) {
        if document.schema_version != 1 {
            self.status = "This CatCup project uses an unsupported project schema.".to_owned();
            return;
        }
        self.project_name = document.project_name;
        self.media = document.media.into_iter().map(|asset| ImportedMedia {
            name: asset.name,
            path: asset.path,
            duration_ms: asset.duration_ms,
            kind: asset.kind,
            _backing_file: None,
        }).collect();
        let missing = self.media.iter().filter(|asset| !asset.path.exists()).count();
        let track_count = document.tracks.len();
        self.clips = document.clips.into_iter()
            .filter(|clip| clip.asset_index < self.media.len() && clip.track_index < track_count)
            .collect();
        self.tracks = if document.tracks.is_empty() {
            vec!["V2".to_owned(), "V1".to_owned(), "A1".to_owned()]
        } else {
            document.tracks
        };
        self.playhead_ms = document.playhead_ms;
        self.zoom = document.zoom.clamp(0.5, 2.5);
        self.bookmarks = document.bookmarks;
        self.export = document.export;
        self.selected_media = (!self.media.is_empty()).then_some(0);
        self.selected_clip = None;
        self.player = None;
        self.player_asset_index = None;
        self.preview_texture = None;
        self.last_preview_pts = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.is_dirty = false;
        self.status = if missing == 0 {
            "Project opened. Media paths were restored.".to_owned()
        } else {
            format!("Project opened, but {missing} source file(s) are missing. Re-import or relink those media files.")
        };
    }

    fn autosave_if_due(&mut self) {
        if !self.is_dirty || self.last_autosave.elapsed() < Duration::from_secs(10) {
            return;
        }
        match serde_json::to_vec(&self.project_document()) {
            Ok(bytes) => match std::fs::write(&self.autosave_path, bytes) {
                Ok(()) => {
                    self.last_autosave = Instant::now();
                    self.is_dirty = false;
                }
                Err(error) => {
                    self.status = format!("Autosave failed: {error}");
                    self.last_autosave = Instant::now();
                }
            },
            Err(error) => {
                self.status = format!("Autosave could not prepare project data: {error}");
                self.last_autosave = Instant::now();
            }
        }
    }

    fn start_preview(&mut self) {
        let clip = self.selected_clip.and_then(|index| self.clips.get(index).cloned());
        let asset_index = clip.as_ref().map(|clip| clip.asset_index).or(self.selected_media);
        let Some(asset_index) = asset_index else {
            self.status = "Select or add a media file before playing.".to_owned();
            return;
        };
        let start_ms = clip.as_ref().map(|clip| clip.trim_in_ms).unwrap_or(0);
        let speed = clip.as_ref().map(|clip| clip.speed).unwrap_or(1.0);
        let volume = clip.as_ref().map(|clip| clip.volume).unwrap_or(1.0);
        let muted = clip.as_ref().map(|clip| clip.muted).unwrap_or(false);
        if asset_index >= self.media.len() {
            self.status = "The selected media is missing from the media library.".to_owned();
            return;
        }

        if self.media[asset_index].kind == MediaAssetKind::Image {
            let path = self.media[asset_index].path.clone();
            let sender = self.import_tx.clone();
            self.is_playing = false;
            self.player = None;
            self.player_asset_index = Some(asset_index);
            self.preview_texture = None;
            self.last_preview_pts = None;
            self.status = "Loading photo preview…".to_owned();
            std::thread::spawn(move || {
                let result = image::open(&path)
                    .map_err(|error| format!("Could not decode this image: {error}"))
                    .map(|decoded| {
                        let thumbnail = decoded.thumbnail(1600, 1600).to_rgba8();
                        let width = thumbnail.width();
                        let height = thumbnail.height();
                        (asset_index, width, height, thumbnail.into_raw())
                    });
                let _ = sender.send(PickerMessage::ImagePreviewLoaded(result));
            });
            return;
        }

        if self.player_asset_index == Some(asset_index) {
            if let Some(player) = self.player.as_ref() {
                player.seek(Duration::from_millis(start_ms));
                player.set_speed(speed as f64);
                player.set_volume(volume);
                player.set_muted(muted);
                player.play();
                self.is_playing = true;
                self.status = "Preview playing.".to_owned();
                return;
            }
        }

        let path = self.media[asset_index].path.clone();
        let sender = self.import_tx.clone();
        self.is_playing = false;
        self.player = None;
        self.player_asset_index = None;
        self.preview_texture = None;
        self.last_preview_pts = None;
        self.status = "Opening the Rust media decoder…".to_owned();
        std::thread::spawn(move || {
            let result = crate::media_engine::open_player(path, (960, 540))
                .map(|player| (asset_index, player, start_ms, speed, volume, muted));
            let _ = sender.send(PickerMessage::PlaybackOpened(result));
        });
    }

    fn pause_preview(&mut self) {
        if let Some(player) = self.player.as_ref() {
            player.pause();
        }
        self.is_playing = false;
        self.status = "Preview paused.".to_owned();
    }

    fn update_preview_frame(&mut self, ctx: &egui::Context) {
        if self.is_playing {
            if let Some(player) = self.player.as_ref() {
                let source_position = player.position().as_millis().min(u64::MAX as u128) as u64;
                let progress = self.selected_clip.and_then(|index| self.clips.get(index))
                    .filter(|clip| Some(clip.asset_index) == self.player_asset_index)
                    .map(|clip| {
                        let bounded = source_position.clamp(clip.trim_in_ms, clip.trim_out_ms);
                        let source_delta = bounded.saturating_sub(clip.trim_in_ms);
                        let timeline_delta = (source_delta as f64 / clip.speed.clamp(0.25, 4.0) as f64).round() as u64;
                        (clip.timeline_start_ms.saturating_add(timeline_delta),
                         source_position >= clip.trim_out_ms)
                    });
                if let Some((timeline_position, reached_end)) = progress {
                    self.playhead_ms = timeline_position;
                    if reached_end {
                        player.pause();
                        self.is_playing = false;
                    }
                } else {
                    self.playhead_ms = source_position;
                }
            }
        }

        let frame = self.player.as_ref().and_then(|player| player.current_frame());
        let effect_settings = self.selected_clip.and_then(|index| self.clips.get(index))
            .map(|clip| (
                clip.brightness, clip.contrast, clip.saturation,
                clip.fade_in_ms, clip.fade_out_ms,
                clip.trim_in_ms, clip.trim_out_ms, clip.chroma_key_strength,
            ));
        if let Some(VideoFrame::Bgra { width, height, bgra, pts }) = frame {
            if self.last_preview_pts != Some(pts) && width > 0 && height > 0 {
                let (brightness, contrast, saturation, fade_in_ms, fade_out_ms, trim_in_ms, trim_out_ms, chroma_key_strength) =
                    effect_settings.unwrap_or((0.0, 1.0, 1.0, 0, 0, 0, u64::MAX, 0.0));
                let source_ms = pts.as_millis().min(u64::MAX as u128) as u64;
                let clip_local_ms = source_ms.saturating_sub(trim_in_ms);
                let remaining_ms = trim_out_ms.saturating_sub(source_ms);
                let fade_in = if fade_in_ms > 0 { (clip_local_ms as f32 / fade_in_ms as f32).clamp(0.0, 1.0) } else { 1.0 };
                let fade_out = if fade_out_ms > 0 {
                    (remaining_ms as f32 / fade_out_ms as f32).clamp(0.0, 1.0)
                } else { 1.0 };
                let fade = fade_in.min(fade_out);
                let mut rgba = Vec::with_capacity(bgra.len());
                for pixel in bgra.chunks_exact(4) {
                    let b = pixel[0] as f32;
                    let g = pixel[1] as f32;
                    let r = pixel[2] as f32;
                    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                    let adjust = |value: f32, gray: f32, sat: f32| {
                        ((((gray + (value - gray) * sat - 127.5) * contrast) + 127.5)
                            + brightness * 255.0) * fade
                    };
                    let red = adjust(r, luma, saturation).clamp(0.0, 255.0) as u8;
                    let green = adjust(g, luma, saturation).clamp(0.0, 255.0) as u8;
                    let blue = adjust(b, luma, saturation).clamp(0.0, 255.0) as u8;
                    let green_excess = (g - r.max(b) - 30.0).max(0.0) / 180.0;
                    let alpha = (pixel[3] as f32
                        * (1.0 - green_excess.clamp(0.0, 1.0) * chroma_key_strength.clamp(0.0, 1.0)))
                        .clamp(0.0, 255.0) as u8;
                    rgba.extend_from_slice(&[red, green, blue, alpha]);
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                );
                if let Some(texture) = self.preview_texture.as_mut() {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.preview_texture = Some(ctx.load_texture(
                        "catcup-live-preview",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                self.last_preview_pts = Some(pts);
            }
        }
    }

    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            clips: self.clips.clone(),
            tracks: self.tracks.clone(),
            selected_media: self.selected_media,
            selected_clip: self.selected_clip,
            playhead_ms: self.playhead_ms,
            zoom: self.zoom,
        }
    }

    fn push_undo_snapshot(&mut self, snapshot: EditorSnapshot) {
        self.is_dirty = true;
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > 80 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn push_undo(&mut self) {
        let snapshot = self.snapshot();
        self.push_undo_snapshot(snapshot);
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo_stack.pop() {
            self.redo_stack.push(self.snapshot());
            self.restore_snapshot(previous);
            self.status = "Undid the last timeline edit.".to_owned();
        } else {
            self.status = "Nothing to undo yet.".to_owned();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.snapshot());
            self.restore_snapshot(next);
            self.status = "Redid the timeline edit.".to_owned();
        } else {
            self.status = "Nothing to redo yet.".to_owned();
        }
    }

    fn restore_snapshot(&mut self, snapshot: EditorSnapshot) {
        self.clips = snapshot.clips;
        self.tracks = snapshot.tracks;
        self.selected_media = snapshot.selected_media.filter(|i| *i < self.media.len());
        self.selected_clip = snapshot.selected_clip.filter(|i| *i < self.clips.len());
        self.playhead_ms = snapshot.playhead_ms;
        self.zoom = snapshot.zoom.clamp(0.5, 2.5);
    }

    fn save_project(&mut self) {
        let document = self.project_document();

        let bytes = match serde_json::to_vec_pretty(&document) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("Could not prepare project file: {error}");
                return;
            }
        };

        let sender = self.import_tx.clone();
        let file_name = format!("{}.catcup", safe_file_stem(&self.project_name));
        match FileDialog::new()
            .set_title("Save CatCup project")
            .set_file_name(file_name)
            .set_mime_type("application/json")
            .save_data(bytes, move |result| {
                match result {
                    Ok(Some(_saved_file)) => {
                        let _ = sender.send(PickerMessage::ProjectSaved("Project saved.".to_owned()));
                    }
                    Ok(None) => {}
                    Err(error) => {
                        let _ = sender.send(PickerMessage::Failed(format!("Project save failed: {error}")));
                    }
                }
            }) {
            Ok(()) => self.status = "Choose where to save the .catcup project file.".to_owned(),
            Err(error) => self.status = format!("Could not open project save dialog: {error}"),
        }
    }

    fn open_project(&mut self) {
        let sender = self.import_tx.clone();
        match FileDialog::new()
            .set_title("Open CatCup project")
            .add_filter("CatCup project", &["catcup", "json"])
            .pick_file(move |result| {
                match result {
                    Ok(Some(file)) => {
                        let loaded = file.into_local_file()
                            .map_err(|error| format!("Could not access project file: {error}"))
                            .and_then(|local| {
                                std::fs::read(local.path())
                                    .map_err(|error| format!("Could not read project file: {error}"))
                            })
                            .and_then(|bytes| serde_json::from_slice::<ProjectDocument>(&bytes)
                                .map_err(|error| format!("Invalid CatCup project file: {error}")));
                        let _ = sender.send(PickerMessage::ProjectLoaded(loaded));
                    }
                    Ok(None) => {}
                    Err(error) => {
                        let _ = sender.send(PickerMessage::Failed(format!("Project picker failed: {error}")));
                    }
                }
            }) {
            Ok(()) => self.status = "Choose a .catcup project file.".to_owned(),
            Err(error) => self.status = format!("Could not open project picker: {error}"),
        }
    }

    fn import_video(&mut self) {
        let sender = self.import_tx.clone();
        let media_storage_dir = self.media_storage_dir.clone();
        // Use Android's document picker rather than the dedicated Photo Picker
        // video route. This avoids relying on a device-specific media-picker
        // activity and gives us a normal local-file handle for the decoder.
        let result = FileDialog::new()
            .set_title("Import video into CatCup")
            .set_mime_type("video/*")
            .add_filter("Video files", VIDEO_EXTENSIONS)
            .pick_file(move |result| match result {
                Ok(Some(file)) => {
                    let name = file.file_name()
                        .unwrap_or("Imported video")
                        .to_owned();
                    match file.into_local_file() {
                        Ok(local_file) => {
                            let copied_path = copy_media_to_storage(local_file.path(), &media_storage_dir, &name);
                            match copied_path {
                                Ok(path) => {
                                    let _ = sender.send(PickerMessage::Imported(name, path, local_file, MediaAssetKind::Video));
                                }
                                Err(error) => {
                                    let _ = sender.send(PickerMessage::Failed(format!("Could not copy imported media into CatCup storage: {error}")));
                                }
                            }
                        }
                        Err(error) => {
                            let _ = sender.send(PickerMessage::Failed(
                                format!("Could not access selected video: {error}")
                            ));
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = sender.send(PickerMessage::Failed(
                        format!("Video picker failed: {error}")
                    ));
                }
            });

        if let Err(error) = result {
            self.status = format!("Could not open video picker: {error}");
        } else {
            self.status = "Choose a video from your device.".to_owned();
        }
    }

    fn import_image(&mut self) {
        const IMAGE_EXTENSIONS: &[&str] = &[
            "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff",
        ];
        let sender = self.import_tx.clone();
        let media_storage_dir = self.media_storage_dir.clone();
        let result = FileDialog::new()
            .set_title("Import photo into CatCup")
            .set_mime_type("image/*")
            .add_filter("Image files", IMAGE_EXTENSIONS)
            .pick_file(move |result| match result {
                Ok(Some(file)) => {
                    let name = file.file_name().unwrap_or("Imported photo").to_owned();
                    match file.into_local_file() {
                        Ok(local_file) => {
                            match copy_media_to_storage(local_file.path(), &media_storage_dir, &name) {
                                Ok(path) => {
                                    let _ = sender.send(PickerMessage::Imported(name, path, local_file, MediaAssetKind::Image));
                                }
                                Err(error) => {
                                    let _ = sender.send(PickerMessage::Failed(format!("Could not copy imported photo into CatCup storage: {error}")));
                                }
                            }
                        }
                        Err(error) => {
                            let _ = sender.send(PickerMessage::Failed(format!("Could not access selected photo: {error}")));
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = sender.send(PickerMessage::Failed(format!("Photo picker failed: {error}")));
                }
            });
        if let Err(error) = result {
            self.status = format!("Could not open photo picker: {error}");
        } else {
            self.status = "Choose a photo from your device.".to_owned();
        }
    }

    fn import_audio(&mut self) {
        let sender = self.import_tx.clone();
        let media_storage_dir = self.media_storage_dir.clone();
        let result = FileDialog::new()
            .set_title("Import audio into CatCup")
            .set_mime_type("audio/*")
            .add_filter("Audio files", AUDIO_EXTENSIONS)
            .pick_file(move |result| match result {
                Ok(Some(file)) => {
                    let name = file.file_name().unwrap_or("Imported audio").to_owned();
                    match file.into_local_file() {
                        Ok(local_file) => {
                            match copy_media_to_storage(local_file.path(), &media_storage_dir, &name) {
                                Ok(path) => {
                                    let _ = sender.send(PickerMessage::Imported(name, path, local_file, MediaAssetKind::Audio));
                                }
                                Err(error) => {
                                    let _ = sender.send(PickerMessage::Failed(format!("Could not copy imported audio into CatCup storage: {error}")));
                                }
                            }
                        }
                        Err(error) => {
                            let _ = sender.send(PickerMessage::Failed(format!("Could not access selected audio: {error}")));
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = sender.send(PickerMessage::Failed(format!("Audio picker failed: {error}")));
                }
            });
        if let Err(error) = result {
            self.status = format!("Could not open audio picker: {error}");
        } else {
            self.status = "Choose an audio file from your device.".to_owned();
        }
    }

    fn receive_imports(&mut self, ctx: &egui::Context) {
        let mut received_any = false;
        while let Ok(message) = self.import_rx.try_recv() {
            received_any = true;
            match message {
                PickerMessage::Imported(name, path, backing_file, kind) => {
                    self.media.push(ImportedMedia {
                        name: name.clone(),
                        path,
                        duration_ms: None,
                        kind,
                        _backing_file: Some(backing_file),
                    });
                    self.selected_media = Some(self.media.len() - 1);
                    self.selected_clip = None;
                    self.mobile_tab = MobileTab::Edit;
                    self.is_dirty = true;
                    self.add_selected_to_timeline();
                    self.status = match kind {
                        MediaAssetKind::Video => format!("Added {name} to the video timeline. Tap Play to preview."),
                        MediaAssetKind::Audio => format!("Added {name} to the audio timeline."),
                        MediaAssetKind::Image => format!("Added {name} as a 5-second photo clip."),
                    };
                    if kind == MediaAssetKind::Image {
                        self.start_preview();
                    }
                }
                PickerMessage::ProjectSaved(message) => {
                    self.status = message;
                    self.is_dirty = false;
                    self.last_autosave = Instant::now();
                }
                PickerMessage::ImagePreviewLoaded(result) => match result {
                    Ok((asset_index, width, height, rgba)) => {
                        if asset_index < self.media.len() {
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [width as usize, height as usize],
                                &rgba,
                            );
                            self.preview_texture = Some(ctx.load_texture(
                                format!("catcup-photo-{asset_index}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                            self.preview_aspect = width as f32 / height.max(1) as f32;
                            self.player = None;
                            self.player_asset_index = Some(asset_index);
                            self.is_playing = false;
                            self.status = format!("Photo preview ready • {width}×{height}.");
                        }
                    }
                    Err(error) => {
                        self.status = format!("Could not show photo preview: {error}");
                    }
                },
                PickerMessage::PlaybackOpened(result) => match result {
                    Ok((asset_index, player, start_ms, speed, volume, muted)) => {
                        if asset_index >= self.media.len() {
                            self.status = "The selected media is no longer in this project.".to_owned();
                        } else {
                            if let Some(duration) = player.duration() {
                                let duration_ms = duration.as_millis().min(u64::MAX as u128) as u64;
                                self.media[asset_index].duration_ms = Some(duration_ms);
                                for clip in self.clips.iter_mut().filter(|clip| clip.asset_index == asset_index) {
                                    if clip.trim_in_ms == 0 && clip.trim_out_ms == DEFAULT_CLIP_LENGTH_MS {
                                        clip.trim_out_ms = duration_ms.max(MIN_CLIP_MS);
                                    }
                                }
                                self.is_dirty = true;
                            }
                            if let Some((width, height)) = player.video_size() {
                                self.preview_aspect = width as f32 / height.max(1) as f32;
                                self.status = format!("Preview ready • {width}×{height} • Android/device decoder selected automatically.");
                            } else {
                                self.status = "Media opened. Audio-only sources have no video preview.".to_owned();
                            }
                            if start_ms > 0 {
                                player.seek(Duration::from_millis(start_ms));
                            }
                            player.set_speed(speed as f64);
                            player.set_volume(volume);
                            player.set_muted(muted);
                            player.play();
                            self.player = Some(player);
                            self.player_asset_index = Some(asset_index);
                            self.last_preview_pts = None;
                            self.is_playing = true;
                        }
                    }
                    Err(error) => {
                        self.is_playing = false;
                        self.status = format!("Could not open media preview: {error}");
                    }
                },
                PickerMessage::ProjectLoaded(result) => match result {
                    Ok(document) => self.restore_project_document(document),
                    Err(error) => self.status = format!("Could not open project: {error}"),
                },
                PickerMessage::Failed(error) => {
                    self.status = error;
                }
            }
        }
        if !received_any {
            ctx.request_repaint_after(Duration::from_millis(150));
        } else {
            ctx.request_repaint();
        }
    }

    fn add_selected_to_timeline(&mut self) {
        let Some(asset_index) = self.selected_media else {
            self.status = "Select a video, photo or audio file in the Media panel first.".to_owned();
            return;
        };
        if asset_index >= self.media.len() {
            self.status = "The selected media is no longer available.".to_owned();
            return;
        }

        self.push_undo();
        let start = self.timeline_end_ms();
        let track_index = match self.media[asset_index].kind {
            MediaAssetKind::Video | MediaAssetKind::Image => self.tracks.iter().position(|track| track.starts_with('V'))
                .unwrap_or(1.min(self.tracks.len().saturating_sub(1))),
            MediaAssetKind::Audio => {
                if let Some(index) = self.tracks.iter().position(|track| track.starts_with('A')) {
                    index
                } else {
                    let next = self.tracks.iter().filter(|track| track.starts_with('A')).count() + 1;
                    self.tracks.push(format!("A{next}"));
                    self.tracks.len() - 1
                }
            }
        };
        self.clips.push(TimelineClip {
            asset_index,
            track_index,
            timeline_start_ms: start,
            trim_in_ms: 0,
            trim_out_ms: self.media[asset_index].duration_ms
                .unwrap_or(if self.media[asset_index].kind == MediaAssetKind::Image { 5_000 } else { DEFAULT_CLIP_LENGTH_MS })
                .max(MIN_CLIP_MS),
            speed: 1.0,
            volume: 1.0,
            muted: false,
            contrast: 1.0,
            saturation: 1.0,
            brightness: 0.0,
            fade_in_ms: 0,
            fade_out_ms: 0,
            overlay_text: String::new(),
            overlay_size: 32.0,
            overlay_y: 0.0,
            overlay_gradient: false,
            overlay_shadow: false,
            overlay_stroke: 0.0,
            favorite: false,
            scale: 1.0,
            position_x: 0.0,
            position_y: 0.0,
            opacity: 1.0,
            keyframes: Vec::new(),
            chroma_key_strength: 0.0,
            crop_left: 0.0,
            crop_right: 0.0,
            crop_top: 0.0,
            crop_bottom: 0.0,
        });
        self.selected_clip = Some(self.clips.len() - 1);
        self.playhead_ms = start;
        self.status = match self.media[asset_index].kind {
            MediaAssetKind::Audio => "Added audio clip to the audio track. Press Play to preview it.".to_owned(),
            MediaAssetKind::Image => "Added a 5-second photo clip to the video track.".to_owned(),
            MediaAssetKind::Video if self.media[asset_index].duration_ms.is_some() => "Added video using its detected source duration.".to_owned(),
            MediaAssetKind::Video => "Added an 8-second draft segment. Play the source once to detect its true duration.".to_owned(),
        };
    }

    fn timeline_end_ms(&self) -> u64 {
        self.clips.iter().map(TimelineClip::timeline_end_ms).max().unwrap_or(0)
    }

    fn move_selected_clip_track(&mut self, delta: isize) {
        let Some(index) = self.selected_clip else {
            self.status = "Select a timeline layer before moving tracks.".to_owned();
            return;
        };
        let Some((current_track, asset_index)) = self.clips.get(index)
            .map(|clip| (clip.track_index, clip.asset_index))
        else { return };
        let is_audio = self.media.get(asset_index)
            .map(|asset| asset.kind == MediaAssetKind::Audio)
            .unwrap_or(false);
        let compatible_tracks: Vec<usize> = self.tracks.iter().enumerate()
            .filter(|(_, name)| if is_audio { name.starts_with('A') } else { name.starts_with('V') })
            .map(|(track_index, _)| track_index)
            .collect();
        let Some(current_position) = compatible_tracks.iter().position(|track| *track == current_track) else {
            self.status = "The selected layer is on an incompatible track.".to_owned();
            return;
        };
        let target_position = (current_position as isize + delta)
            .clamp(0, compatible_tracks.len().saturating_sub(1) as isize) as usize;
        let target = compatible_tracks[target_position];
        if target == current_track {
            self.status = "The layer is already at the compatible track boundary.".to_owned();
            return;
        }
        self.push_undo();
        if let Some(clip) = self.clips.get_mut(index) {
            clip.track_index = target;
        }
        self.is_dirty = true;
        self.status = format!("Moved the selected layer to {}.", self.tracks[target]);
    }

    fn toggle_clip_favorite(&mut self) {
        let Some(index) = self.selected_clip else {
            self.status = "Select a timeline layer before favoriting it.".to_owned();
            return;
        };
        self.push_undo();
        let Some(clip) = self.clips.get_mut(index) else { return };
        clip.favorite = !clip.favorite;
        self.status = if clip.favorite {
            "Added this layer to Favorites.".to_owned()
        } else {
            "Removed this layer from Favorites.".to_owned()
        };
        self.is_dirty = true;
    }

    fn toggle_bookmark(&mut self) {
        if let Some(index) = self.bookmarks.iter().position(|time| *time == self.playhead_ms) {
            self.bookmarks.remove(index);
            self.status = "Removed timeline bookmark.".to_owned();
        } else {
            self.bookmarks.push(self.playhead_ms);
            self.bookmarks.sort_unstable();
            self.bookmarks.dedup();
            self.status = "Added a timeline bookmark.".to_owned();
        }
        self.is_dirty = true;
    }

    fn copy_selected_clip(&mut self) {
        self.clip_clipboard = self.selected_clip.and_then(|index| self.clips.get(index)).cloned();
        self.status = if self.clip_clipboard.is_some() {
            "Copied the selected layer and its style.".to_owned()
        } else {
            "Select a layer before copying.".to_owned()
        };
    }

    fn paste_clip(&mut self) {
        let Some(mut clip) = self.clip_clipboard.clone() else {
            self.status = "Copy a timeline layer first.".to_owned();
            return;
        };
        self.push_undo();
        clip.timeline_start_ms = self.playhead_ms.max(self.timeline_end_ms());
        self.clips.push(clip.clone());
        self.selected_clip = Some(self.clips.len() - 1);
        self.selected_media = Some(clip.asset_index);
        self.playhead_ms = clip.timeline_start_ms;
        self.is_dirty = true;
        self.status = "Pasted a copied timeline layer.".to_owned();
    }

    fn duplicate_selected_clip(&mut self) {
        let Some(mut clip) = self.selected_clip.and_then(|index| self.clips.get(index)).cloned() else {
            self.status = "Select a timeline layer to duplicate.".to_owned();
            return;
        };
        self.push_undo();
        clip.timeline_start_ms = clip.timeline_end_ms();
        self.playhead_ms = clip.timeline_start_ms;
        self.clips.push(clip.clone());
        self.selected_clip = Some(self.clips.len() - 1);
        self.selected_media = Some(clip.asset_index);
        self.is_dirty = true;
        self.status = "Duplicated the selected layer after the original.".to_owned();
    }

    fn paste_clip_style(&mut self) {
        let Some(source) = self.clip_clipboard.clone() else {
            self.status = "Copy a layer first to copy its style.".to_owned();
            return;
        };
        let before = self.snapshot();
        let Some(target) = self.selected_clip_mut() else {
            self.status = "Select a target layer before pasting a style.".to_owned();
            return;
        };
        target.speed = source.speed;
        target.volume = source.volume;
        target.muted = source.muted;
        target.contrast = source.contrast;
        target.saturation = source.saturation;
        target.brightness = source.brightness;
        target.fade_in_ms = source.fade_in_ms;
        target.fade_out_ms = source.fade_out_ms;
        target.overlay_size = source.overlay_size;
        target.overlay_y = source.overlay_y;
        target.overlay_gradient = source.overlay_gradient;
        target.overlay_shadow = source.overlay_shadow;
        target.overlay_stroke = source.overlay_stroke;
        target.favorite = source.favorite;
        target.scale = source.scale;
        target.position_x = source.position_x;
        target.position_y = source.position_y;
        target.opacity = source.opacity;
        target.chroma_key_strength = source.chroma_key_strength;
        target.crop_left = source.crop_left;
        target.crop_right = source.crop_right;
        target.crop_top = source.crop_top;
        target.crop_bottom = source.crop_bottom;
        self.push_undo_snapshot(before);
        self.last_preview_pts = None;
        self.is_dirty = true;
        self.status = "Pasted clip appearance, motion and audio settings.".to_owned();
    }

    fn remove_selected_clip(&mut self) {
        let Some(index) = self.selected_clip else { return };
        if index < self.clips.len() {
            self.push_undo();
            self.clips.remove(index);
            self.selected_clip = None;
            self.status = "Removed the selected timeline segment.".to_owned();
        }
    }

    fn split_selected_clip(&mut self) {
        let Some(index) = self.selected_clip else {
            self.status = "Select a timeline clip before splitting.".to_owned();
            return;
        };
        let Some(original) = self.clips.get(index).cloned() else { return };

        if self.playhead_ms <= original.timeline_start_ms
            || self.playhead_ms >= original.timeline_end_ms()
        {
            self.status = "Move the playhead inside the selected clip to split it.".to_owned();
            return;
        }

        let timeline_delta = self.playhead_ms - original.timeline_start_ms;
        let source_delta = (timeline_delta as f64 * original.speed.clamp(0.25, 4.0) as f64).round() as u64;
        let split_source_time = original.trim_in_ms.saturating_add(source_delta);
        if split_source_time.saturating_sub(original.trim_in_ms) < MIN_CLIP_MS
            || original.trim_out_ms.saturating_sub(split_source_time) < MIN_CLIP_MS
        {
            self.status = "The split needs at least 250 ms on both sides.".to_owned();
            return;
        }

        self.push_undo();
        self.clips[index].trim_out_ms = split_source_time;
        self.clips[index].keyframes.retain(|frame| frame.time_ms <= self.playhead_ms.saturating_sub(original.timeline_start_ms));
        let right = TimelineClip {
            asset_index: original.asset_index,
            track_index: original.track_index,
            timeline_start_ms: self.playhead_ms,
            trim_in_ms: split_source_time,
            trim_out_ms: original.trim_out_ms,
            speed: original.speed,
            volume: original.volume,
            muted: original.muted,
            contrast: original.contrast,
            saturation: original.saturation,
            brightness: original.brightness,
            fade_in_ms: original.fade_in_ms,
            fade_out_ms: original.fade_out_ms,
            overlay_text: original.overlay_text.clone(),
            overlay_size: original.overlay_size,
            overlay_y: original.overlay_y,
            overlay_gradient: original.overlay_gradient,
            overlay_shadow: original.overlay_shadow,
            overlay_stroke: original.overlay_stroke,
            favorite: original.favorite,
            scale: original.scale,
            position_x: original.position_x,
            position_y: original.position_y,
            opacity: original.opacity,
            keyframes: original.keyframes.iter()
                .filter(|frame| frame.time_ms >= self.playhead_ms.saturating_sub(original.timeline_start_ms))
                .map(|frame| TransformKeyframe {
                    time_ms: frame.time_ms.saturating_sub(self.playhead_ms.saturating_sub(original.timeline_start_ms)),
                    position_x: frame.position_x,
                    position_y: frame.position_y,
                    scale: frame.scale,
                    opacity: frame.opacity,
                }).collect(),
            chroma_key_strength: original.chroma_key_strength,
            crop_left: original.crop_left,
            crop_right: original.crop_right,
            crop_top: original.crop_top,
            crop_bottom: original.crop_bottom,
        };
        self.clips.insert(index + 1, right);
        self.selected_clip = Some(index + 1);
        self.status = "Split the selected draft segment at the playhead.".to_owned();
    }

    fn selected_clip_mut(&mut self) -> Option<&mut TimelineClip> {
        self.selected_clip.and_then(|index| self.clips.get_mut(index))
    }

    fn draw_mobile_home(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(18.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("CatCup").size(30.0).strong());
                            ui.label(RichText::new("✦").size(19.0).color(PURPLE));
                        });
                        ui.label(RichText::new("Your video studio").size(13.0).color(MUTED));
                        ui.add_space(24.0);

                        ui.label(RichText::new("Create").size(16.0).strong());
                        ui.add_space(8.0);
                        if ui.add_sized(
                            [ui.available_width(), 82.0],
                            egui::Button::new(
                                RichText::new("＋   New project\nImport videos and start editing")
                                    .size(16.0).strong()
                            ).fill(PURPLE)
                        ).clicked() {
                            self.import_video();
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let w = ((ui.available_width() - 12.0) / 2.0).max(110.0);
                            if ui.add_sized([w, 64.0],
                                egui::Button::new("▧\nEdit photo").fill(PANEL_ALT)
                            ).clicked() {
                                self.import_image();
                            }
                            if ui.add_sized([w, 64.0],
                                egui::Button::new("♫\nImport audio").fill(PANEL_ALT)
                            ).clicked() {
                                self.import_audio();
                            }
                        });

                        ui.add_space(22.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Recent projects").size(16.0).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Open project").clicked() {
                                    self.open_project();
                                }
                            });
                        });

                        if !self.clips.is_empty() || !self.media.is_empty() {
                            ui.add_space(8.0);
                            if ui.add_sized(
                                [ui.available_width(), 58.0],
                                egui::Button::new(
                                    format!("▶   Continue editing   ·   {} clips", self.clips.len())
                                ).fill(PANEL_ALT)
                            ).clicked() {
                                self.mobile_tab = MobileTab::Edit;
                            }
                        } else {
                            ui.add_space(8.0);
                            ui.label(RichText::new("Your saved edits will appear here.\nStart a project above to import media from your phone.")
                                .size(12.0).color(MUTED));
                        }

                        ui.add_space(18.0);
                        ui.label(RichText::new("Free editing tools").size(13.0).strong().color(MUTED));
                        ui.label(RichText::new("Trim · Audio · Text · Effects · Filters · Overlays")
                            .size(11.0).color(MUTED));
                        ui.add_space(12.0);
                        ui.label(RichText::new(self.status.as_str()).size(10.0).color(MUTED));
                    });
            });
    }

    fn draw_mobile_ui(&mut self, ctx: &egui::Context) {
        if self.mobile_tab == MobileTab::Home {
            self.draw_mobile_home(ctx);
            return;
        }

        // CapCut-inspired mobile workspace: the preview and timeline stay visible
        // while the lower tool drawer changes. No full-screen tool-page navigation.
        egui::TopBottomPanel::top("catcup_mobile_header")
            .exact_height(48.0)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui.add_sized([30.0, 36.0], egui::Button::new("‹").fill(PANEL)).clicked() {
                        self.mobile_tab = MobileTab::Home;
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new("CatCup").size(15.0).strong());
                        ui.label(RichText::new(self.project_name.as_str()).size(9.0).color(MUTED));
                    });
                    ui.add_space(4.0);
                    let previous_resolution = self.export.resolution;
                    egui::ComboBox::from_id_salt("catcup_mobile_resolution")
                        .selected_text(match self.export.resolution {
                            ResolutionPreset::P480 => "480P",
                            ResolutionPreset::P720 | ResolutionPreset::Portrait720 => "720P",
                            ResolutionPreset::P1440 => "2K",
                            ResolutionPreset::P2160 => "4K",
                            _ => "1080P",
                        })
                        .width(58.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P720, "720P");
                            ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P1080, "1080P");
                            ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P1440, "2K");
                            ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P2160, "4K");
                        });
                    if previous_resolution != self.export.resolution {
                        self.is_dirty = true;
                    }
                    if ui.add_sized([34.0, 34.0], egui::Button::new("↶").fill(PANEL_ALT)).clicked() {
                        self.undo();
                    }
                    if ui.add_sized([34.0, 34.0], egui::Button::new("↷").fill(PANEL_ALT)).clicked() {
                        self.redo();
                    }
                    if ui.add_sized([42.0, 34.0], egui::Button::new("Save").fill(PANEL_ALT)).clicked() {
                        self.save_project();
                    }
                    if ui.add_sized([55.0, 34.0], egui::Button::new("Export").fill(PURPLE)).clicked() {
                        self.mobile_tab = MobileTab::Export;
                    }
                });
            });

        egui::TopBottomPanel::bottom("catcup_mobile_tool_dock")
            .exact_height(76.0)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            for tab in [
                                MobileTab::Edit, MobileTab::Media, MobileTab::Audio,
                                MobileTab::Text, MobileTab::Stickers, MobileTab::Effects,
                                MobileTab::Overlay, MobileTab::Filters, MobileTab::Captions,
                                MobileTab::Favorites, MobileTab::Sequence,
                                MobileTab::Transitions, MobileTab::Ai, MobileTab::Canvas,
                            ] {
                                let selected = self.mobile_tab == tab;
                                ui.vertical_centered(|ui| {
                                    let color = if selected { CYAN } else { MUTED };
                                    let button = egui::Button::new(
                                        RichText::new(tab.icon()).size(21.0).color(color)
                                    )
                                    .fill(if selected { PANEL_HI } else { PANEL })
                                    .min_size(Vec2::new(54.0, 38.0));
                                    if ui.add(button).clicked() {
                                        self.mobile_tab = tab;
                                    }
                                    ui.label(
                                        RichText::new(tab.label())
                                            .size(9.0)
                                            .color(if selected { TEXT } else { MUTED })
                                    );
                                });
                            }
                            if ui.vertical_centered(|ui| {
                                let selected = self.mobile_tab == MobileTab::Export;
                                let clicked = ui.add(
                                    egui::Button::new(RichText::new("⇧").size(21.0).color(if selected { CYAN } else { MUTED }))
                                        .fill(if selected { PANEL_HI } else { PANEL })
                                        .min_size(Vec2::new(54.0, 38.0))
                                ).clicked();
                                ui.label(RichText::new("Export").size(9.0).color(if selected { TEXT } else { MUTED }));
                                clicked
                            }).inner {
                                self.mobile_tab = MobileTab::Export;
                            }
                        });
                    });
            });

        let drawer_height = if self.mobile_tab == MobileTab::Edit { 142.0 } else { 174.0 };
        egui::TopBottomPanel::bottom("catcup_mobile_tool_drawer")
            .exact_height(drawer_height)
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(8)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(drawer_height - 12.0)
                    .show(ui, |ui| self.draw_mobile_tool_panel(ui));
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(8)))
            .show(ctx, |ui| {
                self.draw_mobile_workspace(ui);
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(GREEN).size(9.0));
                    ui.label(RichText::new(self.status.as_str()).size(9.0).color(MUTED));
                });
            });
    }

    fn draw_mobile_tool_panel(&mut self, ui: &mut egui::Ui) {
        match self.mobile_tab {
            MobileTab::Home => {}
            MobileTab::Edit => self.draw_mobile_edit_tools(ui),
            MobileTab::Media => self.draw_mobile_media(ui),
            MobileTab::Audio => self.draw_mobile_audio(ui),
            MobileTab::Text => self.draw_mobile_text(ui),
            MobileTab::Stickers => self.draw_mobile_stickers(ui),
            MobileTab::Effects => self.draw_mobile_adjust(ui),
            MobileTab::Overlay => self.draw_mobile_overlay(ui),
            MobileTab::Captions => self.draw_mobile_captions(ui),
            MobileTab::Filters => self.draw_mobile_filters(ui),
            MobileTab::Favorites => self.draw_mobile_favorites(ui),
            MobileTab::Sequence => self.draw_mobile_sequence(ui),
            MobileTab::Transitions => self.draw_mobile_transitions(ui),
            MobileTab::Ai => self.draw_mobile_ai(ui),
            MobileTab::Canvas => self.draw_mobile_canvas(ui),
            MobileTab::Export => self.draw_mobile_export(ui),
        }
    }

    fn draw_mobile_workspace(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Preview").size(12.0).strong());
            ui.label(RichText::new(format!("{} clips", self.clips.len())).size(9.0).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format_time(self.playhead_ms)).monospace().color(CYAN));
            });
        });
        self.draw_preview(ui);

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("TIMELINE").size(11.0).strong().color(TEXT));
            ui.label(RichText::new(format!("{} tracks", self.tracks.len())).size(9.0).color(MUTED));
            if ui.small_button("＋ Track").clicked() {
                self.push_undo();
                self.tracks.insert(self.tracks.len().saturating_sub(1), format!("V{}", self.tracks.len()));
            }
            if ui.small_button("＋ Audio").clicked() {
                self.push_undo();
                let next = self.tracks.iter().filter(|track| track.starts_with('A')).count() + 1;
                self.tracks.push(format!("A{next}"));
            }
            if ui.small_button("◆ Mark").clicked() {
                self.toggle_bookmark();
            }
        });
        let max_time = self.timeline_end_ms().max(10_000);
        if ui.add(
            egui::Slider::new(&mut self.playhead_ms, 0..=max_time)
                .show_value(false)
                .text("Playhead")
        ).changed() {
            self.is_dirty = true;
            if let Some(player) = self.player.as_ref() {
                let source_ms = self.selected_clip.and_then(|index| self.clips.get(index))
                    .map(|clip| clip.trim_in_ms.saturating_add(
                        self.playhead_ms.saturating_sub(clip.timeline_start_ms)
                            .saturating_mul(clip.speed.clamp(0.25, 4.0) as u64)
                    ))
                    .unwrap_or(self.playhead_ms);
                player.seek(Duration::from_millis(source_ms));
                self.last_preview_pts = None;
            }
        }

        if !self.bookmarks.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("BOOKMARKS").size(8.0).color(MUTED));
                let marks = self.bookmarks.clone();
                for mark in marks {
                    if ui.small_button(format!("◆ {}", format_time(mark))).clicked() {
                        self.playhead_ms = mark;
                        self.is_dirty = true;
                    }
                }
            });
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - 32.0).max(72.0))
            .show(ui, |ui| {
                for track_index in 0..self.tracks.len() {
                    let track_name = self.tracks[track_index].clone();
                    let is_audio = track_name.starts_with('A');
                    let mut entries: Vec<(usize, String, String, u64, u64, bool)> = self.clips
                        .iter()
                        .enumerate()
                        .filter(|(_, clip)| clip.track_index == track_index)
                        .map(|(index, clip)| {
                            let asset = self.media.get(clip.asset_index);
                            let name = asset.map(|asset| asset.name.clone()).unwrap_or_else(|| "Missing media".to_owned());
                            let kind = asset.map(|asset| asset.kind);
                            let icon = match kind {
                                Some(MediaAssetKind::Video) => "▣",
                                Some(MediaAssetKind::Image) => "▧",
                                Some(MediaAssetKind::Audio) => "♫",
                                None => "?",
                            };
                            (index, format!("{icon} {}", name.chars().take(13).collect::<String>()),
                                format_time(clip.duration_ms()), clip.timeline_start_ms,
                                clip.duration_ms(), self.selected_clip == Some(index))
                        }).collect();
                    entries.sort_by_key(|entry| entry.3);

                    ui.horizontal(|ui| {
                        ui.add_sized([34.0, 48.0], egui::Label::new(
                            RichText::new(track_name).size(9.0).strong()
                                .color(if is_audio { CYAN } else { MUTED })
                        ));
                        egui::ScrollArea::horizontal()
                            .auto_shrink([false, true])
                            .max_height(52.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let mut cursor_ms = 0_u64;
                                    for (index, name, duration, start_ms, duration_ms, selected) in &entries {
                                        let gap_ms = start_ms.saturating_sub(cursor_ms);
                                        if gap_ms > 0 {
                                            ui.add_space((gap_ms as f32 / 1000.0 * 12.0 * self.zoom).min(320.0));
                                        }
                                        let width = (*duration_ms as f32 / 1000.0 * 12.0 * self.zoom).clamp(76.0, 220.0);
                                        let fill = if *selected {
                                            Color32::from_rgb(29, 105, 150)
                                        } else if is_audio {
                                            Color32::from_rgb(35, 83, 87)
                                        } else {
                                            Color32::from_rgb(54, 67, 91)
                                        };
                                        let favorite = self.clips.get(*index).map(|clip| clip.favorite).unwrap_or(false);
                                        let label = format!("{}{}\n{}", if favorite { "★ " } else { "" }, name, duration);
                                        let response = ui.add_sized([width, 46.0],
                                            egui::Button::new(label).fill(fill).sense(Sense::click_and_drag())
                                        );
                                        if response.clicked() {
                                            self.selected_clip = Some(*index);
                                            self.selected_media = Some(self.clips[*index].asset_index);
                                            self.playhead_ms = *start_ms;
                                            self.is_dirty = true;
                                            self.last_preview_pts = None;
                                        }
                                        if response.drag_started() {
                                            if let Some((origin_ms, origin_track)) = self.clips.get(*index)
                                                .map(|clip| (clip.timeline_start_ms, clip.track_index))
                                            {
                                                self.push_undo();
                                                self.drag_origin = Some((*index, origin_ms, origin_track));
                                                self.selected_clip = Some(*index);
                                            }
                                        }
                                        if response.dragged() {
                                            if let Some((origin_index, origin_ms, _origin_track)) = self.drag_origin {
                                                if origin_index == *index {
                                                    let delta_ms = (response.drag_delta().x / (12.0 * self.zoom) * 1_000.0).round() as i64;
                                                    let raw = if delta_ms >= 0 {
                                                        origin_ms.saturating_add(delta_ms as u64)
                                                    } else {
                                                        origin_ms.saturating_sub(delta_ms.unsigned_abs())
                                                    };
                                                    let snapped = ((raw.saturating_add(50)) / 100) * 100;
                                                    if let Some(clip) = self.clips.get_mut(*index) {
                                                        clip.timeline_start_ms = snapped;
                                                    }
                                                    self.is_dirty = true;
                                                }
                                            }
                                        }
                                        if response.drag_stopped() {
                                            self.drag_origin = None;
                                            self.status = "Moved timeline layer (100 ms snap).".to_owned();
                                            self.is_dirty = true;
                                        }
                                        cursor_ms = (*start_ms).saturating_add(*duration_ms).max(cursor_ms);
                                    }
                                    if entries.is_empty() {
                                        if ui.small_button(if is_audio { "＋ Import audio" } else { "＋ Add video" }).clicked() {
                                            self.mobile_tab = if is_audio { MobileTab::Audio } else { MobileTab::Media };
                                        }
                                    }
                                });
                            });
                    });
                }
            });
    }

    fn draw_mobile_edit_tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.add_sized([62.0, 36.0], egui::Button::new("↶ Undo").fill(PANEL_ALT)).clicked() { self.undo(); }
            if ui.add_sized([62.0, 36.0], egui::Button::new("↷ Redo").fill(PANEL_ALT)).clicked() { self.redo(); }
            if ui.add_sized([68.0, 36.0], egui::Button::new("✂ Split").fill(PANEL_ALT)).clicked() { self.split_selected_clip(); }
            if ui.add_sized([76.0, 36.0], egui::Button::new("Duplicate").fill(PANEL_ALT)).clicked() { self.duplicate_selected_clip(); }
            if ui.add_sized([58.0, 36.0], egui::Button::new("Copy").fill(PANEL_ALT)).clicked() { self.copy_selected_clip(); }
            if ui.add_sized([58.0, 36.0], egui::Button::new("Paste").fill(PANEL_ALT)).clicked() { self.paste_clip(); }
            if ui.add_sized([78.0, 36.0], egui::Button::new("Copy style").fill(PANEL_ALT)).clicked() { self.copy_selected_clip(); }
            if ui.add_sized([78.0, 36.0], egui::Button::new("Paste style").fill(PANEL_ALT)).clicked() { self.paste_clip_style(); }
            if ui.add_sized([64.0, 36.0], egui::Button::new("Delete").fill(PANEL_ALT)).clicked() { self.remove_selected_clip(); }
            if ui.add_sized([66.0, 36.0], egui::Button::new("Track ↑").fill(PANEL_ALT)).clicked() { self.move_selected_clip_track(-1); }
            if ui.add_sized([66.0, 36.0], egui::Button::new("Track ↓").fill(PANEL_ALT)).clicked() { self.move_selected_clip_track(1); }
            if ui.add_sized([78.0, 36.0], egui::Button::new("★ Favorite").fill(PANEL_ALT)).clicked() { self.toggle_clip_favorite(); }
        });
        ui.add_space(4.0);
        if let Some(index) = self.selected_clip {
            if let Some(clip) = self.clips.get(index) {
                let name = self.media.get(clip.asset_index).map(|asset| asset.name.as_str()).unwrap_or("Unknown media");
                ui.label(RichText::new(format!("Selected: {name} • {} • {} keyframes", format_time(clip.duration_ms()), clip.keyframes.len()))
                    .size(9.0).color(MUTED));
            }
        } else {
            ui.label(RichText::new("Tap a timeline clip to edit it. Dragging, trimming handles and full compositing are still being built.")
                .size(9.0).color(MUTED));
        }
    }

    fn draw_mobile_ai(&mut self, ui: &mut egui::Ui) {
        ui.heading("CatCup AI Studio");
        ui.label(RichText::new("AI tools are optional. Core editing stays free and local.")
            .size(10.0).color(MUTED));
        ui.horizontal(|ui| {
            ui.label(RichText::new("AI credits").strong());
            ui.label(RichText::new("No AI provider connected").size(9.0).color(CYAN));
        });
        ui.label(RichText::new("No credits are being charged or represented as available. Connect an AI provider when these modules are integrated.")
            .size(9.0).color(MUTED));
        ui.separator();
        for (name, detail) in [
            ("AI avatars & talking presenters", "Requires an online video-generation provider."),
            ("Script-to-video & AI story builder", "Requires text, image, video and audio generation services."),
            ("Voice cloning & generated voices", "Requires a voice provider and explicit voice-owner consent."),
            ("Beauty, face retouch & smart talking cut", "Requires dedicated vision models and subject tracking."),
            ("AI assistant & Skills", "Requires the CatCup tool/agent runtime."),
            ("Voice enhancement & cross-talk separation", "Requires an audio enhancement model."),
            ("Generative object removal", "Requires video inpainting models and render compositing."),
            ("Generative images, music & soundscapes", "Requires a connected generation provider."),
            ("Auto captions & smart scene detection", "Requires the transcription and scene-analysis pipeline."),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new("○").color(MUTED));
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).strong().size(10.0));
                    ui.label(RichText::new(detail).size(9.0).color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Not connected").size(8.0).color(RED));
                });
            });
            ui.separator();
        }
    }

    fn draw_mobile_favorites(&mut self, ui: &mut egui::Ui) {
        ui.heading("Favorites");
        ui.label(RichText::new("Your favorite timeline layers.").size(9.0).color(MUTED));
        let mut favorites: Vec<(usize, u64, String)> = self.clips.iter().enumerate()
            .filter(|(_, clip)| clip.favorite)
            .map(|(index, clip)| {
                let name = self.media.get(clip.asset_index)
                    .map(|asset| asset.name.clone())
                    .unwrap_or_else(|| "Missing media".to_owned());
                (index, clip.timeline_start_ms, name)
            }).collect();
        favorites.sort_by_key(|item| item.1);
        if favorites.is_empty() {
            ui.label(RichText::new("No favorites yet. Select a clip and tap ★ Favorite in Edit.")
                .size(9.0).color(MUTED));
        } else {
            for (index, start, name) in favorites {
                if ui.add_sized([ui.available_width(), 36.0],
                    egui::Button::new(format!("★  {}  ·  {}", name, format_time(start))).fill(PANEL_ALT)
                ).clicked() {
                    self.selected_clip = Some(index);
                    self.selected_media = self.clips.get(index).map(|clip| clip.asset_index);
                    self.playhead_ms = start;
                    self.is_dirty = true;
                    self.mobile_tab = MobileTab::Edit;
                }
            }
        }
    }

    fn draw_mobile_sequence(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sequence Index");
        ui.label(RichText::new("Jump to any clip in timeline order.").size(9.0).color(MUTED));
        let mut sequence: Vec<(usize, u64, usize, String)> = self.clips.iter().enumerate()
            .map(|(index, clip)| {
                let name = self.media.get(clip.asset_index)
                    .map(|asset| asset.name.clone())
                    .unwrap_or_else(|| "Missing media".to_owned());
                (index, clip.timeline_start_ms, clip.track_index, name)
            }).collect();
        sequence.sort_by_key(|item| item.1);
        if sequence.is_empty() {
            ui.label(RichText::new("Add clips to see the sequence index.").size(9.0).color(MUTED));
        } else {
            for (position, (index, start, track, name)) in sequence.into_iter().enumerate() {
                let selected = self.selected_clip == Some(index);
                let track_name = self.tracks.get(track).map(String::as_str).unwrap_or("?");
                if ui.add_sized([ui.available_width(), 36.0],
                    egui::Button::new(format!("{:02}.  {}  ·  {}  ·  {}", position + 1, name, track_name, format_time(start)))
                        .fill(if selected { PANEL_HI } else { PANEL_ALT })
                ).clicked() {
                    self.selected_clip = Some(index);
                    self.selected_media = self.clips.get(index).map(|clip| clip.asset_index);
                    self.playhead_ms = start;
                    self.is_dirty = true;
                    self.mobile_tab = MobileTab::Edit;
                }
            }
        }
    }

    fn draw_mobile_transitions(&mut self, ui: &mut egui::Ui) {
        ui.heading("Transitions");
        ui.label(RichText::new("Transitions will be applied between adjacent clips once the multi-clip compositor is connected.")
            .size(9.0).color(MUTED));
        for name in ["Cross dissolve", "Shape dissolve", "Fade through black", "Wipe", "Slide", "Zoom"] {
            ui.horizontal(|ui| {
                ui.label(RichText::new("◇").color(CYAN));
                ui.label(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled(false, egui::Button::new("Unavailable"));
                });
            });
        }
    }

    fn draw_mobile_canvas(&mut self, ui: &mut egui::Ui) {
        ui.heading("Canvas");
        ui.label(RichText::new("Choose the project preview canvas. Rendering to these dimensions is not connected yet.")
            .size(9.0).color(MUTED));
        ui.horizontal_wrapped(|ui| {
            for (label, aspect, preset) in [
                ("9:16", 9.0_f32 / 16.0, ResolutionPreset::Portrait1080),
                ("16:9", 16.0_f32 / 9.0, ResolutionPreset::P1080),
                ("1:1", 1.0, ResolutionPreset::Square1080),
                ("4:5", 4.0_f32 / 5.0, ResolutionPreset::Custom),
            ] {
                if ui.add_sized([68.0, 36.0], egui::Button::new(label)
                    .fill(if (self.preview_aspect - aspect).abs() < 0.02 { PANEL_HI } else { PANEL_ALT })
                ).clicked() {
                    self.preview_aspect = aspect;
                    self.export.resolution = preset;
                    if preset == ResolutionPreset::Custom {
                        self.export.custom_width = 1080;
                        self.export.custom_height = 1350;
                    }
                    self.is_dirty = true;
                }
            }
        });
        ui.label(RichText::new("Multi-layer editing already has separate video and audio lanes. Freeform pan/zoom canvas and final aspect-ratio compositing are still under development.")
            .size(9.0).color(MUTED));
    }

    fn draw_mobile_media(&mut self, ui: &mut egui::Ui) {
        ui.heading("Add media");
        ui.label(RichText::new("Bring videos, photos and sound into your project.").size(11.0).color(MUTED));
        let button_width = ((ui.available_width() - 16.0) / 3.0).max(80.0);
        ui.horizontal(|ui| {
            if ui.add_sized([button_width, 58.0], egui::Button::new("＋\nVideo").fill(PANEL_ALT)).clicked() {
                self.import_video();
            }
            if ui.add_sized([button_width, 58.0], egui::Button::new("＋\nPhoto").fill(PANEL_ALT)).clicked() {
                self.import_image();
            }
            if ui.add_sized([button_width, 58.0], egui::Button::new("＋\nAudio").fill(PANEL_ALT)).clicked() {
                self.import_audio();
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.heading("Your media");
            ui.label(RichText::new(format!("{} items", self.media.len())).size(10.0).color(MUTED));
        });

        if self.media.is_empty() {
            ui.label(RichText::new("No files yet. Tap Video, Photo or Audio above to import from your phone.").color(MUTED));
        } else {
            for index in 0..self.media.len() {
                let selected = self.selected_media == Some(index);
                let (icon, kind) = match self.media[index].kind {
                    MediaAssetKind::Video => ("▣", "Video"),
                    MediaAssetKind::Audio => ("♫", "Audio"),
                    MediaAssetKind::Image => ("▧", "Photo"),
                };
                let name = self.media[index].name.clone();
                let label = format!("{icon}   {name}   ·   {kind}");
                if ui.add_sized([ui.available_width(), 48.0],
                    egui::Button::new(label).fill(if selected { PANEL_HI } else { PANEL_ALT })
                ).clicked() {
                    self.selected_media = Some(index);
                    self.selected_clip = None;
                    if self.media[index].kind == MediaAssetKind::Image {
                        self.start_preview();
                    } else {
                        self.status = format!("Selected {name}. Tap Preview or Add to timeline.");
                    }
                }
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("▶ Preview selected").clicked() { self.start_preview(); }
            if ui.add(egui::Button::new("＋ Add to timeline").fill(PURPLE)).clicked() {
                self.add_selected_to_timeline();
                self.mobile_tab = MobileTab::Edit;
            }
        });
        if ui.button("Open project").clicked() { self.open_project(); }
    }

    fn draw_mobile_audio(&mut self, ui: &mut egui::Ui) {
        ui.heading("Audio");
        ui.label(RichText::new("Add music, narration or sound effects.").size(11.0).color(MUTED));
        if ui.add_sized([ui.available_width(), 46.0], egui::Button::new("＋ Import audio").fill(PURPLE)).clicked() {
            self.import_audio();
        }
        let audio_items: Vec<usize> = self.media.iter().enumerate()
            .filter(|(_, asset)| asset.kind == MediaAssetKind::Audio)
            .map(|(index, _)| index).collect();
        for index in audio_items {
            let selected = self.selected_media == Some(index);
            let name = self.media[index].name.clone();
            if ui.add_sized([ui.available_width(), 44.0],
                egui::Button::new(format!("♫   {name}")).fill(if selected { PANEL_HI } else { PANEL_ALT })
            ).clicked() {
                self.selected_media = Some(index);
                self.selected_clip = None;
            }
        }
        if ui.add_sized([ui.available_width(), 42.0], egui::Button::new("＋ Add selected audio to timeline")).clicked() {
            self.add_selected_to_timeline();
            self.mobile_tab = MobileTab::Edit;
        }

        ui.separator();
        ui.heading("Selected audio clip");
        let before = self.snapshot();
        let mut changed = false;
        if let Some(clip) = self.selected_clip_mut() {
            changed |= ui.add(egui::Slider::new(&mut clip.volume, 0.0..=1.0).text("Volume")).changed();
            changed |= ui.checkbox(&mut clip.muted, "Mute clip").changed();
            changed |= ui.add(egui::Slider::new(&mut clip.fade_in_ms, 0..=5_000).text("Fade in")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.fade_out_ms, 0..=5_000).text("Fade out")).changed();
        } else {
            ui.label(RichText::new("Select an audio clip on the Edit tab to change its volume.").color(MUTED));
        }
        if changed { self.push_undo_snapshot(before); }
        ui.separator();
        ui.label(RichText::new("Advanced audio pipeline").strong().color(CYAN));
        ui.label(RichText::new("Voice enhancement, pitch control, stereo balance, noise removal, auto ducking and cross-talk separation are planned modules. They will stay disabled until the real DSP/mixing pipeline is integrated.")
            .size(9.0).color(MUTED));
    }

    fn draw_mobile_text(&mut self, ui: &mut egui::Ui) {
        ui.heading("Text");
        ui.label(RichText::new("Add a title or caption over the selected clip.").size(11.0).color(MUTED));
        let before = self.snapshot();
        let mut changed = false;
        if let Some(clip) = self.selected_clip_mut() {
            changed |= ui.add(egui::TextEdit::multiline(&mut clip.overlay_text)
                .hint_text("Type your text here…")
                .desired_rows(3)).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.overlay_size, 12.0..=72.0).text("Text size")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.overlay_y, -0.4..=0.4).text("Vertical position")).changed();
            changed |= ui.checkbox(&mut clip.overlay_gradient, "Gradient fill").changed();
            changed |= ui.checkbox(&mut clip.overlay_shadow, "Drop shadow").changed();
            changed |= ui.add(egui::Slider::new(&mut clip.overlay_stroke, 0.0..=5.0).text("Stroke width")).changed();
            ui.label(RichText::new("Layer styles are previewed on the canvas and saved with the project.")
                .size(9.0).color(MUTED));
            if ui.button("Clear text").clicked() {
                clip.overlay_text.clear();
                changed = true;
            }
        } else {
            ui.label(RichText::new("Select a clip in the timeline first.").color(MUTED));
        }
        if changed {
            self.push_undo_snapshot(before);
            self.last_preview_pts = None;
        }
    }

    fn draw_mobile_overlay(&mut self, ui: &mut egui::Ui) {
        ui.heading("Overlay");
        ui.label(RichText::new("Add another video or photo layer above your main footage.")
            .size(11.0).color(MUTED));
        ui.horizontal(|ui| {
            if ui.add_sized([ui.available_width() * 0.5 - 4.0, 48.0],
                egui::Button::new("＋ Video overlay").fill(PANEL_ALT)).clicked() {
                self.import_video();
            }
            if ui.add_sized([ui.available_width(), 48.0],
                egui::Button::new("＋ Photo overlay").fill(PANEL_ALT)).clicked() {
                self.import_image();
            }
        });

        ui.separator();
        ui.label(RichText::new("Imported media").strong());
        for index in 0..self.media.len() {
            if self.media[index].kind == MediaAssetKind::Audio { continue; }
            let selected = self.selected_media == Some(index);
            let name = self.media[index].name.clone();
            if ui.add_sized([ui.available_width(), 40.0],
                egui::Button::new(name).fill(if selected { PANEL_HI } else { PANEL_ALT })
            ).clicked() {
                self.selected_media = Some(index);
                self.selected_clip = None;
            }
        }

        if ui.add_sized([ui.available_width(), 44.0],
            egui::Button::new("＋ Add selected as overlay layer").fill(PURPLE)
        ).clicked() {
            self.add_selected_to_timeline();
            if let Some(index) = self.selected_clip {
                if let Some(overlay_track) = self.tracks.iter().enumerate()
                    .filter(|(_, name)| name.starts_with('V'))
                    .map(|(index, _)| index).last()
                {
                    if let Some(clip) = self.clips.get_mut(index) {
                        clip.track_index = overlay_track;
                    }
                }
            }
            self.mobile_tab = MobileTab::Edit;
        }
        if ui.button("Add text overlay").clicked() {
            self.mobile_tab = MobileTab::Text;
        }
    }

    fn draw_mobile_captions(&mut self, ui: &mut egui::Ui) {
        ui.heading("Captions");
        ui.label(RichText::new("Write a caption on the selected clip and position it over the video.")
            .size(11.0).color(MUTED));
        ui.label(RichText::new("Automatic speech-to-text caption generation is not integrated yet.")
            .size(10.0).color(CYAN));
        let before = self.snapshot();
        let mut changed = false;
        if let Some(clip) = self.selected_clip_mut() {
            changed |= ui.add(egui::TextEdit::multiline(&mut clip.overlay_text)
                .hint_text("Type caption text…")
                .desired_rows(3)).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.overlay_size, 12.0..=72.0)
                .text("Caption size")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.overlay_y, -0.4..=0.4)
                .text("Caption position")).changed();
            if ui.button("Clear caption").clicked() {
                clip.overlay_text.clear();
                changed = true;
            }
        } else {
            ui.label(RichText::new("Select a video or photo clip first.").color(MUTED));
        }
        if changed {
            self.push_undo_snapshot(before);
            self.last_preview_pts = None;
        }
    }

    fn draw_mobile_filters(&mut self, ui: &mut egui::Ui) {
        ui.heading("Filters");
        ui.label(RichText::new("Apply a color look to the selected clip.")
            .size(11.0).color(MUTED));
        let before = self.snapshot();
        let mut preset: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (index, label) in [
                (0, "Original"), (1, "Warm"), (2, "Cool"),
                (3, "Mono"), (4, "Fade"), (5, "Vivid"),
            ] {
                if ui.add_sized([92.0, 42.0], egui::Button::new(label).fill(PANEL_ALT)).clicked() {
                    preset = Some(index);
                }
            }
        });
        let mut changed = false;
        if let Some(index) = preset {
            if let Some(clip) = self.selected_clip_mut() {
                let (brightness, contrast, saturation) = match index {
                    1 => (0.04, 1.08, 1.18),
                    2 => (-0.02, 1.12, 0.88),
                    3 => (0.0, 1.0, 0.0),
                    4 => (0.06, 0.86, 0.72),
                    5 => (0.0, 1.18, 1.45),
                    _ => (0.0, 1.0, 1.0),
                };
                clip.brightness = brightness;
                clip.contrast = contrast;
                clip.saturation = saturation;
                changed = true;
            } else {
                self.status = "Select a video or photo clip before applying a filter.".to_owned();
            }
        }
        if let Some(clip) = self.selected_clip_mut() {
            changed |= ui.add(egui::Slider::new(&mut clip.brightness, -0.5..=0.5)
                .text("Brightness")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.contrast, 0.5..=2.0)
                .text("Contrast")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.saturation, 0.0..=2.5)
                .text("Saturation")).changed();
        } else {
            ui.label(RichText::new("Select a clip to edit its filter values.").color(MUTED));
        }
        if changed {
            self.push_undo_snapshot(before);
            self.last_preview_pts = None;
        }
    }

    fn draw_mobile_stickers(&mut self, ui: &mut egui::Ui) {
        ui.heading("Stickers");
        ui.label(RichText::new("Choose a sticker to place over the selected clip.")
            .size(11.0).color(MUTED));
        let stickers = ["❤️", "⭐", "✨", "🔥", "😂", "🎉", "🐱", "🌈", "💯", "☀️", "🌙", "💜"];
        let mut chosen: Option<&'static str> = None;
        ui.horizontal_wrapped(|ui| {
            for sticker in stickers {
                if ui.add_sized([64.0, 58.0],
                    egui::Button::new(RichText::new(sticker).size(27.0)).fill(PANEL_ALT)
                ).clicked() {
                    chosen = Some(sticker);
                }
            }
        });
        let before = self.snapshot();
        if let Some(sticker) = chosen {
            if let Some(clip) = self.selected_clip_mut() {
                if !clip.overlay_text.is_empty() { clip.overlay_text.push(' '); }
                clip.overlay_text.push_str(sticker);
                self.push_undo_snapshot(before);
                self.last_preview_pts = None;
            } else {
                self.status = "Select a video or photo clip before adding a sticker.".to_owned();
            }
        }
        if let Some(clip) = self.selected_clip_mut() {
            ui.add_space(8.0);
            ui.add(egui::Slider::new(&mut clip.overlay_size, 18.0..=100.0).text("Sticker size"));
            ui.add(egui::Slider::new(&mut clip.overlay_y, -0.4..=0.4).text("Vertical position"));
        }
    }

    fn draw_mobile_adjust(&mut self, ui: &mut egui::Ui) {
        ui.heading("Effects");
        ui.label(RichText::new("Change the selected clip's timing and appearance.").size(11.0).color(MUTED));
        let before = self.snapshot();
        let mut changed = false;
        let local_time = self.selected_clip
            .and_then(|index| self.clips.get(index))
            .map(|clip| self.playhead_ms.saturating_sub(clip.timeline_start_ms))
            .unwrap_or(0);
        if let Some(clip) = self.selected_clip_mut() {
            ui.label(RichText::new("Timing").color(CYAN).strong());
            changed |= ui.add(egui::Slider::new(&mut clip.speed, 0.25..=4.0).text("Speed").suffix("×")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.trim_in_ms, 0..=MAX_TRIM_MS).text("Trim in")).changed();
            let min_out = clip.trim_in_ms.saturating_add(MIN_CLIP_MS).min(MAX_TRIM_MS);
            if clip.trim_out_ms < min_out { clip.trim_out_ms = min_out; }
            changed |= ui.add(egui::Slider::new(&mut clip.trim_out_ms, min_out..=MAX_TRIM_MS).text("Trim out")).changed();

            ui.separator();
            ui.label(RichText::new("Color").color(CYAN).strong());
            changed |= ui.add(egui::Slider::new(&mut clip.brightness, -0.5..=0.5).text("Brightness")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.contrast, 0.5..=2.0).text("Contrast")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.saturation, 0.0..=2.5).text("Saturation")).changed();

            ui.separator();
            ui.label(RichText::new("Fade and transform").color(CYAN).strong());
            changed |= ui.add(egui::Slider::new(&mut clip.fade_in_ms, 0..=5_000).text("Fade in")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.fade_out_ms, 0..=5_000).text("Fade out")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.scale, 0.25..=2.0).text("Scale")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.position_x, -0.5..=0.5).text("Position X")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.position_y, -0.5..=0.5).text("Position Y")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.opacity, 0.0..=1.0).text("Opacity")).changed();

            ui.separator();
            ui.label(RichText::new("Crop and green screen").color(CYAN).strong());
            changed |= ui.add(egui::Slider::new(&mut clip.crop_left, 0.0..=0.45).text("Crop left")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.crop_right, 0.0..=0.45).text("Crop right")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.crop_top, 0.0..=0.45).text("Crop top")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.crop_bottom, 0.0..=0.45).text("Crop bottom")).changed();
            changed |= ui.add(egui::Slider::new(&mut clip.chroma_key_strength, 0.0..=1.0).text("Green key")).changed();
            let add_keyframe = ui.add_sized([ui.available_width(), 42.0], egui::Button::new("＋ Add / update keyframe")).clicked();
            ui.label(RichText::new(format!("Length: {} • {} keyframes", format_time(clip.duration_ms()), clip.keyframes.len())).size(10.0).color(MUTED));
            if add_keyframe {
                let frame = TransformKeyframe {
                    time_ms: local_time,
                    position_x: clip.position_x,
                    position_y: clip.position_y,
                    scale: clip.scale,
                    opacity: clip.opacity,
                };
                if let Some(existing) = clip.keyframes.iter_mut().find(|frame| frame.time_ms == local_time) {
                    *existing = frame;
                } else {
                    clip.keyframes.push(frame);
                    clip.keyframes.sort_by_key(|frame| frame.time_ms);
                }
                changed = true;
            }
        } else {
            ui.label(RichText::new("Add a video or photo to the timeline, then select its clip.").color(MUTED));
        }
        if changed {
            self.push_undo_snapshot(before);
            self.last_preview_pts = None;
        }
    }

    fn draw_mobile_export(&mut self, ui: &mut egui::Ui) {
        let previous_settings = serde_json::to_vec(&self.export).unwrap_or_default();
        ui.heading("Export");
        ui.label(RichText::new("Choose your intended output settings.").size(11.0).color(MUTED));
        ui.label("Format");
        let mut format_changed = false;
        egui::ComboBox::from_id_salt("mobile_export_format")
            .selected_text(self.export.format.label())
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (format, label) in [
                    (ExportFormat::Mp4, "MP4"), (ExportFormat::Mkv, "MKV"),
                    (ExportFormat::Mov, "MOV"), (ExportFormat::WebM, "WebM"),
                    (ExportFormat::Avi, "AVI"), (ExportFormat::Gif, "GIF"),
                    (ExportFormat::Mp3, "MP3 audio"), (ExportFormat::Wav, "WAV audio"),
                ] {
                    format_changed |= ui.selectable_value(&mut self.export.format, format, label).clicked();
                }
            });
        if format_changed { self.export.normalize_codecs(); }

        if self.export.format.is_video() {
            ui.label("Resolution");
            egui::ComboBox::from_id_salt("mobile_export_resolution")
                .selected_text(self.export.resolution.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for preset in [
                        ResolutionPreset::P480, ResolutionPreset::P720, ResolutionPreset::P1080,
                        ResolutionPreset::P1440, ResolutionPreset::P2160,
                        ResolutionPreset::Portrait720, ResolutionPreset::Portrait1080,
                        ResolutionPreset::Square1080, ResolutionPreset::Custom,
                    ] {
                        ui.selectable_value(&mut self.export.resolution, preset, preset.label());
                    }
                });
            if self.export.resolution == ResolutionPreset::Custom {
                ui.horizontal(|ui| {
                    ui.label("Width");
                    ui.add(egui::DragValue::new(&mut self.export.custom_width).range(16..=7680).suffix(" px"));
                });
                ui.horizontal(|ui| {
                    ui.label("Height");
                    ui.add(egui::DragValue::new(&mut self.export.custom_height).range(16..=7680).suffix(" px"));
                });
            }
            egui::ComboBox::from_id_salt("mobile_export_fps")
                .selected_text(format!("{} FPS", self.export.fps))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for fps in [30_u32, 60, 90, 120, 240] {
                        ui.selectable_value(&mut self.export.fps, fps, format!("{fps} FPS"));
                    }
                });
            changed_quality_placeholder(ui, &mut self.export.quality);
            ui.label("Video codec");
            egui::ComboBox::from_id_salt("mobile_export_codec")
                .selected_text(self.export.video_codec.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for codec in self.export.format.video_codecs().iter().copied() {
                        ui.selectable_value(&mut self.export.video_codec, codec, codec.label());
                    }
                });
        }
        ui.checkbox(&mut self.export.include_audio, "Include audio");
        ui.text_edit_singleline(&mut self.export.output_name);
        ui.add_enabled(false, egui::Button::new("Render & export (engine not connected)").min_size(Vec2::new(ui.available_width(), 46.0)));
        ui.label(RichText::new("The export profile is saved, but CatCup still needs its multi-track compositor, audio mixer and encoder before it can produce a finished video file.")
            .size(10.0).color(RED));
        if previous_settings != serde_json::to_vec(&self.export).unwrap_or_default() {
            self.is_dirty = true;
        }
    }

    fn apply_theme(ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals.dark_mode = true;
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.widgets.inactive.bg_fill = PANEL_ALT;
        style.visuals.widgets.hovered.bg_fill = PANEL_HI;
        style.visuals.widgets.active.bg_fill = PURPLE;
        style.visuals.selection.bg_fill = PURPLE;
        style.spacing.item_spacing = Vec2::new(9.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        ctx.set_style(style);
    }

    fn draw_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("catcup_header")
            .exact_height(62.0)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new("=^.^=").size(23.0).color(PURPLE).strong());
                    ui.label(RichText::new("CatCup").size(23.0).strong());
                    ui.separator();
                    ui.add(
                        egui::TextEdit::singleline(&mut self.project_name)
                            .desired_width(185.0)
                            .font(egui::TextStyle::Button),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("↶ Undo").clicked() { self.undo(); }
                        if ui.button("↷ Redo").clicked() { self.redo(); }
                        if ui.button("Open").clicked() { self.open_project(); }
                        if ui.button("Save").clicked() { self.save_project(); }
                        if ui.add(egui::Button::new("Export  ↗").fill(PURPLE)).clicked() {
                            self.show_export_settings = true;
                        }
                        if ui.add(egui::Button::new("＋ Import video").fill(PANEL_ALT)).clicked() {
                            self.import_video();
                        }
                    });
                });
            });
    }

    fn draw_export_settings(&mut self, ctx: &egui::Context) {
        if !self.show_export_settings {
            return;
        }

        let mut open = self.show_export_settings;
        let mut apply_settings = false;

        egui::Window::new("Export settings")
            .open(&mut open)
            .resizable(true)
            .default_width(440.0)
            .min_width(320.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Customize your output before rendering").color(CYAN).strong());
                ui.label(RichText::new("These choices are editable now; actual rendering is not connected yet.")
                    .size(10.0).color(MUTED));
                ui.separator();

                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                    ui.heading("File");
                    ui.label("File name");
                    ui.text_edit_singleline(&mut self.export.output_name);

                    let mut format_changed = false;
                    egui::ComboBox::from_label("Output format")
                        .selected_text(self.export.format.label())
                        .show_ui(ui, |ui| {
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Mp4, "MP4").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Mkv, "MKV").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Mov, "MOV").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::WebM, "WebM").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Avi, "AVI").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Gif, "GIF").clicked();
                            ui.separator();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Mp3, "MP3 audio only").clicked();
                            format_changed |= ui.selectable_value(&mut self.export.format, ExportFormat::Wav, "WAV audio only").clicked();
                        });
                    if format_changed {
                        self.export.normalize_codecs();
                    }

                    let is_video = self.export.format.is_video();
                    let is_gif = self.export.format == ExportFormat::Gif;
                    let is_audio_only = !is_video;

                    ui.separator();
                    if is_video {
                        ui.heading("Video");
                        egui::ComboBox::from_label("Resolution")
                            .selected_text(self.export.resolution.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P480, "854 × 480 (480p)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P720, "1280 × 720 (720p)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P1080, "1920 × 1080 (1080p)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P1440, "2560 × 1440 (1440p / 2K)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::P2160, "3840 × 2160 (2160p / 4K)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::Portrait720, "720 × 1280 (720p portrait)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::Portrait1080, "1080 × 1920 (1080p portrait)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::Square1080, "1080 × 1080 (square)");
                                ui.selectable_value(&mut self.export.resolution, ResolutionPreset::Custom, "Custom dimensions");
                            });

                        if self.export.resolution == ResolutionPreset::Custom {
                            ui.horizontal(|ui| {
                                ui.label("Width");
                                ui.add(egui::DragValue::new(&mut self.export.custom_width).range(16..=7680).suffix(" px"));
                                ui.label("Height");
                                ui.add(egui::DragValue::new(&mut self.export.custom_height).range(16..=7680).suffix(" px"));
                            });
                        }

                        egui::ComboBox::from_label("Frame rate")
                            .selected_text(format!("{} FPS", self.export.fps))
                            .show_ui(ui, |ui| {
                                for fps in [30_u32, 60, 90, 120, 240] {
                                    ui.selectable_value(&mut self.export.fps, fps, format!("{fps} FPS"));
                                }
                            });
                        ui.label(RichText::new("High frame rates need suitable source footage and encoder support; exporting at a higher FPS cannot create genuine missing motion detail.")
                            .size(10.0).color(MUTED));

                        if !is_gif {
                            egui::ComboBox::from_label("Video codec")
                                .selected_text(self.export.video_codec.label())
                                .show_ui(ui, |ui| {
                                    for codec in self.export.format.video_codecs().iter().copied() {
                                        ui.selectable_value(&mut self.export.video_codec, codec, codec.label());
                                    }
                                });
                            egui::ComboBox::from_label("Encoder")
                                .selected_text(self.export.encoder.label())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.export.encoder, EncoderMode::Auto, "Automatic (recommended)");
                                    ui.selectable_value(&mut self.export.encoder, EncoderMode::Hardware, "Hardware encoder");
                                    ui.selectable_value(&mut self.export.encoder, EncoderMode::Software, "Software encoder");
                                });
                            ui.add(egui::Slider::new(&mut self.export.quality, 1..=100).text("Quality").suffix(" / 100"));
                            ui.add(egui::Slider::new(&mut self.export.video_bitrate_mbps, 1.0..=100.0)
                                .text("Video bitrate").suffix(" Mbps").fixed_decimals(1));
                        } else {
                            ui.add(egui::Slider::new(&mut self.export.quality, 1..=100).text("GIF palette quality").suffix(" / 100"));
                            ui.label(RichText::new("GIF is animated image output: it has no audio and uses a limited color palette.")
                                .size(10.0).color(MUTED));
                        }
                    } else {
                        ui.label(RichText::new("Audio-only export: video resolution and frame rate do not apply.")
                            .size(10.0).color(MUTED));
                    }

                    if self.export.format != ExportFormat::Gif {
                        ui.separator();
                        ui.heading("Audio");
                        if !is_audio_only {
                            ui.checkbox(&mut self.export.include_audio, "Include audio");
                        }
                        ui.add_enabled_ui(is_audio_only || self.export.include_audio, |ui| {
                            egui::ComboBox::from_label("Audio codec")
                                .selected_text(self.export.audio_codec.label())
                                .show_ui(ui, |ui| {
                                    for codec in self.export.format.audio_codecs().iter().copied() {
                                        ui.selectable_value(&mut self.export.audio_codec, codec, codec.label());
                                    }
                                });
                            if self.export.audio_codec != AudioCodec::Pcm {
                                ui.add(egui::Slider::new(&mut self.export.audio_bitrate_kbps, 64..=512)
                                    .text("Audio bitrate").suffix(" kbps"));
                            }
                            egui::ComboBox::from_label("Sample rate")
                                .selected_text(format!("{} kHz", self.export.audio_sample_rate / 1_000))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.export.audio_sample_rate, 44_100, "44.1 kHz");
                                    ui.selectable_value(&mut self.export.audio_sample_rate, 48_000, "48 kHz");
                                    ui.selectable_value(&mut self.export.audio_sample_rate, 96_000, "96 kHz");
                                });
                            egui::ComboBox::from_label("Channels")
                                .selected_text(self.export.audio_channels.label())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.export.audio_channels, AudioChannels::Mono, "Mono");
                                    ui.selectable_value(&mut self.export.audio_channels, AudioChannels::Stereo, "Stereo");
                                    ui.selectable_value(&mut self.export.audio_channels, AudioChannels::Surround51, "5.1 surround");
                                });
                        });
                    }

                    ui.separator();
                    ui.label(RichText::new("Output location").strong());
                    ui.label("CatCup will ask where to save the file when export is implemented.");
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Apply settings").clicked() {
                            apply_settings = true;
                        }
                        ui.add_enabled(false, egui::Button::new("Start export"));
                    });
                    ui.label(RichText::new("Export engine not connected — no file will be rendered yet.")
                        .size(10.0).color(RED));
                });
            });

        if apply_settings {
            self.show_export_settings = false;
            let profile_details = if self.export.format.is_video() {
                format!(
                    "{} • {} FPS • {}",
                    self.export.format.label(),
                    self.export.fps,
                    if self.export.resolution == ResolutionPreset::Custom {
                        format!("{}×{}", self.export.custom_width, self.export.custom_height)
                    } else {
                        self.export.resolution.label().to_owned()
                    }
                )
            } else {
                format!("{} • audio only", self.export.format.label())
            };
            self.status = format!(
                "Export profile set: {profile_details}. Rendering is not connected yet."
            );
        } else {
            self.show_export_settings = open;
        }
    }

    fn draw_media_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("media_panel")
            .default_width(214.0)
            .min_width(176.0)
            .resizable(true)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.heading("Media");
                ui.label(RichText::new("PROJECT ASSETS").size(9.0).color(MUTED).strong());
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("＋ Video").fill(PANEL_ALT)).clicked() {
                        self.import_video();
                    }
                    if ui.add(egui::Button::new("＋ Audio").fill(PANEL_ALT)).clicked() {
                        self.import_audio();
                    }
                });
                ui.add_space(8.0);

                if self.media.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(22.0);
                        ui.label(RichText::new("▣").size(34.0).color(MUTED));
                        ui.label(RichText::new("No media yet").color(TEXT).strong());
                        ui.label(RichText::new("Import videos and photos to build your edit.").size(11.0).color(MUTED));
                    });
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for index in 0..self.media.len() {
                            let name = self.media[index].name.clone();
                            let selected = self.selected_media == Some(index);
                            let icon = match self.media[index].kind {
                                MediaAssetKind::Video => "🎞",
                                MediaAssetKind::Audio => "♫",
                                MediaAssetKind::Image => "▧",
                            };
                            let response = ui.selectable_label(selected, format!("{icon}  {name}"));
                            if response.clicked() {
                                self.selected_media = Some(index);
                            }
                        }
                    });
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.separator();
                    ui.label(RichText::new("LOCAL-FIRST").size(9.0).color(GREEN).strong());
                    ui.label(RichText::new("Your media stays on this device.").size(10.0).color(MUTED));
                    ui.label(RichText::new(format!("{} asset(s)", self.media.len())).size(11.0).color(MUTED));
                });
            });
    }

    fn draw_inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector_panel")
            .default_width(242.0)
            .min_width(205.0)
            .resizable(true)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.heading("Inspector");
                ui.label(RichText::new("SELECTED CLIP").size(9.0).color(MUTED).strong());
                let Some(index) = self.selected_clip else {
                    ui.add_space(12.0);
                    ui.label(RichText::new("Select a clip on the timeline to edit its properties.").color(MUTED));
                    return;
                };
                if index >= self.clips.len() {
                    self.selected_clip = None;
                    return;
                }

                let asset_index = self.clips[index].asset_index;
                let name = self.media.get(asset_index)
                    .map(|asset| asset.name.clone())
                    .unwrap_or_else(|| "Missing source".to_owned());
                ui.label(RichText::new(name).strong().color(TEXT));
                ui.separator();

                let undo_before_inspector = self.snapshot();
                let clip_local_playhead_ms = self.playhead_ms.saturating_sub(
                    self.clips.get(index).map(|clip| clip.timeline_start_ms).unwrap_or(0)
                );
                let mut preview_effect_changed = false;
                if let Some(clip) = self.selected_clip_mut() {
                    ui.label(RichText::new("Source trim").color(CYAN).strong());
                    let max_in = clip.trim_out_ms.saturating_sub(MIN_CLIP_MS).min(MAX_TRIM_MS);
                    let in_range = 0..=max_in;
                    ui.label(RichText::new(format!("In   {}", format_time(clip.trim_in_ms))).size(11.0).color(MUTED));
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.trim_in_ms, in_range).show_value(false)).changed();

                    let min_out = clip.trim_in_ms.saturating_add(MIN_CLIP_MS).min(MAX_TRIM_MS);
                    ui.label(RichText::new(format!("Out  {}", format_time(clip.trim_out_ms))).size(11.0).color(MUTED));
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.trim_out_ms, min_out..=MAX_TRIM_MS).show_value(false)).changed();

                    ui.separator();
                    ui.label(RichText::new("Timeline position").color(CYAN).strong());
                    ui.label(RichText::new(format_time(clip.timeline_start_ms)).size(11.0).color(MUTED));
                    preview_effect_changed |= ui.add(
                        egui::Slider::new(&mut clip.timeline_start_ms, 0..=300_000)
                            .show_value(false)
                    ).changed();

                    ui.separator();
                    ui.label(RichText::new("Playback").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.speed, 0.25..=4.0).text("Speed").suffix("×")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.volume, 0.0..=1.0).text("Volume")).changed();
                    preview_effect_changed |= ui.checkbox(&mut clip.muted, "Mute this clip").changed();

                    ui.separator();
                    ui.label(RichText::new("Color grading").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.brightness, -0.5..=0.5).text("Brightness")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.contrast, 0.5..=2.0).text("Contrast")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.saturation, 0.0..=2.5).text("Saturation")).changed();

                    ui.separator();
                    ui.label(RichText::new("Fade").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.fade_in_ms, 0..=5_000).text("Fade in").suffix(" ms")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.fade_out_ms, 0..=5_000).text("Fade out").suffix(" ms")).changed();

                    ui.separator();
                    ui.label(RichText::new("Text overlay").color(CYAN).strong());
                    preview_effect_changed |= ui.text_edit_singleline(&mut clip.overlay_text).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.overlay_size, 12.0..=72.0).text("Text size")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.overlay_y, -0.4..=0.4).text("Text vertical position")).changed();

                    ui.separator();
                    ui.label(RichText::new("Transform").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.scale, 0.25..=2.0).text("Scale")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.position_x, -0.5..=0.5).text("Position X")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.position_y, -0.5..=0.5).text("Position Y")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.opacity, 0.0..=1.0).text("Opacity")).changed();
                    ui.label(RichText::new("Crop / mask").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.crop_left, 0.0..=0.45).text("Crop left")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.crop_right, 0.0..=0.45).text("Crop right")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.crop_top, 0.0..=0.45).text("Crop top")).changed();
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.crop_bottom, 0.0..=0.45).text("Crop bottom")).changed();
                    ui.label(RichText::new("Green-screen key").color(CYAN).strong());
                    preview_effect_changed |= ui.add(egui::Slider::new(&mut clip.chroma_key_strength, 0.0..=1.0).text("Key strength")).changed();
                    ui.label(RichText::new("Animation keyframes").color(CYAN).strong());
                    if ui.button("＋ Add / update keyframe here").clicked() {
                        let frame = TransformKeyframe {
                            time_ms: clip_local_playhead_ms,
                            position_x: clip.position_x,
                            position_y: clip.position_y,
                            scale: clip.scale,
                            opacity: clip.opacity,
                        };
                        if let Some(existing) = clip.keyframes.iter_mut().find(|frame| frame.time_ms == clip_local_playhead_ms) {
                            *existing = frame;
                        } else {
                            clip.keyframes.push(frame);
                            clip.keyframes.sort_by_key(|frame| frame.time_ms);
                        }
                        preview_effect_changed = true;
                    }
                    ui.label(RichText::new(format!("{} keyframe(s) • animated position / scale / opacity", clip.keyframes.len()))
                        .size(10.0).color(MUTED));

                    ui.separator();
                    ui.label(RichText::new(format!("Segment length: {}", format_time(clip.duration_ms())))
                        .size(11.0).color(GREEN).strong());
                    ui.label(RichText::new("Speed and volume affect source preview. Final composition/export will use the render engine when connected.")
                        .size(10.0).color(MUTED));
                }
                if preview_effect_changed {
                    self.push_undo_snapshot(undo_before_inspector);
                    self.last_preview_pts = None;
                }
                if let Some(index) = self.selected_clip {
                    if let (Some(clip), Some(player)) = (self.clips.get(index), self.player.as_ref()) {
                        if self.player_asset_index == Some(clip.asset_index) {
                            player.set_speed(clip.speed as f64);
                            player.set_volume(clip.volume);
                            player.set_muted(clip.muted);
                        }
                    }
                }
            });
    }

    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        self.update_preview_frame(ui.ctx());
        if self.is_playing { ui.ctx().request_repaint_after(Duration::from_millis(16)); }
        ui.vertical_centered(|ui| {
            let available = ui.available_size();
            let aspect = self.preview_aspect.clamp(0.35, 2.5);
            let max_height = (available.y * 0.52).clamp(180.0, 360.0);
            let max_width = available.x.min(820.0).max(220.0);
            let width = max_width.min(max_height * aspect);
            let height = width / aspect;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            ui.painter().rect_filled(rect, 12.0, Color32::from_rgb(3, 5, 10));
            ui.painter().rect_stroke(
                rect,
                12.0,
                egui::Stroke::new(1.0_f32, PANEL_HI),
                egui::StrokeKind::Inside,
            );

            let title = self.selected_clip
                .and_then(|index| self.clips.get(index))
                .and_then(|clip| self.media.get(clip.asset_index))
                .map(|asset| asset.name.clone());

            if let Some(texture) = self.preview_texture.as_ref() {
                let (transform, crop) = self.selected_clip.and_then(|index| self.clips.get(index))
                    .map(|clip| (
                        clip.transform_at(self.playhead_ms.saturating_sub(clip.timeline_start_ms)),
                        (clip.crop_left, clip.crop_top, 1.0 - clip.crop_right, 1.0 - clip.crop_bottom),
                    ))
                    .unwrap_or(((1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0)));
                let image_size = rect.size() * transform.0.clamp(0.25, 2.0);
                let image_center = rect.center() + Vec2::new(
                    transform.1 * rect.width(),
                    transform.2 * rect.height(),
                );
                let image_rect = egui::Rect::from_center_size(image_center, image_size);
                let preview_painter = ui.painter().with_clip_rect(rect);
                preview_painter.image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(
                        egui::pos2(crop.0.clamp(0.0, 0.45), crop.1.clamp(0.0, 0.45)),
                        egui::pos2(crop.2.clamp(0.55, 1.0), crop.3.clamp(0.55, 1.0)),
                    ),
                    Color32::from_rgba_unmultiplied(255, 255, 255, (transform.3.clamp(0.0, 1.0) * 255.0) as u8),
                );
                if let Some(clip) = self.selected_clip.and_then(|index| self.clips.get(index)) {
                    if !clip.overlay_text.trim().is_empty() {
                        let y = rect.center().y + clip.overlay_y * rect.height();
                        let font = FontId::proportional(clip.overlay_size);
                        let center = egui::pos2(rect.center().x, y);
                        if clip.overlay_shadow {
                            preview_painter.text(
                                center + Vec2::new(2.0, 3.0),
                                Align2::CENTER_CENTER,
                                clip.overlay_text.as_str(),
                                font.clone(),
                                Color32::from_black_alpha(190),
                            );
                        }
                        if clip.overlay_stroke > 0.0 {
                            let radius = clip.overlay_stroke.clamp(1.0, 5.0);
                            for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0),
                                (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] {
                                preview_painter.text(
                                    center + Vec2::new(dx * radius, dy * radius),
                                    Align2::CENTER_CENTER,
                                    clip.overlay_text.as_str(),
                                    font.clone(),
                                    Color32::BLACK,
                                );
                            }
                        }
                        if clip.overlay_gradient {
                            let chars: Vec<char> = clip.overlay_text.chars().collect();
                            let mut widths = Vec::with_capacity(chars.len());
                            let mut total_width = 0.0_f32;
                            for ch in &chars {
                                let galley = preview_painter.layout_no_wrap(ch.to_string(), font.clone(), Color32::WHITE);
                                total_width += galley.size().x;
                                widths.push(galley.size().x);
                            }
                            let mut x = center.x - total_width * 0.5;
                            for (index, ch) in chars.iter().enumerate() {
                                let t = if chars.len() <= 1 { 0.5 } else { index as f32 / (chars.len() - 1) as f32 };
                                let color = Color32::from_rgb(
                                    (95.0 + (45.0 - 95.0) * t) as u8,
                                    (198.0 + (164.0 - 198.0) * t) as u8,
                                    255,
                                );
                                let galley = preview_painter.layout_no_wrap(ch.to_string(), font.clone(), color);
                                preview_painter.galley(
                                    egui::pos2(x, center.y - galley.size().y * 0.5),
                                    galley,
                                    color,
                                );
                                x += widths.get(index).copied().unwrap_or(0.0);
                            }
                        } else {
                            preview_painter.text(
                                center,
                                Align2::CENTER_CENTER,
                                clip.overlay_text.as_str(),
                                font,
                                Color32::WHITE,
                            );
                        }
                    }
                }
            } else if let Some(name) = title {
                ui.painter().text(
                    rect.center() - Vec2::new(0.0, 12.0),
                    Align2::CENTER_CENTER,
                    "DECODER READY / WAITING FOR FRAME",
                    FontId::proportional(15.0),
                    CYAN,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 15.0),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(12.0),
                    TEXT,
                );
            } else {
                ui.painter().text(
                    rect.center() - Vec2::new(0.0, 10.0),
                    Align2::CENTER_CENTER,
                    "CatCup",
                    FontId::proportional(34.0),
                    PURPLE,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 25.0),
                    Align2::CENTER_CENTER,
                    "Import a video to start your edit",
                    FontId::proportional(13.0),
                    MUTED,
                );
            }

            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if ui.button(if self.is_playing { "Ⅱ Pause" } else { "▶ Play" }).clicked() {
                    if self.is_playing { self.pause_preview(); } else { self.start_preview(); }
                }
                if ui.button("⟲").clicked() {
                    self.playhead_ms = 0;
                    if let Some(player) = self.player.as_ref() {
                        player.seek(Duration::from_millis(0));
                        player.pause();
                    }
                    self.is_playing = false;
                }
                ui.label(RichText::new(format_time(self.playhead_ms)).color(CYAN).monospace());
                ui.label(RichText::new("16:9").size(10.0).color(MUTED));
            });
        });
    }

    fn draw_timeline(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline_panel")
            .resizable(true)
            .default_height(286.0)
            .min_height(210.0)
            .frame(egui::Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Timeline");
                    ui.label(RichText::new(format!("{} CLIP(S)", self.clips.len())).size(9.0).color(MUTED));
                    if ui.button("＋ Add to timeline").clicked() {
                        self.add_selected_to_timeline();
                    }
                    if ui.button("✂ Split").clicked() {
                        self.split_selected_clip();
                    }
                    if ui.button("Delete").clicked() {
                        self.remove_selected_clip();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("Zoom").size(10.0).color(MUTED));
                        ui.add(egui::Slider::new(&mut self.zoom, 0.5..=2.5).show_value(false).fixed_decimals(1));
                    });
                });
                ui.separator();

                let max_time = self.timeline_end_ms().max(30_000);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Playhead").size(10.0).color(MUTED));
                    ui.add(
                        egui::Slider::new(&mut self.playhead_ms, 0..=max_time)
                            .show_value(false)
                    );
                    ui.label(RichText::new(format_time(self.playhead_ms)).color(CYAN).monospace());
                });

                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    let total_width = (max_time as f32 / 1_000.0 * 34.0 * self.zoom)
                        .max(520.0)
                        .min(2_400.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(52.0, 25.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| { ui.label(RichText::new("TIME").size(9.0).color(MUTED)); }
                        );
                        let (ruler, _) = ui.allocate_exact_size(Vec2::new(total_width, 25.0), Sense::hover());
                        ui.painter().line_segment(
                            [ruler.left_bottom(), ruler.right_bottom()],
                            egui::Stroke::new(1.0_f32, PANEL_HI),
                        );
                        for second in 0..=(max_time / 1_000).min(60) {
                            let x = ruler.left() + second as f32 * 34.0 * self.zoom;
                            ui.painter().line_segment(
                                [egui::pos2(x, ruler.top() + 12.0), egui::pos2(x, ruler.bottom())],
                                egui::Stroke::new(1.0_f32, PANEL_HI),
                            );
                            ui.painter().text(
                                egui::pos2(x + 3.0, ruler.top() + 2.0),
                                Align2::LEFT_TOP,
                                format!("{second}s"),
                                FontId::proportional(9.0),
                                MUTED,
                            );
                        }
                    });

                    for track_index in 0..self.tracks.len() {
                        let track_name = self.tracks[track_index].clone();
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(52.0, 46.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let audio_lane = track_name.starts_with('A');
                                    ui.label(RichText::new(track_name).strong().color(if audio_lane { GREEN } else { CYAN }));
                                }
                            );

                            let (lane, _) = ui.allocate_exact_size(Vec2::new(total_width, 42.0), Sense::hover());
                            ui.painter().rect_filled(lane, 4.0, Color32::from_rgb(13, 16, 25));
                            let mut clicked_clip = None;
                            let mut dragged_clip: Option<(usize, f32, f32)> = None;
                            let mut end_drag = false;
                            let mut start_undo_drag = false;

                            for (clip_index, clip) in self.clips.iter().enumerate() {
                                if clip.track_index != track_index { continue; }
                                let x = lane.left() + clip.timeline_start_ms as f32 / 1_000.0 * 34.0 * self.zoom;
                                let width = (clip.duration_ms() as f32 / 1_000.0 * 34.0 * self.zoom).max(46.0);
                                let clip_rect = egui::Rect::from_min_size(
                                    egui::pos2(x, lane.top() + 4.0),
                                    Vec2::new(width, 34.0),
                                );
                                let is_audio_asset = self.media.get(clip.asset_index)
                                    .map(|asset| asset.kind == MediaAssetKind::Audio).unwrap_or(false);
                                let color = if self.selected_clip == Some(clip_index) { PURPLE } else if is_audio_asset { Color32::from_rgb(49, 112, 91) } else { Color32::from_rgb(48, 82, 125) };
                                ui.painter().rect_filled(clip_rect, 5.0, color);
                                let label = self.media.get(clip.asset_index)
                                    .map(|asset| asset.name.clone())
                                    .unwrap_or_else(|| "Video".to_owned());
                                ui.painter().text(
                                    clip_rect.left_center() + Vec2::new(8.0, 0.0),
                                    Align2::LEFT_CENTER,
                                    label,
                                    FontId::proportional(10.0),
                                    Color32::WHITE,
                                );
                                let response = ui.interact(clip_rect, ui.id().with(("clip", clip_index)), Sense::click_and_drag());
                                if response.clicked() { clicked_clip = Some(clip_index); }
                                if response.drag_started() {
                                    start_undo_drag = true;
                                    self.drag_origin = Some((clip_index, clip.timeline_start_ms, clip.track_index));
                                }
                                if response.dragged() {
                                    if self.drag_origin.is_some() {
                                        let delta = response.drag_delta();
                                        dragged_clip = Some((clip_index, delta.x, delta.y));
                                        self.selected_clip = Some(clip_index);
                                    }
                                }
                                if response.drag_stopped() {
                                    end_drag = true;
                                }
                            }

                            let playhead_x = lane.left() + self.playhead_ms as f32 / 1_000.0 * 34.0 * self.zoom;
                            ui.painter().line_segment(
                                [egui::pos2(playhead_x, lane.top()), egui::pos2(playhead_x, lane.bottom())],
                                egui::Stroke::new(2.0_f32, RED),
                            );
                            if start_undo_drag {
                                self.push_undo();
                            }
                            if let Some((index, delta_x, delta_y)) = dragged_clip {
                                if let Some((origin_index, origin_ms, origin_track)) = self.drag_origin {
                                    if origin_index == index {
                                        let delta_ms = (delta_x / (34.0 * self.zoom) * 1_000.0).round() as i64;
                                        let unsnapped = if delta_ms >= 0 {
                                            origin_ms.saturating_add(delta_ms as u64)
                                        } else {
                                            origin_ms.saturating_sub(delta_ms.unsigned_abs())
                                        };
                                        let new_start = ((unsnapped + 50) / 100) * 100;
                                        let is_audio = self.media.get(self.clips[index].asset_index)
                                            .map(|asset| asset.kind == MediaAssetKind::Audio).unwrap_or(false);
                                        let eligible: Vec<usize> = self.tracks.iter().enumerate()
                                            .filter(|(_, name)| name.starts_with(if is_audio { 'A' } else { 'V' }))
                                            .map(|(track, _)| track)
                                            .collect();
                                        let current_order = eligible.iter().position(|track| *track == origin_track).unwrap_or(0);
                                        let requested = (current_order as i32 + (delta_y / 46.0).round() as i32)
                                            .clamp(0, eligible.len().saturating_sub(1) as i32) as usize;
                                        let new_track = eligible.get(requested).copied().unwrap_or(origin_track);
                                        if let Some(clip) = self.clips.get_mut(index) {
                                            clip.timeline_start_ms = new_start;
                                            clip.track_index = new_track;
                                        }
                                    }
                                }
                            }
                            if end_drag {
                                self.drag_origin = None;
                            }
                            if let Some(index) = clicked_clip {
                                self.selected_clip = Some(index);
                                self.status = "Selected timeline segment.".to_owned();
                            }
                        });
                    }
                });

                ui.horizontal(|ui| {
                    if ui.button("＋ Video track").clicked() {
                        self.push_undo();
                        self.tracks.insert(self.tracks.len().saturating_sub(1), format!("V{}", self.tracks.len()));
                        self.status = "Added an empty video track.".to_owned();
                    }
                    if ui.button("＋ Audio track").clicked() {
                        self.push_undo();
                        self.tracks.push(format!("A{}", self.tracks.iter().filter(|name| name.starts_with('A')).count() + 1));
                        self.status = "Added an empty audio track. Audio import and waveform processing are next.".to_owned();
                    }
                });
            });
    }
}

impl Default for CatCup {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for CatCup {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        Self::apply_theme(ctx);
        let undo_pressed = ctx.input(|input| {
            input.modifiers.ctrl && input.key_pressed(egui::Key::Z) && !input.modifiers.shift
        });
        let redo_pressed = ctx.input(|input| {
            input.modifiers.ctrl
                && (input.key_pressed(egui::Key::Y)
                    || (input.modifiers.shift && input.key_pressed(egui::Key::Z)))
        });
        if undo_pressed { self.undo(); }
        if redo_pressed { self.redo(); }
        self.receive_imports(ctx);
        self.autosave_if_due();

        // Phones, including landscape orientation, use the touch-first
        // editing workspace. Wider windows keep the resizable desktop panels.
        if ctx.screen_rect().width() <= 960.0 {
            self.draw_mobile_ui(ctx);
        } else {
            self.draw_header(ctx);
            self.draw_export_settings(ctx);
            self.draw_media_panel(ctx);
            self.draw_inspector(ctx);
            self.draw_timeline(ctx);

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG).inner_margin(14.0))
                .show(ctx, |ui| {
                    self.draw_preview(ui);
                });

            egui::TopBottomPanel::bottom("status_bar")
                .exact_height(28.0)
                .frame(egui::Frame::new().fill(PANEL_ALT))
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(RichText::new("●").color(GREEN).size(9.0));
                        ui.label(RichText::new(self.status.as_str()).size(10.0).color(MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("RUST • EFRAME 0.31").size(9.0).color(PURPLE).strong());
                        });
                    });
                });
        }
    }
}

fn copy_media_to_storage(source: &std::path::Path, storage_dir: &std::path::Path, original_name: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(storage_dir).map_err(|error| error.to_string())?;
    let extension = std::path::Path::new(original_name)
        .extension()
        .and_then(|value| value.to_str())
        .or_else(|| source.extension().and_then(|value| value.to_str()))
        .unwrap_or("media");
    let stem = safe_file_stem(original_name);
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let destination = storage_dir.join(format!("{stem}-{unique}.{extension}"));
    std::fs::copy(source, &destination).map_err(|error| error.to_string())?;
    Ok(destination)
}

fn changed_quality_placeholder(ui: &mut egui::Ui, quality: &mut u32) {
    ui.add(egui::Slider::new(quality, 1..=100).text("Quality"));
}

fn default_speed() -> f32 { 1.0 }
fn default_volume() -> f32 { 1.0 }
fn default_contrast() -> f32 { 1.0 }
fn default_saturation() -> f32 { 1.0 }
fn default_overlay_size() -> f32 { 32.0 }
fn default_scale() -> f32 { 1.0 }
fn default_opacity() -> f32 { 1.0 }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

fn safe_file_stem(value: &str) -> String {
    let cleaned: String = value.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "CatCup_Project".to_owned() } else { trimmed.to_owned() }
}

fn format_time(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1_000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let millis = milliseconds % 1_000;
    format!("{minutes:02}:{seconds:02}.{:02}", millis / 10)
}
