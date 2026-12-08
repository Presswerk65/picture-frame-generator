//! Graphical user interface with parameters, 3D preview and export.

use crate::design::{self, Design};
use crate::export;
use crate::mesh::Mesh;
use crate::params::*;
use crate::slicer::{self, Slicer};
use crate::theme::{self, CONTROL_H, R_CARD, R_CONTROL, R_PANEL, SP_L, SP_M, SP_S, SP_XS};
use crate::tr;
use crate::widgets::{self, Tone, icons, mm, row, row_caption};
use egui_phosphor::regular as ph;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, Vec2, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1300.0, 850.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Picture Frame Generator"),
        ..Default::default()
    };
    eframe::run_native(
        "Picture Frame Generator",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::default().restore(cc.storage)))
        }),
    )
}

struct Job {
    params: Params,
    rx: Receiver<(Result<Design, String>, f64)>,
    started: Instant,
}

/// Short feedback message shown in the corner for a few seconds.
struct Toast {
    text: String,
    tone: Tone,
    since: Instant,
}

/// Swatch thumbnails of all texture patterns for the texture picker. They
/// depend on rotation, inversion and the image only (a swatch always shows
/// three pattern repeats), so they are made once and kept.
#[derive(Default)]
struct Thumbs {
    key: String,
    tex: Vec<(Texture, Option<TextureHandle>)>,
}

impl Thumbs {
    fn get(&mut self, ctx: &egui::Context, p: &Params, t: Texture) -> Option<TextureHandle> {
        let key = format!("{}|{}|{}", p.texture_rotation, p.texture_invert, p.texture_image);
        if key != self.key {
            self.key = key;
            self.tex.clear();
        }
        if let Some((_, h)) = self.tex.iter().find(|(x, _)| *x == t) {
            return h.clone();
        }
        let n = 96;
        let q = Params { texture: t, ..p.clone() };
        let h = crate::texture::swatch(&q, n).map(|px| {
            let img = egui::ColorImage::from_gray([n, n], &px);
            ctx.load_texture(format!("thumb_{t:?}"), img, egui::TextureOptions::LINEAR)
        });
        self.tex.push((t, h.clone()));
        h
    }
}

struct App {
    p: Params,
    result: Option<Result<Design, String>>,
    result_params: Option<Params>,
    job: Option<Job>,
    gen_ms: f64,
    selected: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    show_assembly: bool,
    preview_tex: Option<egui::TextureHandle>,
    /// what the preview image shows, its supersampling and since when
    view_cache: Option<(ViewKey, u32, Instant)>,
    /// counts the designs received (part of the preview cache key)
    design_gen: u64,
    /// pattern swatch of the front texture (key of the parameters, texture)
    swatch: Option<(String, Option<egui::TextureHandle>)>,
    thumbs: Thumbs,
    output_dir: String,
    /// slicers found on this computer and the one the files are opened in
    slicers: Vec<Slicer>,
    slicer: Option<Slicer>,
    /// last status message (also shown as toast)
    status: String,
    toast: Option<Toast>,
    /// file of the current configuration (None: not saved yet)
    config_path: Option<PathBuf>,
    /// configuration as last saved/opened, to detect unsaved changes
    saved: Params,
    title: String,
    /// undo/redo of the settings: earlier states, undone states and the
    /// state last recorded (changes are recorded when a drag or text edit ends)
    undo: Vec<Params>,
    redo: Vec<Params>,
    committed: Params,
    history_focus: Option<egui::Id>,
    /// recently opened or saved configurations (newest first)
    recent: Vec<PathBuf>,
}

/// User interface state kept between runs (window size, theme and folded
/// sections are kept by eframe/egui themselves).
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Persisted {
    params: Option<Params>,
    saved: Option<Params>,
    config_path: Option<PathBuf>,
    output_dir: Option<String>,
    /// name and command of the selected slicer
    slicer: Option<(String, Vec<String>)>,
    recent: Vec<PathBuf>,
}

const PERSIST_KEY: &str = "picture_frame_generator";
const MAX_UNDO: usize = 200;
const MAX_RECENT: usize = 5;

impl Default for App {
    fn default() -> Self {
        let output_dir = std::env::home_dir()
            .map(|h| h.join("picture_frame_stl").to_string_lossy().into_owned())
            .unwrap_or_else(|| "picture_frame_stl".into());
        let p = Params {
            language: Language::from_system(),
            ..Params::default()
        };
        let slicers = slicer::detect();
        App {
            saved: p.clone(),
            p,
            config_path: None,
            title: String::new(),
            result: None,
            result_params: None,
            job: None,
            gen_ms: 0.0,
            selected: 0,
            yaw: VIEW_DEFAULT.0,
            pitch: VIEW_DEFAULT.1,
            zoom: VIEW_DEFAULT.2,
            show_assembly: false,
            preview_tex: None,
            view_cache: None,
            design_gen: 0,
            swatch: None,
            thumbs: Thumbs::default(),
            output_dir,
            slicer: slicers.first().cloned(),
            slicers,
            status: String::new(),
            toast: None,
            undo: Vec::new(),
            redo: Vec::new(),
            committed: Params::default(),
            history_focus: None,
            recent: Vec::new(),
        }
        .with_committed()
    }
}

impl App {
    fn with_committed(mut self) -> Self {
        self.committed = self.p.clone();
        self
    }

    /// Restore the state of the last run.
    fn restore(mut self, storage: Option<&dyn eframe::Storage>) -> Self {
        let Some(st) = storage
            .and_then(|s| s.get_string(PERSIST_KEY))
            .and_then(|s| serde_json::from_str::<Persisted>(&s).ok())
        else {
            return self;
        };
        if let Some(p) = st.params {
            self.p = p;
            self.saved = st.saved.unwrap_or_else(|| self.p.clone());
            self.config_path = st.config_path;
        }
        if let Some(d) = st.output_dir {
            self.output_dir = d;
        }
        if let Some((name, command)) = st.slicer
            && !command.is_empty()
        {
            let s = Slicer { name, command };
            if !self.slicers.contains(&s) {
                self.slicers.push(s.clone());
            }
            self.slicer = Some(s);
        }
        self.recent = st.recent;
        self.with_committed()
    }

    fn persisted(&self) -> Persisted {
        Persisted {
            params: Some(self.p.clone()),
            saved: Some(self.saved.clone()),
            config_path: self.config_path.clone(),
            output_dir: Some(self.output_dir.clone()),
            slicer: self.slicer.as_ref().map(|s| (s.name.clone(), s.command.clone())),
            recent: self.recent.clone(),
        }
    }

    fn add_recent(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    /// The settings differ from the last recorded state (the language does not count).
    fn pending_change(&self) -> bool {
        let mut cur = self.p.clone();
        cur.language = self.committed.language;
        cur != self.committed
    }

    /// Record a change for undo, unless the user is still dragging or typing
    /// (`busy`), so that a drag or an edited number is one step.
    fn record_history(&mut self, busy: bool) {
        if busy || !self.pending_change() {
            return;
        }
        let cur = self.p.clone();
        self.undo.push(std::mem::replace(&mut self.committed, cur));
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn undo(&mut self) {
        self.record_history(false);
        if let Some(prev) = self.undo.pop() {
            let l = self.p.language;
            self.redo.push(std::mem::replace(&mut self.committed, prev.clone()));
            self.p = Params { language: l, ..prev };
        }
    }

    fn redo(&mut self) {
        self.record_history(false);
        if let Some(next) = self.redo.pop() {
            let l = self.p.language;
            self.undo.push(std::mem::replace(&mut self.committed, next.clone()));
            self.p = Params { language: l, ..next };
        }
    }
}

/// Initial camera of the 3D preview: yaw, pitch, zoom
const VIEW_DEFAULT: (f32, f32, f32) = (0.5, 0.9, 1.0);

/// Menu commands
#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    New,
    Open,
    Save,
    SaveAs,
    ChooseFolder,
    Export,
    OpenInSlicer,
    ChooseSlicer,
    Undo,
    Redo,
    Quit,
}

impl App {
    /// Unsaved changes? (the language is a user interface setting, not part of the design)
    fn dirty(&self) -> bool {
        let mut a = self.p.clone();
        a.language = self.saved.language;
        a != self.saved
    }

    /// Status message, also shown as a toast.
    fn notify(&mut self, tone: Tone, text: String) {
        self.toast = Some(Toast { text: text.clone(), tone, since: Instant::now() });
        self.status = text;
    }

    fn file_dialog(&self) -> rfd::FileDialog {
        let l = self.p.language;
        let mut d = rfd::FileDialog::new().add_filter(
            tr!(l, "Frame configuration", "Rahmen-Konfiguration"),
            &["json"],
        );
        if let Some(dir) = self.config_path.as_ref().and_then(|p| p.parent()) {
            d = d.set_directory(dir);
        } else if let Some(h) = std::env::home_dir() {
            d = d.set_directory(h);
        }
        d
    }

    fn run(&mut self, cmd: Cmd, ctx: &egui::Context) {
        let l = self.p.language;
        match cmd {
            Cmd::New => {
                self.p = Params {
                    language: l,
                    ..Params::default()
                };
                self.saved = self.p.clone();
                self.config_path = None;
                self.notify(Tone::Info, tr!(l, "New configuration.", "Neue Konfiguration.").into());
            }
            Cmd::Open => {
                if let Some(path) = self.file_dialog().set_title(tr!(l, "Open configuration", "Konfiguration öffnen")).pick_file() {
                    self.open(&path);
                }
            }
            Cmd::Save => match self.config_path.clone() {
                Some(path) => self.save(&path),
                None => self.run(Cmd::SaveAs, ctx),
            },
            Cmd::SaveAs => {
                let name = self
                    .config_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| {
                        format!("frame_{:.0}x{:.0}.json", self.p.picture_width, self.p.picture_height)
                    });
                if let Some(mut path) = self
                    .file_dialog()
                    .set_title(tr!(l, "Save configuration", "Konfiguration speichern"))
                    .set_file_name(name)
                    .save_file()
                {
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    self.save(&path);
                }
            }
            Cmd::ChooseFolder => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title(tr!(l, "Output folder for the STL files", "Zielordner für die STL-Dateien"))
                    .set_directory(&self.output_dir)
                    .pick_folder()
                {
                    self.output_dir = dir.to_string_lossy().into_owned();
                }
            }
            Cmd::Export => {
                self.export();
            }
            Cmd::OpenInSlicer => self.open_in_slicer(),
            Cmd::ChooseSlicer => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title(tr!(l, "Choose slicer program", "Slicer-Programm wählen"))
                    .pick_file()
                {
                    let s = Slicer::custom(&path);
                    if !self.slicers.contains(&s) {
                        self.slicers.push(s.clone());
                    }
                    self.slicer = Some(s);
                }
            }
            Cmd::Undo => self.undo(),
            Cmd::Redo => self.redo(),
            Cmd::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    fn open(&mut self, path: &Path) {
        let l = self.p.language;
        let res = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Params>(&s).map_err(|e| e.to_string()));
        let name = path.display();
        match res {
            Ok(mut p) => {
                p.language = l; // keep the user interface language
                self.p = p;
                self.saved = self.p.clone();
                self.config_path = Some(path.to_path_buf());
                self.add_recent(path);
                self.selected = 0;
                self.notify(Tone::Info, tr!(l, format!("Opened {name}."), format!("{name} geöffnet.")));
            }
            Err(e) => self.notify(
                Tone::Error,
                tr!(
                    l,
                    format!("Could not open {name}: {e}"),
                    format!("{name} konnte nicht geöffnet werden: {e}")
                ),
            ),
        }
    }

    fn save(&mut self, path: &Path) {
        let l = self.p.language;
        let name = path.display();
        let res = serde_json::to_string_pretty(&self.p)
            .map_err(std::io::Error::other)
            .and_then(|s| std::fs::write(path, s));
        match res {
            Ok(()) => {
                self.saved = self.p.clone();
                self.config_path = Some(path.to_path_buf());
                self.add_recent(path);
                self.notify(Tone::Success, tr!(l, format!("Saved to {name}."), format!("Gespeichert unter {name}.")));
            }
            Err(e) => self.notify(
                Tone::Error,
                tr!(
                    l,
                    format!("Could not save {name}: {e}"),
                    format!("{name} konnte nicht gespeichert werden: {e}")
                ),
            ),
        }
    }

    fn export_ready(&self) -> bool {
        matches!(self.result, Some(Ok(_))) && self.result_params.as_ref() == Some(&self.p)
    }

    /// Write all files to the output folder; returns the files written.
    fn export(&mut self) -> Option<Vec<PathBuf>> {
        let l = self.p.language;
        if !self.export_ready() {
            return None;
        }
        let Some(Ok(d)) = &self.result else { return None };
        match export::export(d, &self.p, Path::new(&self.output_dir)) {
            Ok(f) => {
                let (n, dir) = (f.len(), &self.output_dir);
                let msg = tr!(
                    l,
                    format!("{n} files written to {dir}."),
                    format!("{n} Dateien nach {dir} geschrieben.")
                );
                self.notify(Tone::Success, msg);
                Some(f)
            }
            Err(e) => {
                let dir = &self.output_dir;
                let msg = tr!(
                    l,
                    format!("Export to {dir} failed: {e}"),
                    format!("Export nach {dir} fehlgeschlagen: {e}")
                );
                self.notify(Tone::Error, msg);
                None
            }
        }
    }

    /// Export, then open the STL files in the selected slicer.
    fn open_in_slicer(&mut self) {
        let l = self.p.language;
        let Some(s) = self.slicer.clone() else {
            self.notify(
                Tone::Error,
                tr!(
                    l,
                    "No slicer found – choose the slicer program first.",
                    "Kein Slicer gefunden – bitte zuerst das Slicer-Programm wählen."
                )
                .into(),
            );
            return;
        };
        let Some(files) = self.export() else { return };
        let stls: Vec<PathBuf> = files
            .into_iter()
            .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("stl")))
            .collect();
        let (n, name) = (stls.len(), &s.name);
        match s.open(&stls) {
            Ok(()) => self.notify(
                Tone::Success,
                tr!(
                    l,
                    format!("{n} STL files exported and opened in {name}."),
                    format!("{n} STL-Dateien exportiert und in {name} geöffnet.")
                ),
            ),
            Err(e) => self.notify(
                Tone::Error,
                tr!(
                    l,
                    format!("Files exported, but {name} could not be started: {e}"),
                    format!("Dateien exportiert, aber {name} konnte nicht gestartet werden: {e}")
                ),
            ),
        }
    }

    fn menu_bar(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let l = self.p.language;
        let sc_new = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
        let sc_open = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        let sc_save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        let sc_save_as = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
        let sc_export = KeyboardShortcut::new(Modifiers::COMMAND, Key::E);
        let sc_quit = KeyboardShortcut::new(Modifiers::COMMAND, Key::Q);
        let sc_slicer = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::E);
        let sc_undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        let sc_redo = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        let sc_redo2 = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);

        // undo/redo of the settings, unless a text field is being edited (it has its own undo)
        let text_editing = ctx.wants_keyboard_input();
        // keyboard shortcuts (the more specific one first)
        let mut cmd = ctx.input_mut(|i| {
            let history: &[(KeyboardShortcut, Cmd)] = if text_editing {
                &[]
            } else {
                &[(sc_redo, Cmd::Redo), (sc_undo, Cmd::Undo), (sc_redo2, Cmd::Redo)]
            };
            history
                .iter()
                .copied()
                .chain([
                (sc_save_as, Cmd::SaveAs),
                (sc_save, Cmd::Save),
                (sc_slicer, Cmd::OpenInSlicer),
                (sc_new, Cmd::New),
                (sc_open, Cmd::Open),
                (sc_export, Cmd::Export),
                (sc_quit, Cmd::Quit),
            ])
            .find(|(sc, _)| i.consume_shortcut(sc))
            .map(|(_, c)| c)
        });

        let ready = self.export_ready();
        let (mut open_recent, mut clear_recent) = (None, false);
        let pal = theme::palette(ctx);
        let frame = egui::Frame::new()
            .fill(pal.bg)
            .inner_margin(Margin { left: 8, right: 8, top: 3, bottom: 3 });
        egui::TopBottomPanel::top("menu").frame(frame).show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(tr!(l, "File", "Datei"), |ui| {
                    let item = |ui: &mut egui::Ui, text: &str, sc: &KeyboardShortcut, c: Cmd, enabled: bool| {
                        let b = egui::Button::new(text).shortcut_text(ui.ctx().format_shortcut(sc));
                        ui.add_enabled(enabled, b).clicked().then_some(c)
                    };
                    let mut picked = None;
                    picked = picked.or(item(ui, tr!(l, "New", "Neu"), &sc_new, Cmd::New, true));
                    picked = picked.or(item(ui, tr!(l, "Open…", "Öffnen…"), &sc_open, Cmd::Open, true));
                    ui.add_enabled_ui(!self.recent.is_empty(), |ui| {
                        ui.menu_button(tr!(l, "Open recent", "Zuletzt geöffnet"), |ui| {
                            for path in &self.recent {
                                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                                    open_recent = Some(path.clone());
                                }
                            }
                            ui.separator();
                            if ui.button(tr!(l, "Clear list", "Liste leeren")).clicked() {
                                clear_recent = true;
                            }
                        });
                    });
                    ui.separator();
                    picked = picked.or(item(ui, tr!(l, "Save", "Speichern"), &sc_save, Cmd::Save, true));
                    picked = picked.or(item(ui, tr!(l, "Save as…", "Speichern unter…"), &sc_save_as, Cmd::SaveAs, true));
                    ui.separator();
                    if ui.button(tr!(l, "Choose output folder…", "Zielordner wählen…")).clicked() {
                        picked = Some(Cmd::ChooseFolder);
                    }
                    picked = picked.or(item(ui, tr!(l, "Export STL files", "STL-Dateien exportieren"), &sc_export, Cmd::Export, ready));
                    picked = picked.or(item(ui, tr!(l, "Open in slicer", "Im Slicer öffnen"), &sc_slicer, Cmd::OpenInSlicer, ready));
                    if ui.button(tr!(l, "Choose slicer program…", "Slicer-Programm wählen…")).clicked() {
                        picked = Some(Cmd::ChooseSlicer);
                    }
                    ui.separator();
                    picked = picked.or(item(ui, tr!(l, "Quit", "Beenden"), &sc_quit, Cmd::Quit, true));
                    if picked.is_some() {
                        cmd = picked;
                    }
                });
                ui.menu_button(tr!(l, "Edit", "Bearbeiten"), |ui| {
                    let item = |ui: &mut egui::Ui, text: &str, sc: &KeyboardShortcut, c: Cmd, enabled: bool| {
                        let b = egui::Button::new(text).shortcut_text(ui.ctx().format_shortcut(sc));
                        ui.add_enabled(enabled, b).clicked().then_some(c)
                    };
                    let can_undo = !self.undo.is_empty() || self.pending_change();
                    let picked = item(ui, tr!(l, "Undo", "Rückgängig"), &sc_undo, Cmd::Undo, can_undo)
                        .or(item(ui, tr!(l, "Redo", "Wiederherstellen"), &sc_redo, Cmd::Redo, !self.redo.is_empty()));
                    if picked.is_some() {
                        cmd = picked;
                    }
                });

                // unobtrusive settings on the right: theme and language
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pref = ui.ctx().options(|o| o.theme_preference);
                    let theme_icon = match pref {
                        egui::ThemePreference::Dark => ph::MOON,
                        egui::ThemePreference::Light => ph::SUN,
                        egui::ThemePreference::System => ph::CIRCLE_HALF,
                    };
                    ui.menu_button(RichText::new(theme_icon).color(pal.muted), |ui| {
                        for (p, text) in [
                            (egui::ThemePreference::System, tr!(l, "Follow system", "Wie System")),
                            (egui::ThemePreference::Light, tr!(l, "Light", "Hell")),
                            (egui::ThemePreference::Dark, tr!(l, "Dark", "Dunkel")),
                        ] {
                            if ui.selectable_label(pref == p, text).clicked() {
                                ui.ctx().set_theme(p);
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr!(l, "Appearance", "Darstellung"));
                    ui.menu_button(RichText::new(format!("{}  {}", ph::GLOBE, l.name())).color(pal.muted), |ui| {
                        for lang in Language::ALL {
                            ui.selectable_value(&mut self.p.language, lang, lang.name());
                        }
                    })
                    .response
                    .on_hover_text(tr!(l, "Language", "Sprache"));
                });
            });
        });
        if let Some(c) = cmd {
            self.run(c, ctx);
        }
        if let Some(path) = open_recent {
            self.open(&path);
        }
        if clear_recent {
            self.recent.clear();
        }

        // window title: file name and unsaved marker
        let name = self
            .config_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr!(l, "Untitled", "Unbenannt").into());
        let title = format!(
            "{}{name} – Picture Frame Generator",
            if self.dirty() { "● " } else { "" }
        );
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// Display name of a printer preset in the selected language.
fn printer_label(name: &'static str, l: Language) -> &'static str {
    if name.starts_with("Generic") {
        tr!(l, "Generic 220 x 220", "Generisch 220 x 220")
    } else {
        name
    }
}

/// Section with header, reset button (if it differs from the defaults) and body.
fn section(ui: &mut egui::Ui, p: &mut Params, sec: Section, title: &str, body: impl FnOnce(&mut egui::Ui, &mut Params)) {
    let l = p.language;
    let modified = {
        let mut d = p.clone();
        d.reset_section(sec);
        d != *p
    };
    let tip = tr!(
        l,
        "Reset the settings of this section to the defaults",
        "Einstellungen dieses Bereichs auf die Standardwerte zurücksetzen"
    );
    let reset = widgets::section(ui, &format!("{sec:?}"), title, modified, tip, |ui| body(ui, p));
    if reset {
        p.reset_section(sec);
    }
}

/// Length in mm without a needless ".0".
fn fmt_mm(x: f64) -> String {
    if (x - x.round()).abs() < 0.05 { format!("{x:.0}") } else { format!("{x:.1}") }
}

/// Paints a texture swatch (tinted like the wood of the preview) or a placeholder.
fn paint_swatch(ui: &egui::Ui, rect: Rect, tex: Option<&TextureHandle>, t: Texture, radius: u8) {
    let pal = theme::palette(ui.ctx());
    let [r, g, b] = design::WOOD_A;
    let wood = Color32::from_rgb(r, g, b);
    match tex {
        Some(h) => egui::Image::new(h).corner_radius(radius).tint(wood).paint_at(ui, rect),
        None if t == Texture::None => {
            // smooth surface: the flat shade of a swatch
            ui.painter().rect_filled(rect, radius, theme::mix(Color32::BLACK, wood, 190.0 / 255.0));
        }
        None => {
            // own image not chosen (or not readable)
            ui.painter().rect(rect, radius, pal.field, Stroke::new(1.0_f32, pal.stroke_strong), StrokeKind::Inside);
            let s = (rect.height() * 0.4).min(22.0);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ph::IMAGE, FontId::proportional(s), pal.muted);
        }
    }
}

/// Drop-down with swatch thumbnails for the front texture.
fn texture_picker(ui: &mut egui::Ui, p: &mut Params, thumbs: &mut Thumbs) {
    let l = p.language;
    let pal = theme::palette(ui.ctx());
    let ctx = ui.ctx().clone();
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::click());
    let popup_id = egui::Popup::default_response_id(&resp);
    let open = egui::Popup::is_id_open(&ctx, popup_id);
    let (fill, stroke) = if open || resp.has_focus() {
        (pal.field, Stroke::new(1.5_f32, pal.accent_fg))
    } else if resp.hovered() {
        (pal.field_hover, Stroke::new(1.0_f32, pal.stroke_strong))
    } else {
        (pal.field, Stroke::new(1.0_f32, pal.stroke))
    };
    ui.painter().rect(rect, R_CONTROL, fill, stroke, StrokeKind::Inside);
    let thumb_rect = Rect::from_min_size(rect.left_top() + vec2(5.0, 5.0), Vec2::splat(26.0));
    let current = thumbs.get(&ctx, p, p.texture);
    paint_swatch(ui, thumb_rect, current.as_ref(), p.texture, 3);
    ui.painter().text(
        pos2(thumb_rect.right() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        p.texture.name(l),
        FontId::proportional(theme::TEXT_BODY),
        pal.text,
    );
    widgets::chevron_down(ui.painter(), rect.right_center() - vec2(14.0, 0.0), pal.muted);
    let resp = resp.on_hover_text(tr!(
        l,
        "Pattern pressed into the front (displacement map). The front lies on the \
         print bed, so the texture only goes into the surface.",
        "Muster, das in die Vorderseite eingeprägt wird (Displacement-Map). Die \
         Vorderseite liegt auf dem Druckbett, deshalb geht die Textur nur nach innen."
    ));

    let mut picked = None;
    egui::Popup::from_toggle_button_response(&resp)
        .width(w.max(344.0))
        .gap(4.0)
        .frame(widgets::card_frame(&ctx))
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let (tw, sw) = (82.0, 64.0);
            egui::Grid::new("texture_grid").spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, t) in Texture::ALL.into_iter().enumerate() {
                    let (r, tr_) = ui.allocate_exact_size(vec2(tw, sw + 26.0), Sense::click());
                    let sel = p.texture == t;
                    if tr_.hovered() || sel {
                        let bg = if sel { pal.accent_tint } else { pal.raised_hover };
                        ui.painter().rect_filled(r, R_CARD, bg);
                    }
                    let sr = Rect::from_min_size(r.left_top() + vec2((tw - sw) / 2.0, 4.0), Vec2::splat(sw));
                    let h = thumbs.get(&ctx, p, t);
                    paint_swatch(ui, sr, h.as_ref(), t, R_CONTROL);
                    if sel {
                        ui.painter().rect_stroke(sr, R_CONTROL, Stroke::new(2.0_f32, pal.accent_fg), StrokeKind::Outside);
                    }
                    let name = t.name(l);
                    let short = name.split(" (").next().unwrap_or(name).trim_end_matches('…');
                    // one line; long (German) names get a slightly smaller font
                    let color = if sel { pal.accent_fg } else { pal.text };
                    let layout = |size: f32| {
                        ui.painter().layout_no_wrap(short.to_string(), FontId::proportional(size), color)
                    };
                    let mut galley = layout(theme::TEXT_SMALL);
                    if galley.size().x > tw - 6.0 {
                        galley = layout((theme::TEXT_SMALL * (tw - 6.0) / galley.size().x).max(9.0));
                    }
                    let gp = pos2(r.center().x - galley.size().x / 2.0, sr.bottom() + 4.0);
                    ui.painter().galley(gp, galley, pal.text);
                    widgets::focus_ring(ui, &tr_, R_CARD);
                    tr_.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, sel, name));
                    if tr_.on_hover_text(name).clicked() {
                        picked = Some(t);
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
        });
    if let Some(t) = picked {
        if t == Texture::Image && p.texture_image.is_empty() {
            // choose the image right away; keep the old pattern if cancelled
            if let Some(f) = rfd::FileDialog::new()
                .add_filter(tr!(l, "Images", "Bilder"), &["png", "jpg", "jpeg"])
                .pick_file()
            {
                p.texture_image = f.to_string_lossy().into_owned();
                p.texture = t;
            }
        } else {
            p.texture = t;
        }
    }
}

impl App {
    fn parameter_ui(&mut self, ui: &mut egui::Ui) {
        let l = self.p.language;
        let mut swatch = self.swatch.take();
        let mut thumbs = std::mem::take(&mut self.thumbs);
        let p = &mut self.p;

        section(ui, p, Section::Picture, tr!(l, "Picture", "Bild"), |ui, p| {
            row(ui, tr!(l, "Format", "Format"), "", |ui| {
                let w = ui.available_width() - CONTROL_H - ui.spacing().item_spacing.x;
                egui::ComboBox::from_id_salt("format")
                    .icon(widgets::combo_icon)
                    .width(w)
                    .selected_text(
                        FORMATS
                            .iter()
                            .find(|f| {
                                (f.1 == p.picture_width && f.2 == p.picture_height)
                                    || (f.2 == p.picture_width && f.1 == p.picture_height)
                            })
                            .map(|f| f.0)
                            .unwrap_or(tr!(l, "Custom", "Benutzerdefiniert")),
                    )
                    .show_ui(ui, |ui| {
                        for f in FORMATS {
                            let sel = (f.1 == p.picture_width && f.2 == p.picture_height)
                                || (f.2 == p.picture_width && f.1 == p.picture_height);
                            if ui.selectable_label(sel, f.0).clicked() {
                                let landscape = p.picture_width > p.picture_height;
                                if landscape {
                                    p.picture_width = f.2;
                                    p.picture_height = f.1;
                                } else {
                                    p.picture_width = f.1;
                                    p.picture_height = f.2;
                                }
                            }
                        }
                    });
                if widgets::icon_button(ui, ph::ARROWS_LEFT_RIGHT, tr!(l, "Swap portrait/landscape", "Hoch-/Querformat tauschen"), true).clicked() {
                    std::mem::swap(&mut p.picture_width, &mut p.picture_height);
                }
            });
            mm(ui, tr!(l, "Width", "Breite"), &mut p.picture_width, 30.0..=1000.0, tr!(l, "Picture width (horizontal, as hung)", "Bildbreite (horizontal, wie aufgehängt)"));
            mm(ui, tr!(l, "Height", "Höhe"), &mut p.picture_height, 30.0..=1000.0, tr!(l, "Picture height (vertical, as hung)", "Bildhöhe (vertikal, wie aufgehängt)"));
            mm(ui, tr!(l, "Picture thickness", "Bilddicke"), &mut p.picture_thickness, 0.0..=10.0, tr!(l, "Thickness of the photo/paper (incl. mat, if any)", "Dicke von Foto/Papier (evtl. inkl. Passepartout)"));
            let glass_tip = tr!(
                l,
                "Glass or acrylic pane in front of the picture (makes the rebate deeper)",
                "Glas- oder Acrylglasscheibe vor dem Bild (macht die Falz tiefer)"
            );
            row(ui, tr!(l, "Glass/acrylic", "Glas/Acryl"), glass_tip, |ui| {
                ui.checkbox(&mut p.with_glass, "").on_hover_text(glass_tip);
                if p.with_glass {
                    widgets::num(ui, &mut p.glass_thickness, 0.0..=6.0, " mm", 0.1, tr!(l, "Thickness of the glass or acrylic pane", "Dicke der Glas- oder Acrylglasscheibe"));
                }
            });
            mm(ui, tr!(l, "Clearance", "Spiel ums Bild"), &mut p.picture_clearance, 0.0..=3.0, tr!(l, "Gap between picture edge and rebate (per side)", "Luft zwischen Bildkante und Falz (pro Seite)"));
        });

        widgets::divider(ui);
        section(ui, p, Section::Frame, tr!(l, "Frame", "Rahmen"), |ui, p| {
            let shapes: Vec<_> = FrameShape::ALL.iter().map(|&s| (s, icons::shape(s))).collect();
            let opts: Vec<(FrameShape, &str, widgets::Icon)> =
                shapes.iter().map(|(s, f)| (*s, s.name(l), f as widgets::Icon)).collect();
            row_caption(ui, tr!(l, "Shape", "Form"), Some(p.shape.name(l)), "", |ui| {
                widgets::tiles(ui, &mut p.shape, &opts);
            });
            if p.shape == FrameShape::Rounded {
                mm(ui, tr!(l, "Corner radius", "Eckradius"), &mut p.corner_radius, 1.0..=200.0, tr!(l, "Radius of the outer corners", "Radius der äusseren Ecken"));
            }
            let profiles: Vec<_> = Profile::ALL.iter().map(|&s| (s, icons::profile(s))).collect();
            let opts: Vec<(Profile, &str, widgets::Icon)> =
                profiles.iter().map(|(s, f)| (*s, s.name(l), f as widgets::Icon)).collect();
            let profile_tip = tr!(l, "Profile of the front outer edge", "Profil der vorderen Aussenkante");
            row_caption(ui, tr!(l, "Edge profile", "Kantenprofil"), Some(p.profile.name(l)), profile_tip, |ui| {
                widgets::tiles(ui, &mut p.profile, &opts);
            });
            if p.profile != Profile::Flat {
                mm(ui, tr!(l, "Profile size", "Profilgrösse"), &mut p.profile_size, 0.5..=15.0, tr!(l, "Size of the chamfer or rounding on the front outer edge", "Grösse der Fase bzw. Rundung an der vorderen Aussenkante"));
            }
            mm(ui, tr!(l, "Frame width", "Rahmenbreite"), &mut p.frame_width, 10.0..=120.0, tr!(l, "Visible width from the window edge to the outer edge", "Sichtbare Breite von der Fensterkante bis zur Aussenkante"));
            mm(ui, tr!(l, "Picture overlap", "Bildüberdeckung"), &mut p.overlap, 1.5..=40.0, tr!(l, "How far the frame covers the picture at the front", "Wie weit der Rahmen vorne über das Bild greift"));
            mm(ui, tr!(l, "Front wall", "Vorderwand"), &mut p.front_wall, 1.2..=10.0, tr!(l, "Material thickness in front of the glass/picture", "Materialstärke vor dem Glas/Bild"));
            mm(ui, tr!(l, "Inner chamfer", "Innenfase"), &mut p.inner_chamfer, 0.0..=5.0, tr!(l, "45° chamfer on the window edge, 0 = none", "45°-Fase an der Fensterkante, 0 = keine"));
            mm(ui, tr!(l, "Back panel", "Rückwand"), &mut p.back_panel_thickness, 1.2..=6.0, tr!(l, "Thickness of the printed back panel", "Dicke der gedruckten Rückwand"));
        });

        widgets::divider(ui);
        section(ui, p, Section::Texture, tr!(l, "Front texture", "Textur (Vorderseite)"), |ui, p| {
            row(ui, tr!(l, "Pattern", "Muster"), "", |ui| texture_picker(ui, p, &mut thumbs));
            if p.texture == Texture::None {
                return;
            }
            if p.texture == Texture::Image {
                row(ui, tr!(l, "Image", "Bild"), "", |ui| {
                    let w = ui.available_width() - CONTROL_H - ui.spacing().item_spacing.x;
                    ui.add(egui::TextEdit::singleline(&mut p.texture_image).desired_width(w))
                        .on_hover_text(tr!(
                            l,
                            "PNG or JPEG, grey scale: dark = deep, white = surface. Tiled.",
                            "PNG oder JPEG, Graustufen: dunkel = tief, weiss = Oberfläche. Wird gekachelt."
                        ));
                    if widgets::icon_button(ui, ph::FOLDER_OPEN, tr!(l, "Choose image…", "Bild wählen…"), true).clicked()
                        && let Some(f) = rfd::FileDialog::new()
                            .add_filter(tr!(l, "Images", "Bilder"), &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        p.texture_image = f.to_string_lossy().into_owned();
                    }
                });
            }
            // larger live preview of the pattern with the current settings
            let key = format!(
                "{:?}|{}|{}|{}|{}",
                p.texture, p.texture_scale, p.texture_rotation, p.texture_invert, p.texture_image
            );
            if swatch.as_ref().map(|s| &s.0) != Some(&key) {
                let n = 128;
                let tex = crate::texture::swatch(p, n).map(|px| {
                    let img = egui::ColorImage::from_gray([n, n], &px);
                    ui.ctx().load_texture("swatch", img, egui::TextureOptions::LINEAR)
                });
                swatch = Some((key, tex));
            }
            let preview_tip = tr!(
                l,
                "Three pattern repeats with the current size, rotation and inversion",
                "Drei Musterwiederholungen mit aktueller Grösse, Drehung und Invertierung"
            );
            row(ui, tr!(l, "Preview", "Vorschau"), preview_tip, |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(104.0), Sense::hover());
                paint_swatch(ui, r, swatch.as_ref().and_then(|s| s.1.as_ref()), p.texture, R_CARD);
                resp.on_hover_text(preview_tip);
            });
            mm(ui, tr!(l, "Depth", "Tiefe"), &mut p.texture_depth, 0.1..=2.0, tr!(l, "How deep the texture is pressed into the front", "Wie tief die Textur in die Vorderseite eingeprägt wird"));
            mm(ui, tr!(l, "Size", "Grösse"), &mut p.texture_scale, 0.5..=200.0, tr!(l, "Size of one pattern repeat (image: width of the image)", "Grösse einer Musterwiederholung (Bild: Breite des Bildes)"));
            let rot_tip = tr!(l, "Rotation of the pattern", "Drehung des Musters");
            row(ui, tr!(l, "Rotation", "Drehung"), rot_tip, |ui| {
                widgets::slider_num(ui, &mut p.texture_rotation, -180.0..=180.0, "°", rot_tip);
            });
            mm(ui, tr!(l, "Margin", "Rand"), &mut p.texture_border, 0.0..=10.0, tr!(l, "Smooth margin along the edges (texture fades out)", "Glatter Rand entlang der Kanten (Textur läuft aus)"));
            mm(ui, tr!(l, "Resolution", "Auflösung"), &mut p.texture_resolution, 0.15..=2.0, tr!(l, "Mesh spacing of the texture: smaller = finer, larger files", "Netzabstand der Textur: kleiner = feiner, grössere Dateien"));
            let inv_tip = tr!(l, "Swap deep and flat parts", "Tiefe und flache Stellen vertauschen");
            row(ui, "", "", |ui| {
                ui.checkbox(&mut p.texture_invert, tr!(l, "Invert", "Invertieren")).on_hover_text(inv_tip);
            });
        });

        widgets::divider(ui);
        section(ui, p, Section::Hanging, tr!(l, "Hanging & stand", "Aufhängung & Standfuss"), |ui, p| {
            let hangers: Vec<_> = Hanger::ALL.iter().map(|&s| (s, icons::hanger(s))).collect();
            let opts: Vec<(Hanger, &str, widgets::Icon)> =
                hangers.iter().map(|(s, f)| (*s, s.name(l), f as widgets::Icon)).collect();
            row_caption(ui, tr!(l, "Hanger", "Aufhängung"), Some(p.hanger.name(l)), "", |ui| {
                widgets::tiles(ui, &mut p.hanger, &opts);
            });
            if p.hanger != Hanger::None {
                let rails_tip = tr!(
                    l,
                    "Rails with a hanger: on the short side the frame hangs in portrait, \
                     on the long side in landscape; with both it can be hung either way",
                    "Leisten mit Aufhängung: an der Querseite hängt der Rahmen hoch, \
                     an der Längsseite quer; mit beiden lässt er sich wahlweise hoch oder quer aufhängen"
                );
                row(ui, tr!(l, "Rails", "Leisten"), rails_tip, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let (mut short, mut long) = (p.hanger_sides.short(), p.hanger_sides.long());
                        ui.add_space(4.0);
                        ui.checkbox(&mut short, tr!(l, "Short side (portrait)", "Querseite (hoch)")).on_hover_text(rails_tip);
                        ui.checkbox(&mut long, tr!(l, "Long side (landscape)", "Längsseite (quer)")).on_hover_text(rails_tip);
                        // at least one rail stays selected
                        p.hanger_sides = match (short, long) {
                            (true, true) => HangerSides::Both,
                            (true, false) => HangerSides::Short,
                            (false, true) => HangerSides::Long,
                            (false, false) => p.hanger_sides,
                        };
                    });
                });
                let count_tip = tr!(
                    l,
                    "One hanger in the middle or two (more stable, for wide frames). \
                     A rail that is split in the middle always gets two.",
                    "Eine Aufhängung in der Mitte oder zwei (stabiler, für breite Rahmen). \
                     Eine in der Mitte geteilte Leiste erhält immer zwei."
                );
                row(ui, tr!(l, "Number per rail", "Anzahl pro Leiste"), count_tip, |ui| {
                    widgets::segmented(ui, &mut p.hanger_count, &[(1, "1"), (2, "2")]);
                });
            }
            let stands: Vec<_> = Stand::ALL.iter().map(|&s| (s, icons::stand(s))).collect();
            let opts: Vec<(Stand, &str, widgets::Icon)> =
                stands.iter().map(|(s, f)| (*s, s.name(l), f as widgets::Icon)).collect();
            row_caption(ui, tr!(l, "Stand", "Standfuss"), Some(p.stand.name(l)), "", |ui| {
                widgets::tiles(ui, &mut p.stand, &opts);
            });
            if p.stand != Stand::None {
                let tilt_tip = tr!(l, "Tilt of the standing frame", "Neigung des stehenden Rahmens");
                row(ui, tr!(l, "Tilt", "Neigung"), tilt_tip, |ui| {
                    widgets::slider_num(ui, &mut p.tilt, 5.0..=30.0, "°", tilt_tip);
                });
            }
        });

        widgets::divider(ui);
        section(ui, p, Section::Printer, tr!(l, "3D printer", "3D-Drucker"), |ui, p| {
            row(ui, tr!(l, "Printer", "Drucker"), "", |ui| {
                egui::ComboBox::from_id_salt("printer")
                    .icon(widgets::combo_icon)
                    .selected_text({
                        let matches = |f: &&(&str, f64, f64)| f.1 == p.bed_x && f.2 == p.bed_y;
                        PRINTERS
                            .iter()
                            .filter(matches)
                            .find(|f| f.0 == p.printer)
                            .or_else(|| PRINTERS.iter().find(matches))
                            .map(|f| printer_label(f.0, l))
                            .unwrap_or(tr!(l, "Custom", "Benutzerdefiniert"))
                    })
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for f in PRINTERS {
                            let txt = format!("{}  ({:.0} × {:.0})", printer_label(f.0, l), f.1, f.2);
                            let selected = f.0 == p.printer && f.1 == p.bed_x && f.2 == p.bed_y;
                            if ui.selectable_label(selected, txt).clicked() {
                                p.bed_x = f.1;
                                p.bed_y = f.2;
                                p.printer = f.0.to_string();
                            }
                        }
                    });
            });
            mm(ui, tr!(l, "Bed X", "Druckbett X"), &mut p.bed_x, 80.0..=1000.0, tr!(l, "Usable width of the print bed", "Nutzbare Breite des Druckbetts"));
            mm(ui, tr!(l, "Bed Y", "Druckbett Y"), &mut p.bed_y, 80.0..=1000.0, tr!(l, "Usable depth of the print bed", "Nutzbare Tiefe des Druckbetts"));
            let joints: Vec<_> = Joint::ALL.iter().map(|&s| (s, icons::joint(s))).collect();
            let opts: Vec<(Joint, &str, widgets::Icon)> =
                joints.iter().map(|(s, f)| (*s, s.name(l), f as widgets::Icon)).collect();
            let joint_tip = tr!(
                l,
                "How the frame pieces are joined if the frame has to be split",
                "Wie die Rahmenteile verbunden werden, wenn der Rahmen geteilt werden muss"
            );
            row_caption(ui, tr!(l, "Joint type", "Verbindungsart"), Some(p.joint.name(l)), joint_tip, |ui| {
                widgets::tiles(ui, &mut p.joint, &opts);
            });
            let split_tip = tr!(
                l,
                "Split the frame into at least 4 pieces even if it would fit on the bed \
                 (dovetail: one per side centre, mitre joints: 4 bars)",
                "Rahmen auch dann in mindestens 4 Teile teilen, wenn er aufs Druckbett passen würde \
                 (Schwalbenschwanz: in den Seitenmitten, Gehrung: 4 Leisten)"
            );
            row(ui, tr!(l, "Split frame", "Rahmen teilen"), split_tip, |ui| {
                ui.checkbox(&mut p.always_split, tr!(l, "Always (4 pieces)", "Immer (4 Teile)"))
                    .on_hover_text(split_tip);
            });
            mm(ui, tr!(l, "Joint tolerance", "Passungsspiel"), &mut p.tolerance, 0.0..=1.0, tr!(l, "Clearance of the dovetail joints", "Spiel der Schwalbenschwanz-Steckverbindungen"));
        });

        widgets::divider(ui);
        ui.add_space(SP_S);
        let all_default = {
            let d = Params { language: l, ..Params::default() };
            *p == d
        };
        ui.add_enabled_ui(!all_default, |ui| {
            if ui
                .add(egui::Button::new(RichText::new(tr!(l, format!("{}  Reset all settings", ph::ARROW_COUNTER_CLOCKWISE), format!("{}  Alle Einstellungen zurücksetzen", ph::ARROW_COUNTER_CLOCKWISE))).color(theme::palette(ui.ctx()).muted)).frame(false))
                .on_hover_text(tr!(l, "Restore the defaults of all sections", "Standardwerte aller Bereiche wiederherstellen"))
                .clicked()
            {
                *p = Params {
                    language: l,
                    ..Params::default()
                };
            }
        });
        self.swatch = swatch;
        self.thumbs = thumbs;
    }

    fn update_design(&mut self, ctx: &egui::Context) {
        // collect a finished job
        if let Some(job) = &self.job
            && let Ok((res, ms)) = job.rx.try_recv()
        {
            let job = self.job.take().unwrap();
            if let Ok(d) = &res
                && self.selected >= d.parts.len()
            {
                self.selected = 0;
            }
            self.result = Some(res);
            self.design_gen += 1;
            self.result_params = Some(job.params);
            self.gen_ms = ms;
        }
        // start a new job when the parameters have changed
        let up_to_date = self.result_params.as_ref() == Some(&self.p);
        if !up_to_date && self.job.is_none() {
            let params = self.p.clone();
            let (tx, rx) = channel();
            let ctx2 = ctx.clone();
            let pp = params.clone();
            std::thread::spawn(move || {
                let t = Instant::now();
                let r = design::generate(&pp);
                let _ = tx.send((r, t.elapsed().as_secs_f64() * 1000.0));
                ctx2.request_repaint();
            });
            self.job = Some(Job { params, rx, started: Instant::now() });
        }
    }

    /// A design job has been running for a noticeable time.
    fn generating(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.started.elapsed() > Duration::from_millis(180))
    }

    /// Key dimensions, notes and warnings above the preview.
    fn summary_ui(&self, ui: &mut egui::Ui, d: &Design) {
        let l = self.p.language;
        let pal = theme::palette(ui.ctx());
        let s = d.summary;
        let stat = |ui: &mut egui::Ui, label: &str, value: String, big: bool| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(label).small().color(pal.muted));
                let rt = RichText::new(value).color(pal.text);
                ui.label(if big { rt.font(theme::display_font()) } else { rt.size(14.0) });
            });
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(28.0, 8.0);
            stat(ui, tr!(l, "Outer size", "Aussenmass"), format!("{} × {} mm", fmt_mm(s.outer[0]), fmt_mm(s.outer[1])), true);
            ui.with_layout(Layout::left_to_right(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                stat(ui, tr!(l, "Depth", "Tiefe"), format!("{} mm", fmt_mm(s.outer[2])), false);
                stat(ui, tr!(l, "Visible window", "Sichtausschnitt"), format!("{} × {} mm", fmt_mm(s.window[0]), fmt_mm(s.window[1])), false);
                stat(
                    ui,
                    tr!(l, "Rebate", "Falz"),
                    format!("{} × {} × {} mm", fmt_mm(s.rebate[0]), fmt_mm(s.rebate[1]), fmt_mm(s.rebate[2])),
                    false,
                );
                stat(ui, tr!(l, "Parts", "Teile"), d.parts.len().to_string(), false);
            });
        });
        // further notes (the first two lines are the dimensions shown above)
        let notes = d.info.get(2..).unwrap_or_default();
        if !notes.is_empty() {
            ui.add_space(SP_XS);
            // many notes (split frames) or a small window: folded by default to
            // keep room for the preview
            let id = ui.make_persistent_id(("notes", notes.len() > 3));
            let roomy = ui.ctx().content_rect().height() > 720.0;
            let mut state =
                egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, notes.len() <= 3 && roomy);
            let n = notes.len();
            let title = tr!(l, format!("Notes ({n})"), format!("Hinweise ({n})"));
            let galley = ui.painter().layout_no_wrap(title, FontId::proportional(theme::TEXT_BODY), pal.muted);
            let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 20.0), Sense::click());
            let color = if resp.hovered() { pal.text } else { pal.muted };
            widgets::chevron(ui.painter(), pos2(r.left() + 5.0, r.center().y), state.openness(ui.ctx()), color);
            ui.painter().galley(pos2(r.left() + 16.0, r.center().y - galley.size().y / 2.0), galley, color);
            widgets::focus_ring(ui, &resp, R_CONTROL);
            if resp.clicked() {
                state.toggle(ui);
            }
            state.show_body_unindented(ui, |ui| {
                for n in notes {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_space(4.0);
                        ui.label(RichText::new("•").color(pal.faint));
                        ui.add(egui::Label::new(RichText::new(n).color(pal.muted)).wrap());
                    });
                }
            });
        }
        for w in &d.warnings {
            ui.add_space(SP_XS);
            widgets::banner(ui, Tone::Warning, w);
        }
    }

    /// "Generating…" indicator in the top left corner of the viewport (only
    /// for jobs that take a noticeable time).
    fn generating_pill(&self, ui: &mut egui::Ui, rect: Rect) {
        if !self.generating() {
            return;
        }
        let l = self.p.language;
        let pal = theme::palette(ui.ctx());
        let painter = ui.painter();
        let text = tr!(l, "Generating…", "Wird erzeugt…");
        let galley = painter.layout_no_wrap(text.into(), FontId::proportional(theme::TEXT_BODY), pal.text);
        let pr = Rect::from_min_size(rect.left_top() + vec2(SP_M, SP_M), vec2(galley.size().x + 42.0, 28.0));
        painter.rect(pr, R_CARD, pal.bg, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
        painter.galley(pos2(pr.left() + 32.0, pr.center().y - galley.size().y / 2.0), galley, pal.text);
        let sr = Rect::from_center_size(pos2(pr.left() + 16.0, pr.center().y), Vec2::splat(14.0));
        ui.put(sr, egui::Spinner::new().size(14.0).color(pal.accent_fg));
    }

    /// Centred message in the viewport area (loading, error).
    fn empty_state(&self, ui: &mut egui::Ui, err: Option<&str>) {
        let l = self.p.language;
        let pal = theme::palette(ui.ctx());
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect(rect, R_PANEL, pal.surface, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
        let inner = Rect::from_center_size(rect.center(), vec2(rect.width().min(440.0), 160.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Center)), |ui| {
            match err {
                None => {
                    ui.add(egui::Spinner::new().size(28.0).color(pal.accent_fg));
                    ui.add_space(SP_M);
                    ui.label(RichText::new(tr!(l, "Generating preview…", "Vorschau wird erzeugt…")).color(pal.muted));
                }
                Some(e) => {
                    ui.label(RichText::new(ph::WARNING).size(30.0).color(pal.error));
                    ui.add_space(SP_S);
                    ui.label(RichText::new(tr!(l, "This frame cannot be generated", "Dieser Rahmen kann nicht erzeugt werden")).heading().color(pal.text));
                    ui.add_space(SP_XS);
                    ui.add(egui::Label::new(RichText::new(e).color(pal.error)).wrap());
                    ui.add_space(SP_S);
                    ui.label(RichText::new(tr!(l, "Adjust the settings on the left.", "Passen Sie die Einstellungen links an.")).color(pal.muted));
                }
            }
        });
        if err.is_some() {
            self.generating_pill(ui, rect);
        }
        ui.allocate_rect(rect, Sense::hover());
    }

    fn preview(&mut self, ui: &mut egui::Ui, items: &[(&Mesh, [u8; 3])], show_bed: bool) {
        let pal = theme::palette(ui.ctx());
        let size = ui.available_size();
        let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect(rect, R_PANEL, pal.surface, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
        if resp.double_clicked() {
            (self.yaw, self.pitch, self.zoom) = VIEW_DEFAULT;
        }
        if resp.dragged() {
            let d = resp.drag_delta();
            self.yaw -= d.x * 0.01;
            self.pitch = (self.pitch + d.y * 0.01).clamp(-1.55, 1.55);
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 {
                self.zoom = (self.zoom * (1.0 + s * 0.002)).clamp(0.2, 8.0);
            }
        }

        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for (mesh, _) in items {
            let (a, b) = mesh.bbox();
            for i in 0..3 {
                lo[i] = lo[i].min(a[i]);
                hi[i] = hi[i].max(b[i]);
            }
        }
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
        let view = View::new(self.yaw, self.pitch);
        // auto fit: the bounding box seen from the initial camera fills about
        // 75 % of the viewport (independent of the rotation, so the model does
        // not "breathe" while turning); the zoom is relative to that
        let fit = {
            let v0 = View::new(VIEW_DEFAULT.0, VIEW_DEFAULT.1);
            let (mut ex, mut ey) = (1e-3f32, 1e-3f32);
            for i in 0..8 {
                let p = [
                    if i & 1 == 0 { lo[0] } else { hi[0] },
                    if i & 2 == 0 { lo[1] } else { hi[1] },
                    if i & 4 == 0 { lo[2] } else { hi[2] },
                ];
                let q = v0.xf(p, c);
                ex = ex.max(q[0].abs());
                ey = ey.max(q[1].abs());
            }
            (0.75 * rect.width() / (2.0 * ex)).min(0.75 * rect.height() / (2.0 * ey))
        };
        let scale = fit * self.zoom;
        let center = rect.center();
        let to_screen = |v: [f32; 3]| Pos2::new(center.x + v[0] * scale, center.y - v[1] * scale);

        if show_bed {
            self.paint_bed(&painter.with_clip_rect(rect.shrink(1.0)), &view, c, lo[2], &to_screen);
        }

        // software rasteriser, re-run only when something changed; 2x
        // supersampled once the view has been still for a moment
        let ppp = ui.ctx().pixels_per_point();
        let key = ViewKey {
            design: self.design_gen,
            assembly: !show_bed,
            selected: self.selected,
            yaw: self.yaw.to_bits(),
            pitch: self.pitch.to_bits(),
            zoom: self.zoom.to_bits(),
            size: [(rect.width() * ppp) as u32, (rect.height() * ppp) as u32],
        };
        let ss = match &self.view_cache {
            Some((k, ss, _)) if *k == key && *ss == 2 => None,
            Some((k, _, since)) if *k == key => {
                if since.elapsed() > Duration::from_millis(250) {
                    Some(2)
                } else {
                    ui.ctx().request_repaint_after(Duration::from_millis(260));
                    None
                }
            }
            _ => {
                ui.ctx().request_repaint_after(Duration::from_millis(260));
                Some(1)
            }
        };
        if let Some(ss) = ss {
            let image = rasterise(items, &view, c, rect.size(), scale, ppp * ss as f32);
            match &mut self.preview_tex {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.preview_tex =
                        Some(ui.ctx().load_texture("preview", image, egui::TextureOptions::LINEAR))
                }
            }
            let since = match &self.view_cache {
                Some((k, _, since)) if *k == key => *since,
                _ => Instant::now(),
            };
            self.view_cache = Some((key, ss, since));
        }
        if let Some(tex) = &self.preview_tex {
            painter.image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // overlays: hints bottom left, what is shown bottom right
        let l = self.p.language;
        let small = FontId::proportional(theme::TEXT_SMALL);
        painter.text(
            rect.left_bottom() + vec2(SP_M, -10.0),
            Align2::LEFT_BOTTOM,
            tr!(
                l,
                "Drag to rotate  ·  Scroll to zoom  ·  Double-click to reset",
                "Ziehen: drehen  ·  Mausrad: zoomen  ·  Doppelklick: zurücksetzen"
            ),
            small.clone(),
            pal.muted,
        );
        let ms = self.gen_ms;
        painter.text(
            rect.right_bottom() + vec2(-SP_M, -10.0),
            Align2::RIGHT_BOTTOM,
            if show_bed {
                tr!(l, format!("Print orientation  ·  {ms:.0} ms"), format!("Druckposition  ·  {ms:.0} ms"))
            } else {
                tr!(l, format!("Assembled, front up  ·  {ms:.0} ms"), format!("Zusammengebaut, Sichtseite oben  ·  {ms:.0} ms"))
            },
            small,
            pal.faint,
        );

        self.generating_pill(ui, rect);

        // reset the camera: button in the top right corner or double click
        let moved = (self.yaw, self.pitch, self.zoom) != VIEW_DEFAULT;
        let corner = Rect::from_min_max(rect.left_top() + Vec2::splat(SP_M), rect.right_top() + vec2(-SP_M, 40.0));
        let reset = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(corner)
                    .layout(Layout::right_to_left(Align::Min)),
                |ui| {
                    let w = &mut ui.visuals_mut().widgets;
                    w.inactive.weak_bg_fill = pal.bg;
                    ui.add_enabled(moved, egui::Button::new(tr!(l, format!("{}  Reset view", ph::ARROW_COUNTER_CLOCKWISE), format!("{}  Ansicht zurücksetzen", ph::ARROW_COUNTER_CLOCKWISE))))
                        .on_hover_text(tr!(
                            l,
                            "Restore the initial rotation and zoom (or double-click the view)",
                            "Ursprüngliche Drehung und Zoom wiederherstellen (oder Doppelklick in die Ansicht)"
                        ))
                        .clicked()
                },
            )
            .inner;
        if reset {
            (self.yaw, self.pitch, self.zoom) = VIEW_DEFAULT;
        }
    }

    /// Output folder, open in slicer and the primary export action.
    fn action_bar(&mut self, ctx: &egui::Context) {
        let l = self.p.language;
        let pal = theme::palette(ctx);
        let frame = egui::Frame::new()
            .fill(pal.bg)
            .inner_margin(Margin { left: 12, right: 12, top: 9, bottom: 9 });
        egui::TopBottomPanel::bottom("export").frame(frame).show(ctx, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ready = self.export_ready();
                let export_tip = tr!(
                    l,
                    "Write the STL files and the assembly instructions to the output folder (Ctrl+E)",
                    "STL-Dateien und Montageanleitung in den Zielordner schreiben (Ctrl+E)"
                );
                if widgets::primary_button(ui, &tr!(l, format!("{}  Export STL files", ph::DOWNLOAD_SIMPLE), format!("{}  STL-Dateien exportieren", ph::DOWNLOAD_SIMPLE)), ready)
                    .on_hover_text(export_tip)
                    .on_disabled_hover_text(tr!(l, "Waiting for the preview…", "Warten auf die Vorschau…"))
                    .clicked()
                {
                    self.export();
                }
                ui.add_space(SP_XS);

                // open in slicer: split button (action + choice of slicer)
                ui.spacing_mut().item_spacing.x = 0.0;
                let menu = ui.add(
                    egui::Button::new(RichText::new(ph::CARET_DOWN).size(12.0)).corner_radius(egui::CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: R_CONTROL,
                        se: R_CONTROL,
                    })
                    .min_size(vec2(26.0, 30.0)),
                )
                .on_hover_text(tr!(l, "Choose the slicer", "Slicer wählen"));
                let mut choose = false;
                egui::Popup::menu(&menu).show(|ui| {
                    for s in &self.slicers {
                        ui.selectable_value(&mut self.slicer, Some(s.clone()), &s.name);
                    }
                    if !self.slicers.is_empty() {
                        ui.separator();
                    }
                    if ui.button(tr!(l, "Other program…", "Anderes Programm…")).clicked() {
                        choose = true;
                    }
                });
                if choose {
                    self.run(Cmd::ChooseSlicer, ui.ctx());
                }
                let rounded_left = egui::CornerRadius { nw: R_CONTROL, sw: R_CONTROL, ne: 0, se: 0 };
                match self.slicer.clone() {
                    Some(s) => {
                        let text = tr!(l, format!("{}  Open in {}", ph::ARROW_SQUARE_OUT, s.name), format!("{}  In {} öffnen", ph::ARROW_SQUARE_OUT, s.name));
                        if ui
                            .add_enabled(ready, egui::Button::new(text).corner_radius(rounded_left).min_size(vec2(0.0, 30.0)))
                            .on_hover_text(tr!(
                                l,
                                "Export the files and open the STL files directly in the slicer (Ctrl+Shift+E)",
                                "Dateien exportieren und die STL-Dateien direkt im Slicer öffnen (Ctrl+Shift+E)"
                            ))
                            .clicked()
                        {
                            self.open_in_slicer();
                        }
                    }
                    None => {
                        if ui
                            .add(egui::Button::new(tr!(l, "Choose slicer…", "Slicer wählen…")).corner_radius(rounded_left).min_size(vec2(0.0, 30.0)))
                            .on_hover_text(tr!(
                                l,
                                "No slicer was found on this computer – choose the program",
                                "Auf diesem Computer wurde kein Slicer gefunden – Programm wählen"
                            ))
                            .clicked()
                        {
                            self.run(Cmd::ChooseSlicer, ui.ctx());
                        }
                    }
                }
                ui.spacing_mut().item_spacing.x = SP_S;
                ui.add_space(SP_L);

                // output folder takes the remaining space
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(tr!(l, "Output folder", "Zielordner")).color(pal.muted));
                    let w = (ui.available_width() - CONTROL_H - SP_S).max(80.0);
                    ui.add(egui::TextEdit::singleline(&mut self.output_dir).desired_width(w).margin(vec2(8.0, 5.0)))
                        .on_hover_text(tr!(l, "Folder the files are written to", "Ordner, in den die Dateien geschrieben werden"));
                    if widgets::icon_button(ui, ph::FOLDER_OPEN, tr!(l, "Choose output folder…", "Zielordner wählen…"), true).clicked() {
                        self.run(Cmd::ChooseFolder, ui.ctx());
                    }
                });
            });
        });
    }

    /// Feedback after export/save in the bottom right corner, fades out.
    fn toast_ui(&mut self, ctx: &egui::Context, anchor: Pos2) {
        let Some(t) = &self.toast else { return };
        let life = if t.tone == Tone::Error { 12.0 } else { 6.0 };
        let age = t.since.elapsed().as_secs_f32();
        if age > life {
            self.toast = None;
            return;
        }
        let pal = theme::palette(ctx);
        let (fg, _, icon) = widgets::tone_style(ctx, t.tone);
        let opacity = ((life - age) / 0.4).clamp(0.0, 1.0);
        let mut close = false;
        egui::Area::new(egui::Id::new("toast"))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(anchor)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                widgets::card_frame(ctx)
                    .inner_margin(Margin { left: 12, right: 6, top: 8, bottom: 8 })
                    .show(ui, |ui| {
                        // as wide as the text needs, at most 460 points
                        let text_w = ui
                            .painter()
                            .layout_no_wrap(t.text.clone(), FontId::proportional(theme::TEXT_BODY), pal.text)
                            .size()
                            .x;
                        let text_w = text_w.clamp(120.0, 400.0);
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new(icon).color(fg).size(15.0));
                            ui.allocate_ui(vec2(text_w, 0.0), |ui| {
                                ui.set_width(text_w);
                                ui.add(egui::Label::new(RichText::new(&t.text).color(pal.text)).wrap());
                            });
                            close = widgets::icon_button(ui, ph::X, "", true).clicked();
                        });
                    });
            });
        if close {
            self.toast = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

/// Camera rotation of the 3D preview.
#[derive(Clone, Copy)]
struct View {
    sy: f32,
    cy: f32,
    sp: f32,
    cp: f32,
}

impl View {
    fn new(yaw: f32, pitch: f32) -> View {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        View { sy, cy, sp, cp }
    }

    /// Model -> view space (right, up, depth), relative to the centre `c`.
    fn xf(&self, v: [f64; 3], c: [f64; 3]) -> [f32; 3] {
        let x = (v[0] - c[0]) as f32;
        let y = (v[1] - c[1]) as f32;
        let z = (v[2] - c[2]) as f32;
        let x1 = x * self.cy - y * self.sy;
        let y1 = x * self.sy + y * self.cy;
        [x1, y1 * self.sp + z * self.cp, y1 * self.cp - z * self.sp]
    }
}

/// Everything the rendered preview image depends on.
#[derive(Clone, PartialEq)]
struct ViewKey {
    design: u64,
    assembly: bool,
    selected: usize,
    yaw: u32,
    pitch: u32,
    zoom: u32,
    size: [u32; 2],
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Software rasteriser with z-buffer. `scale` in points per mm, `px` pixels
/// per point (2x for supersampling). Lighting: key light from the upper left,
/// soft fill from the right, sky light from above and ambient, computed in
/// linear colour; back faces (inside of open parts) are drawn darker.
fn rasterise(items: &[(&Mesh, [u8; 3])], view: &View, c: [f64; 3], size: Vec2, scale: f32, px: f32) -> egui::ColorImage {
    let (w, h) = (((size.x * px) as usize).max(1), ((size.y * px) as usize).max(1));
    let mut img = vec![Color32::TRANSPARENT; w * h];
    let mut zbuf = vec![f32::INFINITY; w * h];
    let key = normalized([-0.45, 0.8, -0.55]);
    let fill = normalized([0.7, 0.15, -0.7]);
    let lin = |x: u8| (x as f32 / 255.0).powf(2.2);
    let srgb = |x: f32| (x.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
    let s = scale * px;
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    for (mesh, base) in items {
        let base = [lin(base[0]), lin(base[1]), lin(base[2])];
        let tv: Vec<[f32; 3]> = mesh.vertices.iter().map(|&v| view.xf(v, c)).collect();
        let pv: Vec<[f32; 3]> = tv.iter().map(|v| [cx + v[0] * s, cy - v[1] * s, v[2]]).collect();
        for t in &mesh.triangles {
            let (a, b, cc) = (tv[t[0] as usize], tv[t[1] as usize], tv[t[2] as usize]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let wv = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
            // the view space (right, up, depth) is left-handed
            let n = [
                -(u[1] * wv[2] - u[2] * wv[1]),
                -(u[2] * wv[0] - u[0] * wv[2]),
                -(u[0] * wv[1] - u[1] * wv[0]),
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len < 1e-12 {
                continue;
            }
            let mut n = [n[0] / len, n[1] / len, n[2] / len];
            let mut dim = 1.0;
            if n[2] > 0.0 {
                n = [-n[0], -n[1], -n[2]];
                dim = 0.55;
            }
            let light = dim
                * (0.12 + 0.62 * dot(n, key).max(0.0) + 0.25 * dot(n, fill).max(0.0) + 0.18 * (0.5 + 0.5 * n[1]));
            let col = Color32::from_rgb(srgb(base[0] * light), srgb(base[1] * light), srgb(base[2] * light));
            let (p0, p1, p2) = (pv[t[0] as usize], pv[t[1] as usize], pv[t[2] as usize]);
            let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let x0 = p0[0].min(p1[0]).min(p2[0]).floor().max(0.0) as usize;
            let x1 = (p0[0].max(p1[0]).max(p2[0]).ceil() as isize).min(w as isize - 1);
            let y0 = p0[1].min(p1[1]).min(p2[1]).floor().max(0.0) as usize;
            let y1 = (p0[1].max(p1[1]).max(p2[1]).ceil() as isize).min(h as isize - 1);
            if x1 < 0 || y1 < 0 {
                continue;
            }
            let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            for y in y0..=y1 as usize {
                let py = y as f32 + 0.5;
                for x in x0..=x1 as usize {
                    let pxl = x as f32 + 0.5;
                    let w0 = edge(p1, p2, pxl, py) / area;
                    let w1 = edge(p2, p0, pxl, py) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let z = w0 * p0[2] + w1 * p1[2] + w2 * p2[2];
                    let i = y * w + x;
                    if z < zbuf[i] {
                        zbuf[i] = z;
                        img[i] = col;
                    }
                }
            }
        }
    }
    egui::ColorImage::new([w, h], img)
}

impl App {
    /// Print bed as a plate with a 10 mm grid (every 50 mm stronger).
    fn paint_bed(&self, painter: &egui::Painter, view: &View, c: [f64; 3], z: f64, to_screen: &dyn Fn([f32; 3]) -> Pos2) {
        let pal = theme::palette(painter.ctx());
        let (bx, by) = (self.p.bed_x, self.p.bed_y);
        let (x0, y0) = (c[0] - bx / 2.0, c[1] - by / 2.0);
        let pt = |x: f64, y: f64| to_screen(view.xf([x, y, z], c));
        painter.add(egui::Shape::convex_polygon(
            vec![pt(x0, y0), pt(x0 + bx, y0), pt(x0 + bx, y0 + by), pt(x0, y0 + by)],
            pal.bed_plate,
            Stroke::NONE,
        ));
        for major in [false, true] {
            let stroke = Stroke::new(1.0_f32, if major { pal.bed_grid_major } else { pal.bed_grid });
            let mut k = 1;
            while (k as f64) * 10.0 < bx {
                if (k % 5 == 0) == major {
                    let x = x0 + k as f64 * 10.0;
                    painter.line_segment([pt(x, y0), pt(x, y0 + by)], stroke);
                }
                k += 1;
            }
            let mut k = 1;
            while (k as f64) * 10.0 < by {
                if (k % 5 == 0) == major {
                    let y = y0 + k as f64 * 10.0;
                    painter.line_segment([pt(x0, y), pt(x0 + bx, y)], stroke);
                }
                k += 1;
            }
        }
        painter.add(egui::Shape::closed_line(
            vec![pt(x0, y0), pt(x0 + bx, y0), pt(x0 + bx, y0 + by), pt(x0, y0 + by)],
            Stroke::new(1.0_f32, pal.bed),
        ));
    }
}

impl App {
    /// Drag and drop of a configuration file onto the window.
    fn drop_ui(&mut self, ctx: &egui::Context, area: Rect) {
        let l = self.p.language;
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if let Some(path) = dropped.iter().find_map(|f| f.path.clone()) {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                self.open(&path);
            } else {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.notify(
                    Tone::Error,
                    format!(
                        "{}: {name}",
                        tr!(l, "Only configurations (.json) can be opened", "Nur Konfigurationen (.json) können geöffnet werden")
                    ),
                );
            }
        }
        if !hovering {
            return;
        }
        let pal = theme::palette(ctx);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
        let r = area.shrink(10.0);
        painter.rect_filled(ctx.content_rect(), 0.0, pal.bg.gamma_multiply(0.82));
        painter.rect(r, R_PANEL, pal.accent_tint.gamma_multiply(0.25), Stroke::new(2.0_f32, pal.accent), egui::StrokeKind::Inside);
        painter.text(
            r.center() - vec2(0.0, 18.0),
            egui::Align2::CENTER_CENTER,
            ph::FILE_ARROW_DOWN,
            egui::FontId::proportional(40.0),
            pal.accent,
        );
        painter.text(
            r.center() + vec2(0.0, 22.0),
            egui::Align2::CENTER_CENTER,
            tr!(l, "Drop a configuration (.json) to open it", "Konfiguration (.json) hier ablegen, um sie zu öffnen"),
            theme::semibold(theme::TEXT_HEADING),
            pal.text,
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_design(ctx);
        self.menu_bar(ctx);
        self.action_bar(ctx);
        let pal = theme::palette(ctx);

        egui::SidePanel::left("parameters")
            .resizable(true)
            .default_width(344.0)
            .width_range(300.0..=520.0)
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin { left: 12, right: 2, top: 4, bottom: 0 }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(Margin { left: 0, right: 12, top: 0, bottom: 0 }).show(ui, |ui| {
                        self.parameter_ui(ui);
                        ui.add_space(SP_L);
                    });
                });
            });

        let l = self.p.language;
        let central = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 }))
            .show(ctx, |ui| {
                let Some(res) = &self.result else {
                    self.empty_state(ui, None);
                    return;
                };
                match res {
                    Err(e) => {
                        let e = e.clone();
                        self.empty_state(ui, Some(&e));
                    }
                    Ok(d) => {
                        self.summary_ui(ui, d);
                        ui.add_space(SP_M);
                        let strip = egui::Id::new("parts_strip");
                        let jump: Option<f32> = ctx.data_mut(|m| m.remove_temp(strip));
                        let mut area = egui::ScrollArea::horizontal().id_salt("parts").scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                        );
                        if let Some(x) = jump {
                            area = area.horizontal_scroll_offset(x);
                        }
                        let out = area.show(ui, |ui| ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            if widgets::pill(ui, self.show_assembly, tr!(l, "Complete frame", "Kompletter Rahmen"), "")
                                .on_hover_text(tr!(
                                    l,
                                    "Show all parts assembled (front facing up)",
                                    "Alle Teile zusammengebaut anzeigen (Sichtseite oben)"
                                ))
                                .clicked()
                            {
                                self.show_assembly = true;
                            }
                            let (r, _) = ui.allocate_exact_size(vec2(9.0, 30.0), Sense::hover());
                            ui.painter().vline(r.center().x, r.y_range().shrink(6.0), Stroke::new(1.0_f32, pal.stroke));
                            for (i, part) in d.parts.iter().enumerate() {
                                let (lo, hi) = part.mesh.bbox();
                                let dims = format!("{:.0}×{:.0}×{:.1}", hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
                                let sel = !self.show_assembly && self.selected == i;
                                if widgets::pill(ui, sel, &part.name, &dims)
                                    .on_hover_text(tr!(l, "Part in print orientation", "Teil in Druckposition"))
                                    .clicked()
                                {
                                    self.selected = i;
                                    self.show_assembly = false;
                                }
                            }
                        }));
                        let (x, max) = (out.state.offset.x, out.content_size.x - out.inner_rect.width());
                        let shown = Rect::from_min_size(out.inner_rect.min, vec2(out.inner_rect.width(), out.content_size.y));
                        let step = widgets::scroll_fades(ui, strip, shown, x > 1.0, x < max - 1.0);
                        if step != 0.0 {
                            ctx.data_mut(|m| m.insert_temp(strip, (x + step).clamp(0.0, max.max(0.0))));
                            ctx.request_repaint();
                        }
                        ui.add_space(SP_S);
                    }
                }
                // (take the design out only if it is one: an error must stay to be shown)
                if matches!(self.result, Some(Ok(_)))
                    && let Some(Ok(d)) = self.result.take()
                {
                    if self.show_assembly {
                        let items: Vec<(&Mesh, [u8; 3])> =
                            d.assembly.iter().map(|(m, c)| (m, *c)).collect();
                        self.preview(ui, &items, false);
                    } else if let Some(part) = d.parts.get(self.selected) {
                        self.preview(ui, &[(&part.mesh, crate::design::WOOD_A)], true);
                    }
                    self.result = Some(Ok(d));
                }
                if self.job.is_some() {
                    ctx.request_repaint();
                }
            });
        let anchor = central.response.rect.right_bottom() - vec2(28.0, 50.0);
        self.toast_ui(ctx, anchor);
        self.drop_ui(ctx, central.response.rect);

        // a drag or the editing of one field is one undo step; moving the
        // keyboard focus to another field ends the step
        let focus = ctx.memory(|m| m.focused());
        let typing = ctx.wants_keyboard_input() && focus == self.history_focus;
        self.history_focus = focus;
        self.record_history(ctx.input(|i| i.pointer.any_down()) || typing);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(s) = serde_json::to_string(&self.persisted()) {
            storage.set_string(PERSIST_KEY, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_open_configuration() {
        let path = std::env::temp_dir().join(format!("pfg_test_{}.json", std::process::id()));
        let mut app = App::default();
        app.p.picture_width = 123.0;
        app.p.stand = Stand::BackLegs;
        app.p.with_glass = true;
        assert!(app.dirty());
        app.save(&path);
        assert!(!app.dirty());
        assert_eq!(app.config_path.as_deref(), Some(path.as_path()));
        assert_eq!(app.toast.as_ref().map(|t| t.tone), Some(Tone::Success));

        let mut other = App::default();
        other.p.language = Language::German;
        other.open(&path);
        assert_eq!(other.p.picture_width, 123.0);
        assert_eq!(other.p.stand, Stand::BackLegs);
        assert!(other.p.with_glass);
        // the user interface language is kept
        assert_eq!(other.p.language, Language::German);
        assert!(!other.dirty());

        // broken file: error message, configuration unchanged
        std::fs::write(&path, "{ not json").unwrap();
        other.open(&path);
        assert!(other.status.contains("nicht geöffnet"));
        assert_eq!(other.toast.as_ref().map(|t| t.tone), Some(Tone::Error));
        assert_eq!(other.p.picture_width, 123.0);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn undo_redo_history() {
        let mut app = App::default();
        let w0 = app.p.picture_width;
        // a drag: many intermediate values while busy, one step at the end
        for w in [w0 + 1.0, w0 + 2.0, w0 + 3.0] {
            app.p.picture_width = w;
            app.record_history(true);
        }
        app.record_history(false);
        assert_eq!(app.undo.len(), 1);
        app.p.with_glass = !app.p.with_glass;
        app.record_history(false);
        assert_eq!(app.undo.len(), 2);
        // a language switch is not a step and survives undo
        app.p.language = Language::German;
        app.record_history(false);
        assert_eq!(app.undo.len(), 2);

        app.undo();
        assert_eq!(app.p.picture_width, w0 + 3.0);
        assert_eq!(app.p.with_glass, App::default().p.with_glass);
        assert_eq!(app.p.language, Language::German);
        app.undo();
        assert_eq!(app.p.picture_width, w0);
        app.undo(); // nothing left
        assert_eq!(app.p.picture_width, w0);
        app.redo();
        app.redo();
        assert_eq!(app.p.picture_width, w0 + 3.0);
        assert_ne!(app.p.with_glass, App::default().p.with_glass);

        // a new change after undo discards the redo states
        app.undo();
        app.p.picture_height += 5.0;
        app.record_history(false);
        assert!(app.redo.is_empty());
        // a change not yet recorded is undone too
        app.p.picture_height += 5.0;
        app.undo();
        assert_eq!(app.p.picture_height, App::default().p.picture_height + 5.0);
    }

    #[test]
    fn recent_files() {
        let mut app = App::default();
        for i in 0..7 {
            app.add_recent(Path::new(&format!("/x/{i}.json")));
        }
        app.add_recent(Path::new("/x/3.json"));
        assert_eq!(app.recent.len(), MAX_RECENT);
        assert_eq!(app.recent[0], Path::new("/x/3.json"));
        assert_eq!(app.recent[1], Path::new("/x/6.json"));
    }

    #[test]
    fn persisted_state_round_trip() {
        let mut app = App::default();
        app.p.picture_width = 222.0;
        app.output_dir = "/tmp/frames".into();
        app.add_recent(Path::new("/x/a.json"));
        let json = serde_json::to_string(&app.persisted()).unwrap();
        let st: Persisted = serde_json::from_str(&json).unwrap();
        assert_eq!(st.params.map(|p| p.picture_width), Some(222.0));
        assert_eq!(st.output_dir.as_deref(), Some("/tmp/frames"));
        assert_eq!(st.recent, vec![PathBuf::from("/x/a.json")]);
        // an older or broken state is ignored
        assert!(serde_json::from_str::<Persisted>("{}").is_ok());
    }

    #[test]
    fn mm_formatting() {
        assert_eq!(fmt_mm(142.0), "142");
        assert_eq!(fmt_mm(7.2), "7.2");
        assert_eq!(fmt_mm(3.04), "3");
    }
}
