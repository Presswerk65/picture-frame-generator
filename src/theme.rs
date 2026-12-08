//! Visual system of the user interface in one place: colours (dark and light),
//! spacing, corner radii, control sizes and the type scale.
//!
//! One accent only – a warm ochre taken from the wood colours of the preview –
//! on cool graphite (dark) or neutral grey (light) surfaces.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Theme, Vec2,
};

/// Colours of one theme.
pub struct Palette {
    /// panels (side panel, top and bottom bar)
    pub bg: Color32,
    /// cards, popups, the 3D viewport
    pub surface: Color32,
    /// input fields (text, numbers, tiles)
    pub field: Color32,
    pub field_hover: Color32,
    /// buttons and other raised controls
    pub raised: Color32,
    pub raised_hover: Color32,
    pub raised_active: Color32,
    pub stroke: Color32,
    pub stroke_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    /// accent as a fill (primary button), with `on_accent` text on it
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    /// accent as text, icon or outline on the surfaces
    pub accent_fg: Color32,
    /// background of selected items
    pub accent_tint: Color32,
    /// background of selected text
    pub text_select: Color32,
    pub warn: Color32,
    pub warn_bg: Color32,
    pub error: Color32,
    pub error_bg: Color32,
    pub success: Color32,
    /// print bed in the 3D view: outline, plate, grid lines (10 mm, 50 mm)
    pub bed: Color32,
    pub bed_plate: Color32,
    pub bed_grid: Color32,
    pub bed_grid_major: Color32,
    pub shadow: Color32,
}

pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x1C, 0x1F, 0x23),
    surface: Color32::from_rgb(0x24, 0x28, 0x2D),
    field: Color32::from_rgb(0x16, 0x19, 0x1C),
    field_hover: Color32::from_rgb(0x1E, 0x22, 0x26),
    raised: Color32::from_rgb(0x2B, 0x30, 0x36),
    raised_hover: Color32::from_rgb(0x33, 0x39, 0x40),
    raised_active: Color32::from_rgb(0x3A, 0x41, 0x49),
    stroke: Color32::from_rgb(0x34, 0x3A, 0x41),
    stroke_strong: Color32::from_rgb(0x4A, 0x52, 0x5C),
    text: Color32::from_rgb(0xE7, 0xE9, 0xEC),
    muted: Color32::from_rgb(0x9A, 0xA3, 0xAD),
    faint: Color32::from_rgb(0x67, 0x6F, 0x78),
    accent: Color32::from_rgb(0xD9, 0xA5, 0x5A),
    accent_hover: Color32::from_rgb(0xE4, 0xB4, 0x6E),
    on_accent: Color32::from_rgb(0x1C, 0x1F, 0x23),
    accent_fg: Color32::from_rgb(0xE2, 0xB0, 0x68),
    accent_tint: Color32::from_rgb(0x3D, 0x36, 0x2C),
    text_select: Color32::from_rgb(0x5A, 0x4A, 0x32),
    warn: Color32::from_rgb(0xF2, 0xCC, 0x3D),
    warn_bg: Color32::from_rgb(0x36, 0x32, 0x1E),
    error: Color32::from_rgb(0xFF, 0x6B, 0x4A),
    error_bg: Color32::from_rgb(0x3A, 0x24, 0x22),
    success: Color32::from_rgb(0x6C, 0xC7, 0x8C),
    bed: Color32::from_rgb(0x4F, 0x57, 0x61),
    bed_plate: Color32::from_rgb(0x2A, 0x2F, 0x35),
    bed_grid: Color32::from_rgb(0x31, 0x37, 0x3E),
    bed_grid_major: Color32::from_rgb(0x3B, 0x42, 0x4A),
    shadow: Color32::from_black_alpha(90),
};

pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xEC, 0xEE, 0xF1),
    surface: Color32::from_rgb(0xF7, 0xF8, 0xFA),
    field: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    field_hover: Color32::from_rgb(0xFA, 0xFB, 0xFC),
    raised: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    raised_hover: Color32::from_rgb(0xF3, 0xF4, 0xF6),
    raised_active: Color32::from_rgb(0xE6, 0xE8, 0xEB),
    stroke: Color32::from_rgb(0xD3, 0xD7, 0xDC),
    stroke_strong: Color32::from_rgb(0xAE, 0xB5, 0xBD),
    text: Color32::from_rgb(0x1D, 0x21, 0x25),
    muted: Color32::from_rgb(0x5C, 0x66, 0x70),
    faint: Color32::from_rgb(0x9A, 0xA1, 0xA9),
    accent: Color32::from_rgb(0xD9, 0xA5, 0x5A),
    accent_hover: Color32::from_rgb(0xCF, 0x98, 0x48),
    on_accent: Color32::from_rgb(0x1C, 0x1F, 0x23),
    accent_fg: Color32::from_rgb(0x9A, 0x63, 0x14),
    // selection: accent outline on a light neutral fill (clearly not the warning yellow)
    accent_tint: Color32::from_rgb(0xF4, 0xF5, 0xF7),
    text_select: Color32::from_rgb(0xF2, 0xDC, 0xB4),
    warn: Color32::from_rgb(0x8A, 0x6A, 0x00),
    warn_bg: Color32::from_rgb(0xFF, 0xF1, 0xA8),
    error: Color32::from_rgb(0xC8, 0x3A, 0x1E),
    error_bg: Color32::from_rgb(0xFC, 0xE5, 0xDF),
    success: Color32::from_rgb(0x23, 0x8A, 0x4B),
    bed: Color32::from_rgb(0xA9, 0xB0, 0xB8),
    bed_plate: Color32::from_rgb(0xE6, 0xE9, 0xED),
    bed_grid: Color32::from_rgb(0xDA, 0xDE, 0xE3),
    bed_grid_major: Color32::from_rgb(0xC8, 0xCE, 0xD4),
    shadow: Color32::from_black_alpha(36),
};

/// Palette of the theme currently shown.
pub fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

// Spacing scale
pub const SP_XS: f32 = 4.0;
pub const SP_S: f32 = 8.0;
pub const SP_M: f32 = 12.0;
pub const SP_L: f32 = 16.0;

// Corner radii by hierarchy: controls < tiles/cards < panels/popups
pub const R_CONTROL: u8 = 4;
pub const R_CARD: u8 = 6;
pub const R_PANEL: u8 = 8;

// Control sizes
pub const CONTROL_H: f32 = 26.0;
/// width of the label column in the settings
pub const LABEL_W: f32 = 122.0;
/// width of numeric fields
pub const NUM_W: f32 = 96.0;

// Type scale
pub const TEXT_SMALL: f32 = 11.0;
pub const TEXT_BODY: f32 = 12.5;
pub const TEXT_HEADING: f32 = 13.5;
pub const TEXT_DISPLAY: f32 = 19.0;

/// Font family of the semibold weight (headings, key figures, primary button).
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn display_font() -> FontId {
    semibold(TEXT_DISPLAY)
}

/// Install fonts and theme. The theme follows the system (light or dark)
/// unless the user chose one (that choice is restored by eframe).
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.style_mut_of(Theme::Dark, |s| apply(s, &DARK, true));
    ctx.style_mut_of(Theme::Light, |s| apply(s, &LIGHT, false));
}

/// Inter (regular and semibold, SIL Open Font License, see assets/fonts/OFL.txt) with
/// the Phosphor icons; egui's default fonts stay as fallback.
fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))),
    );
    // The Inter files are a Latin subset of Inter 4.1 without its private use
    // area glyphs, which would otherwise cover the Phosphor icons.
    fonts
        .font_data
        .insert("phosphor".into(), Arc::new(egui_phosphor::Variant::Regular.font_data()));
    let rest: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |main: &str| {
        let mut v = vec![main.to_string(), "phosphor".to_string()];
        v.extend(rest.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, family("inter"));
    fonts.families.insert(FontFamily::Name("semibold".into()), family("inter-semibold"));
    ctx.set_fonts(fonts);
}

fn apply(style: &mut egui::Style, p: &Palette, dark: bool) {
    style.text_styles = [
        (TextStyle::Small, FontId::new(TEXT_SMALL, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(TEXT_BODY, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(TEXT_BODY, FontFamily::Proportional)),
        (TextStyle::Heading, semibold(TEXT_HEADING)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ]
    .into();
    style.animation_time = 0.12;
    style.interaction.selectable_labels = false;
    style.explanation_tooltips = false;

    let s = &mut style.spacing;
    s.item_spacing = Vec2::new(SP_S, 6.0);
    s.button_padding = Vec2::new(10.0, 4.0);
    s.interact_size = Vec2::new(40.0, CONTROL_H);
    s.menu_margin = Margin::same(6);
    s.window_margin = Margin::same(10);
    s.icon_width = 16.0;
    s.icon_width_inner = 9.0;
    s.icon_spacing = 6.0;
    s.combo_height = 360.0;
    s.tooltip_width = 320.0;
    s.scroll = egui::style::ScrollStyle::thin();

    let v = &mut style.visuals;
    *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.stroke);
    v.window_corner_radius = CornerRadius::same(R_PANEL);
    v.menu_corner_radius = CornerRadius::same(R_PANEL);
    v.window_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: p.shadow };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: p.shadow };
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = p.surface;
    v.code_bg_color = p.surface;
    v.hyperlink_color = p.accent_fg;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.text_select;
    v.selection.stroke = Stroke::new(1.5_f32, p.accent_fg);
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent_fg);
    v.slider_trailing_fill = true;
    v.indent_has_left_vline = false;
    v.striped = false;
    v.collapsing_header_frame = false;

    let cr = CornerRadius::same(R_CONTROL);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bg;
    w.noninteractive.weak_bg_fill = p.bg;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.stroke);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.noninteractive.corner_radius = cr;

    w.inactive.bg_fill = p.field;
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.stroke);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.inactive.corner_radius = cr;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p.field_hover;
    w.hovered.weak_bg_fill = p.raised_hover;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.stroke_strong);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.hovered.corner_radius = cr;
    w.hovered.expansion = 0.0;

    // also used for keyboard focus: accent outline
    w.active.bg_fill = p.field;
    w.active.weak_bg_fill = p.raised_active;
    w.active.bg_stroke = Stroke::new(1.5_f32, p.accent_fg);
    w.active.fg_stroke = Stroke::new(1.5_f32, p.text);
    w.active.corner_radius = cr;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.field;
    w.open.weak_bg_fill = p.raised_hover;
    w.open.bg_stroke = Stroke::new(1.0_f32, p.stroke_strong);
    w.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    w.open.corner_radius = cr;
    w.open.expansion = 0.0;
}

/// Mix two colours (t = 0: a, t = 1: b).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
