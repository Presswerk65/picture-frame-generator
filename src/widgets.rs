//! Reusable controls of the user interface: settings rows with an aligned
//! label column, numeric fields, collapsible section headers, visual tile
//! pickers with painted icons, segmented controls, banners and buttons.

use crate::theme::{self, CONTROL_H, LABEL_W, NUM_W, R_CARD, R_CONTROL, R_PANEL};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, TextWrapMode, Ui, Vec2, WidgetInfo,
    WidgetText, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as ph;
use std::ops::RangeInclusive;

// ---------------------------------------------------------------------------
// Settings rows
// ---------------------------------------------------------------------------

/// A settings row: label in a column of fixed width, then the control.
pub fn row<R>(ui: &mut Ui, label: &str, tip: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_caption(ui, label, None, tip, add)
}

/// A settings row with an optional caption (e.g. the name of the selected
/// option of a tile picker) below the label.
pub fn row_caption<R>(
    ui: &mut Ui,
    label: &str,
    caption: Option<&str>,
    tip: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal_top(|ui| {
        let pal = theme::palette(ui.ctx());
        ui.allocate_ui_with_layout(vec2(LABEL_W, CONTROL_H), Layout::top_down(Align::Min), |ui| {
            ui.set_width(LABEL_W);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.allocate_ui_with_layout(
                vec2(LABEL_W - 6.0, CONTROL_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_height(CONTROL_H);
                    if !label.is_empty() {
                        let r = ui.add(egui::Label::new(RichText::new(label).color(pal.muted)).truncate());
                        if !tip.is_empty() {
                            r.on_hover_text(tip);
                        }
                    }
                },
            );
            if let Some(c) = caption {
                ui.add(
                    egui::Label::new(RichText::new(c).small().color(pal.text))
                        .wrap_mode(TextWrapMode::Wrap),
                );
            }
        });
        add(ui)
    })
    .inner
}

/// Numeric field of fixed width, value right aligned, with unit.
pub fn num(
    ui: &mut Ui,
    v: &mut f64,
    range: RangeInclusive<f64>,
    unit: &str,
    speed: f64,
    tip: &str,
) -> Response {
    let pal = theme::palette(ui.ctx());
    let layout = Layout::right_to_left(Align::Center).with_main_align(Align::Max);
    ui.allocate_ui_with_layout(vec2(NUM_W, CONTROL_H), layout, |ui| {
        ui.spacing_mut().interact_size.x = NUM_W;
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = pal.field;
        w.hovered.weak_bg_fill = pal.field_hover;
        w.active.weak_bg_fill = pal.field;
        let r = ui.add(
            egui::DragValue::new(v)
                .range(range)
                .speed(speed)
                .max_decimals(2)
                .suffix(unit),
        );
        if tip.is_empty() { r } else { r.on_hover_text(tip) }
    })
    .inner
}

/// Row with a numeric field in millimetres.
pub fn mm(ui: &mut Ui, label: &str, v: &mut f64, range: RangeInclusive<f64>, tip: &str) -> Response {
    row(ui, label, tip, |ui| num(ui, v, range, " mm", 0.1, tip))
}

/// Slider without value text plus a numeric field (fills the value column).
pub fn slider_num(ui: &mut Ui, v: &mut f64, range: RangeInclusive<f64>, unit: &str, tip: &str) {
    let w = (ui.available_width() - NUM_W - ui.spacing().item_spacing.x).max(40.0);
    ui.spacing_mut().slider_width = w;
    ui.add(egui::Slider::new(v, range.clone()).show_value(false))
        .on_hover_text(tip);
    num(ui, v, range, unit, 0.5, tip);
}

// ---------------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------------

/// Visible keyboard focus: accent ring around the widget.
pub fn focus_ring(ui: &Ui, resp: &Response, radius: u8) {
    if resp.has_focus() {
        let pal = theme::palette(ui.ctx());
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            radius + 2,
            Stroke::new(1.5_f32, pal.accent_fg),
            StrokeKind::Outside,
        );
    }
}

/// Small chevron; `open` 0 = pointing right, 1 = pointing down.
pub fn chevron(painter: &Painter, center: Pos2, open: f32, color: Color32) {
    let a = open * std::f32::consts::FRAC_PI_2;
    let rot = |x: f32, y: f32| center + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos());
    painter.add(Shape::line(
        vec![rot(-2.0, -4.0), rot(2.0, 0.0), rot(-2.0, 4.0)],
        Stroke::new(1.5_f32, color),
    ));
}

/// Down-pointing chevron for drop-down controls.
pub fn chevron_down(painter: &Painter, center: Pos2, color: Color32) {
    chevron(painter, center, 1.0, color);
}

/// Icon of combo boxes: the same chevron as in the other drop-downs.
pub fn combo_icon(ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    let pal = theme::palette(ui.ctx());
    let color = if visuals.fg_stroke.width > 1.0 { pal.text } else { pal.muted };
    chevron_down(ui.painter(), rect.center(), color);
}

fn text_galley(ui: &Ui, text: impl Into<WidgetText>, style: TextStyle) -> std::sync::Arc<egui::Galley> {
    text.into()
        .into_galley(ui, Some(TextWrapMode::Truncate), f32::INFINITY, style)
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Small frameless icon button (e.g. section reset, folder).
pub fn icon_button(ui: &mut Ui, glyph: &str, tip: &str, enabled: bool) -> Response {
    let pal = theme::palette(ui.ctx());
    let size = Vec2::splat(CONTROL_H - 2.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let color = if !enabled {
        pal.faint
    } else if resp.hovered() || resp.has_focus() {
        pal.text
    } else {
        pal.muted
    };
    if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        let fill = if resp.is_pointer_button_down_on() { pal.raised_active } else { pal.raised_hover };
        ui.painter().rect_filled(rect, R_CONTROL, fill);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::proportional(15.0), color);
    focus_ring(ui, &resp, R_CONTROL);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, tip));
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// The one dominant action: accent fill, dark text.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let pal = theme::palette(ui.ctx());
    let galley = text_galley(ui, RichText::new(text).font(theme::semibold(13.5)), TextStyle::Button);
    let size = vec2(galley.size().x + 36.0, 34.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let fill = if !enabled {
        pal.raised
    } else if resp.is_pointer_button_down_on() {
        theme::mix(pal.accent, pal.on_accent, 0.12)
    } else if resp.hovered() {
        pal.accent_hover
    } else {
        pal.accent
    };
    let p = ui.painter();
    p.rect_filled(rect, R_CONTROL + 1, fill);
    if !enabled {
        p.rect_stroke(rect, R_CONTROL + 1, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
    }
    let color = if enabled { pal.on_accent } else { pal.faint };
    p.galley(rect.center() - galley.size() / 2.0, galley, color);
    focus_ring(ui, &resp, R_CONTROL + 1);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, text));
    resp
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

/// Collapsible settings section. The reset button (⟲) appears when the
/// section differs from the defaults; returns true if it was clicked.
pub fn section(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    modified: bool,
    reset_tip: &str,
    body: impl FnOnce(&mut Ui),
) -> bool {
    let pal = theme::palette(ui.ctx());
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if resp.clicked() {
        state.toggle(ui);
        state.store(ui.ctx());
    }
    let open = state.openness(ui.ctx());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect.expand2(vec2(4.0, -2.0)), R_CONTROL, pal.raised_hover.gamma_multiply(0.6));
    }
    let chev_color = if resp.hovered() { pal.text } else { pal.muted };
    chevron(painter, rect.left_center() + vec2(6.0, 0.0), open, chev_color);
    let title_galley = text_galley(ui, RichText::new(title).color(pal.text), TextStyle::Heading);
    let title_pos = rect.left_center() + vec2(18.0, -title_galley.size().y / 2.0);
    let title_w = title_galley.size().x;
    painter.galley(title_pos, title_galley, pal.text);
    focus_ring(ui, &resp, R_CONTROL);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::CollapsingHeader, true, title));

    if modified {
        // small accent dot: this section differs from the defaults
        ui.painter().circle_filled(
            pos2(rect.left() + 18.0 + title_w + 8.0, rect.center().y + 1.0),
            2.5,
            pal.accent_fg,
        );
    }
    // The reset button is only shown when there is something to reset. Its
    // place is always allocated, so the ids of the widgets below stay the
    // same (otherwise a field being edited would lose the keyboard focus
    // as soon as its section becomes modified).
    let br = Rect::from_center_size(rect.right_center() - vec2(12.0, 0.0), Vec2::splat(CONTROL_H - 2.0));
    let reset = ui
        .put(br, |ui: &mut Ui| {
            if modified {
                icon_button(ui, ph::ARROW_COUNTER_CLOCKWISE, reset_tip, true)
            } else {
                ui.allocate_exact_size(br.size(), Sense::hover()).1
            }
        })
        .clicked()
        && modified;

    state.show_body_unindented(ui, |ui| {
        ui.add_space(2.0);
        body(ui);
        ui.add_space(theme::SP_M);
    });
    reset
}

/// Thin full-width divider between sections.
pub fn divider(ui: &mut Ui) {
    let pal = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0_f32, pal.stroke));
}

// ---------------------------------------------------------------------------
// Visual pickers
// ---------------------------------------------------------------------------

/// Colours for painting an icon.
pub struct Ink {
    /// outline
    pub fg: Color32,
    /// material
    pub fill: Color32,
    /// background behind the icon (for holes)
    pub hole: Color32,
}

pub type Icon<'a> = &'a dyn Fn(&Painter, Rect, &Ink);

/// Row of tiles with painted icons; the selected one is highlighted.
/// Returns true if the value changed.
pub fn tiles<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str, Icon)]) -> bool {
    let pal = theme::palette(ui.ctx());
    let n = options.len() as f32;
    let gap = 6.0;
    // the same tile size everywhere (narrower only if the panel is too narrow)
    let tw = ((ui.available_width() - gap * (n - 1.0)) / n).clamp(30.0, 40.0);
    let th = 40.0;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (val, name, icon) in options {
            let (rect, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
            let sel = *value == *val;
            if resp.clicked() && !sel {
                *value = *val;
                changed = true;
            }
            let sel = *value == *val;
            let hovered = resp.hovered();
            let (bg, stroke) = if sel {
                (pal.accent_tint, Stroke::new(1.5_f32, pal.accent_fg))
            } else if hovered {
                (pal.field_hover, Stroke::new(1.0_f32, pal.stroke_strong))
            } else {
                (pal.field, Stroke::new(1.0_f32, pal.stroke))
            };
            let p = ui.painter();
            p.rect(rect, R_CARD, bg, stroke, StrokeKind::Inside);
            let fg = if sel {
                pal.accent_fg
            } else if hovered {
                pal.text
            } else {
                pal.muted
            };
            let ink = Ink { fg, fill: fg.gamma_multiply(0.22), hole: bg };
            icon(p, rect.shrink2(vec2(8.0, 7.0)), &ink);
            focus_ring(ui, &resp, R_CARD);
            resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, sel, *name));
            resp.on_hover_text(*name);
        }
    });
    changed
}

/// Segmented control (e.g. 1 | 2). Returns true if the value changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let pal = theme::palette(ui.ctx());
    let mut changed = false;
    egui::Frame::new()
        .fill(pal.field)
        .stroke(Stroke::new(1.0_f32, pal.stroke))
        .corner_radius(R_CONTROL + 1)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                for (val, text) in options {
                    let galley = text_galley(ui, *text, TextStyle::Button);
                    let size = vec2((galley.size().x + 20.0).max(36.0), CONTROL_H - 4.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    if resp.clicked() && *value != *val {
                        *value = *val;
                        changed = true;
                    }
                    let sel = *value == *val;
                    let p = ui.painter();
                    if sel {
                        p.rect(rect, R_CONTROL, pal.accent_tint, Stroke::new(1.0_f32, pal.accent_fg), StrokeKind::Inside);
                    } else if resp.hovered() {
                        p.rect_filled(rect, R_CONTROL, pal.raised_hover);
                    }
                    let color = if sel { pal.accent_fg } else if resp.hovered() { pal.text } else { pal.muted };
                    p.galley(rect.center() - galley.size() / 2.0, galley, color);
                    focus_ring(ui, &resp, R_CONTROL);
                    resp.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, sel, *text));
                }
            });
        });
    changed
}

/// Tab-like pill with a main text and a muted secondary text.
pub fn pill(ui: &mut Ui, selected: bool, text: &str, sub: &str) -> Response {
    let pal = theme::palette(ui.ctx());
    let main = text_galley(ui, text, TextStyle::Button);
    let second = (!sub.is_empty()).then(|| text_galley(ui, RichText::new(sub).small(), TextStyle::Small));
    let sw = second.as_ref().map_or(0.0, |g| g.size().x + 6.0);
    let size = vec2(main.size().x + sw + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if selected {
        p.rect(rect, R_CONTROL + 1, pal.accent_tint, Stroke::new(1.0_f32, pal.accent_fg), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect(rect, R_CONTROL + 1, pal.raised_hover, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
    } else {
        p.rect(rect, R_CONTROL + 1, pal.surface, Stroke::new(1.0_f32, pal.stroke), StrokeKind::Inside);
    }
    let x = rect.left() + 11.0;
    let main_color = if selected { pal.accent_fg } else { pal.text };
    let my = rect.center().y - main.size().y / 2.0;
    let mw = main.size().x;
    p.galley(pos2(x, my), main, main_color);
    if let Some(g) = second {
        let y = rect.center().y - g.size().y / 2.0 + 1.0;
        p.galley(pos2(x + mw + 6.0, y), g, pal.muted);
    }
    focus_ring(ui, &resp, R_CONTROL + 1);
    resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, text));
    resp
}

/// Fade out the edges of a horizontally scrolled strip where more content is
/// hidden, with a small arrow button there. Returns the scroll step asked for
/// by clicking an arrow (negative: to the left).
pub fn scroll_fades(ui: &Ui, id: egui::Id, rect: Rect, left: bool, right: bool) -> f32 {
    let pal = theme::palette(ui.ctx());
    let painter = ui.painter().with_clip_rect(rect.expand(1.0));
    let w = 56.0;
    let mut step = 0.0;
    for (show, dir) in [(left, -1.0_f32), (right, 1.0)] {
        if !show {
            continue;
        }
        let (outer_x, inner_x) =
            if dir < 0.0 { (rect.left(), rect.left() + w) } else { (rect.right(), rect.right() - w) };
        let mut mesh = egui::Mesh::default();
        let clear = pal.bg.gamma_multiply(0.0);
        let solid = pal.bg;
        let (y0, y1) = (rect.top(), rect.bottom());
        // solid at the edge, transparent towards the inside
        mesh.colored_vertex(pos2(outer_x, y0), solid);
        mesh.colored_vertex(pos2(outer_x, y1), solid);
        mesh.colored_vertex(pos2(inner_x, y0), clear);
        mesh.colored_vertex(pos2(inner_x, y1), clear);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 2, 3);
        painter.add(Shape::mesh(mesh));

        let c = pos2(outer_x - dir * 14.0, rect.center().y);
        let r = Rect::from_center_size(c, vec2(24.0, 24.0));
        let resp = ui.interact(r, id.with(dir < 0.0), Sense::click());
        let (fill, fg) = if resp.hovered() { (pal.raised_hover, pal.text) } else { (pal.raised, pal.muted) };
        painter.circle(c, 11.0, fill, Stroke::new(1.0_f32, pal.stroke));
        let icon = if dir < 0.0 { ph::CARET_LEFT } else { ph::CARET_RIGHT };
        painter.text(c, Align2::CENTER_CENTER, icon, FontId::proportional(13.0), fg);
        if resp.clicked() {
            step = dir * rect.width() * 0.6;
        }
    }
    step
}

// ---------------------------------------------------------------------------
// Feedback
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
}

pub fn tone_style(ctx: &egui::Context, tone: Tone) -> (Color32, Color32, &'static str) {
    let pal = theme::palette(ctx);
    match tone {
        Tone::Info => (pal.muted, pal.surface, ph::INFO),
        Tone::Success => (pal.success, pal.surface, ph::CHECK_CIRCLE),
        Tone::Warning => (pal.warn, pal.warn_bg, ph::WARNING),
        Tone::Error => (pal.error, pal.error_bg, ph::WARNING_CIRCLE),
    }
}

/// Coloured message box with icon (warnings, errors).
pub fn banner(ui: &mut Ui, tone: Tone, text: &str) {
    let pal = theme::palette(ui.ctx());
    let (fg, bg, icon) = tone_style(ui.ctx(), tone);
    let resp = egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.45)))
        .corner_radius(R_CARD)
        .inner_margin(Margin { left: 14, right: 10, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).color(fg).size(14.0));
                ui.add(egui::Label::new(RichText::new(text).color(pal.text)).wrap());
            });
        })
        .response;
    // accent bar on the left edge
    let r = resp.rect;
    ui.painter().rect_filled(
        Rect::from_min_max(r.left_top(), pos2(r.left() + 3.0, r.bottom())),
        CornerRadius { nw: R_CARD, sw: R_CARD, ne: 0, se: 0 },
        fg,
    );
}

/// Card frame for popups and overlays.
pub fn card_frame(ctx: &egui::Context) -> egui::Frame {
    let pal = theme::palette(ctx);
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0_f32, pal.stroke))
        .corner_radius(R_PANEL)
        .inner_margin(Margin::same(10))
        .shadow(ctx.style().visuals.popup_shadow)
}

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

pub mod icons {
    use super::Ink;
    use crate::params::{FrameShape, Hanger, Joint, Profile, Stand};
    use eframe::egui::{Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    fn fit(r: Rect, w: f32, h: f32) -> Rect {
        Rect::from_center_size(r.center(), vec2(w.min(r.width()), h.min(r.height())))
    }

    /// Outline of a frame shape within `r`.
    fn outline(shape: FrameShape, r: Rect, k: f32) -> Vec<Pos2> {
        let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
        match shape {
            FrameShape::Rectangle => vec![pos2(x0, y0), pos2(x1, y0), pos2(x1, y1), pos2(x0, y1)],
            FrameShape::Octagon => {
                let c = k;
                vec![
                    pos2(x0 + c, y0),
                    pos2(x1 - c, y0),
                    pos2(x1, y0 + c),
                    pos2(x1, y1 - c),
                    pos2(x1 - c, y1),
                    pos2(x0 + c, y1),
                    pos2(x0, y1 - c),
                    pos2(x0, y0 + c),
                ]
            }
            FrameShape::Rounded => {
                let rr = k;
                let mut v = Vec::new();
                let corners = [
                    (pos2(x1 - rr, y0 + rr), -FRAC_PI_2),
                    (pos2(x1 - rr, y1 - rr), 0.0),
                    (pos2(x0 + rr, y1 - rr), FRAC_PI_2),
                    (pos2(x0 + rr, y0 + rr), PI),
                ];
                for (c, a0) in corners {
                    for i in 0..=6 {
                        let a = a0 + FRAC_PI_2 * i as f32 / 6.0;
                        v.push(c + vec2(a.cos(), a.sin()) * rr);
                    }
                }
                v
            }
            FrameShape::Oval => {
                let c = r.center();
                (0..40)
                    .map(|i| {
                        let a = TAU * i as f32 / 40.0;
                        c + vec2(a.cos() * r.width() / 2.0, a.sin() * r.height() / 2.0)
                    })
                    .collect()
            }
        }
    }

    pub fn shape(s: FrameShape) -> impl Fn(&Painter, Rect, &Ink) {
        move |p, r, ink| {
            let o = fit(r, 22.0, 26.0);
            let i = o.shrink(5.5);
            let (ko, ki) = match s {
                FrameShape::Rounded => (7.0, 2.5),
                FrameShape::Octagon => (6.5, 2.5),
                _ => (0.0, 0.0),
            };
            p.add(Shape::convex_polygon(outline(s, o, ko), ink.fill, Stroke::new(1.5_f32, ink.fg)));
            p.add(Shape::convex_polygon(outline(s, i, ki), ink.hole, Stroke::new(1.2_f32, ink.fg)));
        }
    }

    /// Cross-section of the rail (front up, outer edge left, rebate bottom
    /// right); the profiled front outer edge is top left.
    pub fn profile(pr: Profile) -> impl Fn(&Painter, Rect, &Ink) {
        move |p, r, ink| {
            let b = fit(r, 30.0, 20.0);
            let (x0, y0, x1, y1) = (b.left(), b.top(), b.right(), b.bottom());
            let (nx, ny) = (x1 - 11.0, y1 - 7.0); // corner of the rebate
            let k = 9.0;
            let mut edge = vec![];
            match pr {
                Profile::Flat => edge.push(pos2(x0, y0)),
                Profile::Chamfer => {
                    edge.push(pos2(x0, y0 + k));
                    edge.push(pos2(x0 + k, y0));
                }
                Profile::Round => {
                    let c = pos2(x0 + k, y0 + k);
                    for i in 0..=8 {
                        let a = PI + FRAC_PI_2 * i as f32 / 8.0;
                        edge.push(c + vec2(a.cos(), a.sin()) * k);
                    }
                }
            }
            // fill: upper part (with the profile) and lower left part
            let mut upper = vec![pos2(x0, ny)];
            upper.extend(edge.iter().copied());
            upper.extend([pos2(x1, y0), pos2(x1, ny)]);
            p.add(Shape::convex_polygon(upper, ink.fill, Stroke::NONE));
            p.rect_filled(Rect::from_min_max(pos2(x0, ny), pos2(nx, y1)), 0.0, ink.fill);
            let mut outline = vec![pos2(x0, y1)];
            outline.extend(edge);
            outline.extend([pos2(x1, y0), pos2(x1, ny), pos2(nx, ny), pos2(nx, y1)]);
            p.add(Shape::closed_line(outline, Stroke::new(1.5_f32, ink.fg)));
        }
    }

    fn none(p: &Painter, r: Rect, ink: &Ink) {
        let c = r.center();
        let rad = 8.0;
        p.circle_stroke(c, rad, Stroke::new(1.5_f32, ink.fg));
        let d = vec2(1.0, -1.0).normalized() * rad;
        p.line_segment([c - d, c + d], Stroke::new(1.5_f32, ink.fg));
    }

    pub fn hanger(h: Hanger) -> impl Fn(&Painter, Rect, &Ink) {
        move |p, r, ink| match h {
            Hanger::None => none(p, r, ink),
            Hanger::Keyhole => {
                let b = fit(r, 26.0, 22.0);
                p.rect(b, 2.0, ink.fill, Stroke::new(1.5_f32, ink.fg), eframe::egui::StrokeKind::Inside);
                let c = b.center() + vec2(0.0, -2.5);
                p.circle_filled(c, 3.5, ink.fg);
                p.rect_filled(Rect::from_min_max(c + vec2(-1.5, 0.0), c + vec2(1.5, 8.0)), 1.0, ink.fg);
            }
        }
    }

    pub fn stand(s: Stand) -> impl Fn(&Painter, Rect, &Ink) {
        move |p, r, ink| match s {
            Stand::None => none(p, r, ink),
            Stand::BackLegs => {
                let b = fit(r, 28.0, 24.0);
                let ground = b.bottom();
                p.line_segment(
                    [pos2(b.left(), ground), pos2(b.right(), ground)],
                    Stroke::new(1.0_f32, ink.fg.gamma_multiply(0.6)),
                );
                // frame seen from the side, tilted back
                let a = pos2(b.left() + 6.0, ground);
                let t = pos2(b.left() + 12.0, b.top());
                p.line_segment([a, t], Stroke::new(4.0_f32, ink.fg));
                // leg from the back of the frame to the ground
                let m = a + (t - a) * 0.55 + vec2(2.0, 0.0);
                p.line_segment([m, pos2(b.right() - 3.0, ground)], Stroke::new(1.5_f32, ink.fg));
            }
        }
    }

    /// Corner of a mitred frame (two arms), optionally pulled apart along
    /// the mitre normal; returns the ends of the mitre line of the top arm.
    fn mitre_corner(p: &Painter, r: Rect, ink: &Ink, gap: f32) -> (Pos2, Pos2) {
        let b = fit(r, 28.0, 26.0);
        let t = 11.0;
        let (x0, y0, x1, y1) = (b.left(), b.top(), b.right(), b.bottom());
        let s = Stroke::new(1.5_f32, ink.fg);
        let n = vec2(1.0, -1.0).normalized() * gap / 2.0;
        p.add(Shape::convex_polygon(
            vec![pos2(x0, y0) + n, pos2(x1, y0) + n, pos2(x1, y0 + t) + n, pos2(x0 + t, y0 + t) + n],
            ink.fill,
            s,
        ));
        p.add(Shape::convex_polygon(
            vec![pos2(x0, y0) - n, pos2(x0 + t, y0 + t) - n, pos2(x0 + t, y1) - n, pos2(x0, y1) - n],
            ink.fill,
            s,
        ));
        (pos2(x0, y0), pos2(x0 + t, y0 + t))
    }

    pub fn joint(j: Joint) -> impl Fn(&Painter, Rect, &Ink) {
        move |p, r, ink| match j {
            Joint::Dovetail => {
                let b = fit(r, 30.0, 14.0);
                let s = Stroke::new(1.5_f32, ink.fg);
                p.rect(b, 1.0, ink.fill, s, eframe::egui::StrokeKind::Inside);
                let (m, t, bo, c) = (b.center().x - 4.0, b.top(), b.bottom(), b.center().y);
                p.add(Shape::line(
                    vec![
                        pos2(m, t),
                        pos2(m, c - 2.0),
                        pos2(m + 7.0, c - 5.0),
                        pos2(m + 7.0, c + 5.0),
                        pos2(m, c + 2.0),
                        pos2(m, bo),
                    ],
                    s,
                ));
            }
            Joint::HiddenKey => {
                let (a, b) = mitre_corner(p, r, ink, 0.0);
                let c = a + (b - a) * 0.55;
                let d = (b - a).normalized();
                let n = vec2(d.x, -d.y);
                let (len, wide, narrow) = (6.5, 3.6, 1.3);
                for sgn in [1.0, -1.0] {
                    p.add(Shape::convex_polygon(
                        vec![
                            c + n * len * sgn + d * wide,
                            c + n * len * sgn - d * wide,
                            c - d * narrow,
                            c + d * narrow,
                        ],
                        ink.fg,
                        Stroke::NONE,
                    ));
                }
            }
            Joint::Dowel => {
                // mitre pulled apart, pins bridging the gap
                let (a, b) = mitre_corner(p, r, ink, 5.0);
                let d = (b - a).normalized();
                let n = vec2(d.x, -d.y);
                for f in [0.35, 0.8] {
                    let c = a + (b - a) * f;
                    p.line_segment([c - n * 5.0, c + n * 5.0], Stroke::new(2.5_f32, ink.fg));
                }
            }
        }
    }
}
