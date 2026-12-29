use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Vec2};
use robius_file_picker::{FileDialog, LocalFile};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

const BG: Color32 = Color32::from_rgb(10, 12, 19);
const PANEL: Color32 = Color32::from_rgb(19, 23, 35);
const PANEL_ALT: Color32 = Color32::from_rgb(28, 34, 50);
const PANEL_HI: Color32 = Color32::from_rgb(37, 44, 64);
const PURPLE: Color32 = Color32::from_rgb(151, 124, 255);
const CYAN: Color32 = Color32::from_rgb(93, 213, 226);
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

struct ImportedMedia {
    name: String,
    path: PathBuf,
    _backing_file: LocalFile,
}

#[derive(Clone)]
struct TimelineClip {
    asset_index: usize,
    track_index: usize,
    timeline_start_ms: u64,
    trim_in_ms: u64,
    trim_out_ms: u64,
}

impl TimelineClip {
    fn duration_ms(&self) -> u64 {
        self.trim_out_ms.saturating_sub(self.trim_in_ms)
    }

    fn timeline_end_ms(&self) -> u64 {
        self.timeline_start_ms.saturating_add(self.duration_ms())
    }
}

enum PickerMessage {
    Imported(String, LocalFile),
    Failed(String),
}

pub struct CatCup {
    project_name: String,
    media: Vec<ImportedMedia>,
    clips: Vec<TimelineClip>,
    tracks: Vec<String>,
    selected_media: Option<usize>,
    selected_clip: Option<usize>,
    playhead_ms: u64,
    zoom: f32,
    is_playing: bool,
    status: String,
    import_tx: Sender<PickerMessage>,
    import_rx: Receiver<PickerMessage>,
}

impl CatCup {
    pub fn new() -> Self {
        let (import_tx, import_rx) = mpsc::channel();
        Self {
            project_name: "Untitled project".to_owned(),
            media: Vec::new(),
            clips: Vec::new(),
            tracks: vec!["V2".to_owned(), "V1".to_owned(), "A1".to_owned()],
            selected_media: None,
            selected_clip: None,
            playhead_ms: 0,
            zoom: 1.0,
            is_playing: false,
            status: "Import a video to start your first CatCup project.".to_owned(),
            import_tx,
            import_rx,
        }
    }

    fn import_video(&mut self) {
        let sender = self.import_tx.clone();
        let result = FileDialog::new()
            .set_title("Import video into CatCup")
            .add_filter("Video files", VIDEO_EXTENSIONS)
            .pick_video(move |result| match result {
                Ok(Some(file)) => {
                    let name = file.file_name()
                        .unwrap_or("Imported video")
                        .to_owned();
                    match file.into_local_file() {
                        Ok(local_file) => {
                            let _ = sender.send(PickerMessage::Imported(name, local_file));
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

    fn receive_imports(&mut self, ctx: &egui::Context) {
        let mut received_any = false;
        while let Ok(message) = self.import_rx.try_recv() {
            received_any = true;
            match message {
                PickerMessage::Imported(name, backing_file) => {
                    let path = backing_file.path().to_path_buf();
                    self.media.push(ImportedMedia {
                        name: name.clone(),
                        path,
                        _backing_file: backing_file,
                    });
                    self.selected_media = Some(self.media.len() - 1);
                    self.status = format!(
                        "Imported {name}. The file is accepted; codec probing and frame decoding are still to be connected."
                    );
                }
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
            self.status = "Select a video in the Media panel first.".to_owned();
            return;
        };
        if asset_index >= self.media.len() {
            self.status = "The selected media is no longer available.".to_owned();
            return;
        }

        let start = self.timeline_end_ms();
        self.clips.push(TimelineClip {
            asset_index,
            track_index: 1.min(self.tracks.len().saturating_sub(1)),
            timeline_start_ms: start,
            trim_in_ms: 0,
            trim_out_ms: DEFAULT_CLIP_LENGTH_MS,
        });
        self.selected_clip = Some(self.clips.len() - 1);
        self.playhead_ms = start;
        self.status = "Added an editable 8-second draft segment. Source-duration probing is not connected yet.".to_owned();
    }

    fn timeline_end_ms(&self) -> u64 {
        self.clips.iter().map(TimelineClip::timeline_end_ms).max().unwrap_or(0)
    }

    fn remove_selected_clip(&mut self) {
        let Some(index) = self.selected_clip else { return };
        if index < self.clips.len() {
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

        let split_source_time = original.trim_in_ms
            + (self.playhead_ms - original.timeline_start_ms);
        if split_source_time.saturating_sub(original.trim_in_ms) < MIN_CLIP_MS
            || original.trim_out_ms.saturating_sub(split_source_time) < MIN_CLIP_MS
        {
            self.status = "The split needs at least 250 ms on both sides.".to_owned();
            return;
        }

        self.clips[index].trim_out_ms = split_source_time;
        let right = TimelineClip {
            asset_index: original.asset_index,
            track_index: original.track_index,
            timeline_start_ms: self.playhead_ms,
            trim_in_ms: split_source_time,
            trim_out_ms: original.trim_out_ms,
        };
        self.clips.insert(index + 1, right);
        self.selected_clip = Some(index + 1);
        self.status = "Split the selected draft segment at the playhead.".to_owned();
    }

    fn selected_clip_mut(&mut self) -> Option<&mut TimelineClip> {
        self.selected_clip.and_then(|index| self.clips.get_mut(index))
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
                        ui.add_enabled(false, egui::Button::new("Export  ↗"));
                        ui.label(RichText::new("EXPORT ENGINE NEXT").size(9.0).color(MUTED));
                        if ui.add(egui::Button::new("＋ Import video").fill(PURPLE)).clicked() {
                            self.import_video();
                        }
                    });
                });
            });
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
                if ui.add(egui::Button::new("＋ Import video").fill(PANEL_ALT)).clicked() {
                    self.import_video();
                }
                ui.add_space(8.0);

                if self.media.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(22.0);
                        ui.label(RichText::new("▣").size(34.0).color(MUTED));
                        ui.label(RichText::new("No media yet").color(TEXT).strong());
                        ui.label(RichText::new("Import videos to build your edit.").size(11.0).color(MUTED));
                    });
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for index in 0..self.media.len() {
                            let name = self.media[index].name.clone();
                            let selected = self.selected_media == Some(index);
                            let response = ui.selectable_label(selected, format!("🎞  {name}"));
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

                if let Some(clip) = self.selected_clip_mut() {
                    ui.label(RichText::new("Source trim").color(CYAN).strong());
                    let max_in = clip.trim_out_ms.saturating_sub(MIN_CLIP_MS).min(MAX_TRIM_MS);
                    let in_range = 0..=max_in;
                    ui.label(RichText::new(format!("In   {}", format_time(clip.trim_in_ms))).size(11.0).color(MUTED));
                    ui.add(egui::Slider::new(&mut clip.trim_in_ms, in_range).show_value(false));

                    let min_out = clip.trim_in_ms.saturating_add(MIN_CLIP_MS).min(MAX_TRIM_MS);
                    ui.label(RichText::new(format!("Out  {}", format_time(clip.trim_out_ms))).size(11.0).color(MUTED));
                    ui.add(egui::Slider::new(&mut clip.trim_out_ms, min_out..=MAX_TRIM_MS).show_value(false));

                    ui.separator();
                    ui.label(RichText::new("Timeline position").color(CYAN).strong());
                    ui.label(RichText::new(format_time(clip.timeline_start_ms)).size(11.0).color(MUTED));
                    ui.add(
                        egui::Slider::new(&mut clip.timeline_start_ms, 0..=300_000)
                            .show_value(false)
                    );

                    ui.separator();
                    ui.label(RichText::new(format!("Segment length: {}", format_time(clip.duration_ms())))
                        .size(11.0).color(GREEN).strong());
                    ui.label(RichText::new("Draft trim values only. Media duration validation and rendering are not connected yet.")
                        .size(10.0).color(MUTED));
                }
            });
    }

    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("PREVIEW").size(10.0).color(MUTED).strong());
            let available = ui.available_size();
            let width = available.x.min(820.0).max(280.0);
            let height = (width * 9.0 / 16.0).min((available.y - 54.0).max(150.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            ui.painter().rect_filled(rect, 12.0, Color32::from_rgb(3, 5, 10));
            ui.painter().rect_stroke(
                rect,
                12.0,
                egui::Stroke::new(1.0, PANEL_HI),
                egui::StrokeKind::Inside,
            );

            let title = self.selected_clip
                .and_then(|index| self.clips.get(index))
                .and_then(|clip| self.media.get(clip.asset_index))
                .map(|asset| asset.name.clone());

            if let Some(name) = title {
                ui.painter().text(
                    rect.center() - Vec2::new(0.0, 12.0),
                    Align2::CENTER_CENTER,
                    "VIDEO PREVIEW ENGINE",
                    FontId::proportional(17.0),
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
                    self.is_playing = !self.is_playing;
                    self.status = if self.is_playing {
                        "Playback controls are a UI placeholder until the decoder is connected.".to_owned()
                    } else {
                        "Preview playback paused.".to_owned()
                    };
                }
                if ui.button("⟲").clicked() {
                    self.playhead_ms = 0;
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
                            egui::Stroke::new(1.0, PANEL_HI),
                        );
                        for second in 0..=(max_time / 1_000).min(60) {
                            let x = ruler.left() + second as f32 * 34.0 * self.zoom;
                            ui.painter().line_segment(
                                [egui::pos2(x, ruler.top() + 12.0), egui::pos2(x, ruler.bottom())],
                                egui::Stroke::new(1.0, PANEL_HI),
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
                                    ui.label(RichText::new(track_name).strong().color(if track_index == 2 { GREEN } else { CYAN }));
                                }
                            );

                            let (lane, _) = ui.allocate_exact_size(Vec2::new(total_width, 42.0), Sense::hover());
                            ui.painter().rect_filled(lane, 4.0, Color32::from_rgb(13, 16, 25));
                            let mut clicked_clip = None;

                            for (clip_index, clip) in self.clips.iter().enumerate() {
                                if clip.track_index != track_index { continue; }
                                let x = lane.left() + clip.timeline_start_ms as f32 / 1_000.0 * 34.0 * self.zoom;
                                let width = (clip.duration_ms() as f32 / 1_000.0 * 34.0 * self.zoom).max(46.0);
                                let clip_rect = egui::Rect::from_min_size(
                                    egui::pos2(x, lane.top() + 4.0),
                                    Vec2::new(width, 34.0),
                                );
                                let color = if self.selected_clip == Some(clip_index) { PURPLE } else if track_index == 2 { Color32::from_rgb(49, 112, 91) } else { Color32::from_rgb(48, 82, 125) };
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
                                let response = ui.interact(clip_rect, ui.id().with(("clip", clip_index)), Sense::click());
                                if response.clicked() { clicked_clip = Some(clip_index); }
                            }

                            let playhead_x = lane.left() + self.playhead_ms as f32 / 1_000.0 * 34.0 * self.zoom;
                            ui.painter().line_segment(
                                [egui::pos2(playhead_x, lane.top()), egui::pos2(playhead_x, lane.bottom())],
                                egui::Stroke::new(2.0, RED),
                            );
                            if let Some(index) = clicked_clip {
                                self.selected_clip = Some(index);
                                self.status = "Selected timeline segment.".to_owned();
                            }
                        });
                    }
                });

                ui.horizontal(|ui| {
                    if ui.button("＋ Video track").clicked() {
                        self.tracks.insert(self.tracks.len().saturating_sub(1), format!("V{}", self.tracks.len()));
                        self.status = "Added an empty video track.".to_owned();
                    }
                    if ui.button("＋ Audio track").clicked() {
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
        self.receive_imports(ctx);
        self.draw_header(ctx);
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

fn format_time(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1_000;
    let minutes = total_seconds / 60;
    let seconds = total_seconds % 60;
    let millis = milliseconds % 1_000;
    format!("{minutes:02}:{seconds:02}.{:02}", millis / 10)
}
