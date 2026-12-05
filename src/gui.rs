//! Graphical user interface with parameters, 3D preview and export.

use crate::design::{self, Design};
use crate::export;
use crate::mesh::Mesh;
use crate::params::*;
use crate::tr;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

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
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}

struct Job {
    params: Params,
    rx: Receiver<(Result<Design, String>, f64)>,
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
    output_dir: String,
    status: String,
}

impl Default for App {
    fn default() -> Self {
        let output_dir = std::env::var("HOME")
            .map(|h| format!("{h}/picture_frame_stl"))
            .unwrap_or_else(|_| "picture_frame_stl".into());
        App {
            p: Params {
                language: Language::from_system(),
                ..Params::default()
            },
            result: None,
            result_params: None,
            job: None,
            gen_ms: 0.0,
            selected: 0,
            yaw: 0.5,
            pitch: 0.9,
            zoom: 1.0,
            show_assembly: false,
            output_dir,
            status: String::new(),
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

fn mm(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, tip: &str) {
    ui.label(label).on_hover_text(tip);
    ui.add(
        egui::DragValue::new(v)
            .range(range)
            .speed(0.1)
            .max_decimals(2)
            .suffix(" mm"),
    )
    .on_hover_text(tip);
    ui.end_row();
}

impl App {
    fn parameter_ui(&mut self, ui: &mut egui::Ui) {
        let l = self.p.language;
        let p = &mut self.p;

        ui.horizontal(|ui| {
            ui.label("🌐");
            for lang in Language::ALL {
                ui.selectable_value(&mut p.language, lang, lang.name());
            }
        });
        ui.separator();

        ui.heading(tr!(l, "Picture", "Bild"));
        egui::Grid::new("picture").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tr!(l, "Format", "Format"));
            egui::ComboBox::from_id_salt("format")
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
                        if ui.selectable_label(false, f.0).clicked() {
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
            ui.end_row();
            mm(ui, tr!(l, "Width", "Breite"), &mut p.picture_width, 30.0..=1000.0, tr!(l, "Picture width (horizontal, as hung)", "Bildbreite (horizontal, wie aufgehängt)"));
            mm(ui, tr!(l, "Height", "Höhe"), &mut p.picture_height, 30.0..=1000.0, tr!(l, "Picture height (vertical, as hung)", "Bildhöhe (vertikal, wie aufgehängt)"));
            ui.label("");
            if ui.button(tr!(l, "⟲ Swap portrait/landscape", "⟲ Hoch-/Querformat tauschen")).clicked() {
                std::mem::swap(&mut p.picture_width, &mut p.picture_height);
            }
            ui.end_row();
            mm(ui, tr!(l, "Picture thickness", "Bilddicke"), &mut p.picture_thickness, 0.0..=10.0, tr!(l, "Thickness of the photo/paper (incl. mat, if any)", "Dicke von Foto/Papier (evtl. inkl. Passepartout)"));
            mm(ui, tr!(l, "Glass/acrylic", "Glas/Acryl"), &mut p.glass_thickness, 0.0..=6.0, tr!(l, "Thickness of the glass or acrylic pane, 0 = none", "Dicke der Glas- oder Acrylglasscheibe, 0 = ohne Scheibe"));
            mm(ui, tr!(l, "Clearance", "Spiel ums Bild"), &mut p.picture_clearance, 0.0..=3.0, tr!(l, "Gap between picture edge and rebate (per side)", "Luft zwischen Bildkante und Falz (pro Seite)"));
        });

        ui.add_space(8.0);
        ui.heading(tr!(l, "Frame", "Rahmen"));
        egui::Grid::new("frame").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tr!(l, "Shape", "Form"));
            egui::ComboBox::from_id_salt("shape")
                .selected_text(p.shape.name(l))
                .show_ui(ui, |ui| {
                    for f in FrameShape::ALL {
                        ui.selectable_value(&mut p.shape, f, f.name(l));
                    }
                });
            ui.end_row();
            if p.shape == FrameShape::Rounded {
                mm(ui, tr!(l, "Corner radius", "Eckradius"), &mut p.corner_radius, 1.0..=200.0, tr!(l, "Radius of the outer corners", "Radius der äusseren Ecken"));
            }
            ui.label(tr!(l, "Profile", "Profil"));
            egui::ComboBox::from_id_salt("profile")
                .selected_text(p.profile.name(l))
                .show_ui(ui, |ui| {
                    for f in Profile::ALL {
                        ui.selectable_value(&mut p.profile, f, f.name(l));
                    }
                });
            ui.end_row();
            if p.profile != Profile::Flat {
                mm(ui, tr!(l, "Profile size", "Profilgrösse"), &mut p.profile_size, 0.5..=15.0, tr!(l, "Size of the chamfer or rounding on the front outer edge", "Grösse der Fase bzw. Rundung an der vorderen Aussenkante"));
            }
            mm(ui, tr!(l, "Frame width", "Rahmenbreite"), &mut p.frame_width, 10.0..=120.0, tr!(l, "Visible width from the window edge to the outer edge", "Sichtbare Breite von der Fensterkante bis zur Aussenkante"));
            mm(ui, tr!(l, "Picture overlap", "Bildüberdeckung"), &mut p.overlap, 1.5..=40.0, tr!(l, "How far the frame covers the picture at the front", "Wie weit der Rahmen vorne über das Bild greift"));
            mm(ui, tr!(l, "Front wall", "Vorderwand"), &mut p.front_wall, 1.2..=10.0, tr!(l, "Material thickness in front of the glass/picture", "Materialstärke vor dem Glas/Bild"));
            mm(ui, tr!(l, "Inner chamfer", "Innenfase"), &mut p.inner_chamfer, 0.0..=5.0, tr!(l, "45° chamfer on the window edge, 0 = none", "45°-Fase an der Fensterkante, 0 = keine"));
            mm(ui, tr!(l, "Back panel", "Rückwand"), &mut p.back_panel_thickness, 1.2..=6.0, tr!(l, "Thickness of the printed back panel", "Dicke der gedruckten Rückwand"));
            ui.label(tr!(l, "Back panel fixing", "Rückwandbefestigung"));
            egui::ComboBox::from_id_salt("back_fix")
                .selected_text(p.back_fix.name(l))
                .show_ui(ui, |ui| {
                    for f in BackFix::ALL {
                        ui.selectable_value(&mut p.back_fix, f, f.name(l))
                            .on_hover_text(f.hint(l));
                    }
                })
                .response
                .on_hover_text(p.back_fix.hint(l));
            ui.end_row();
        });

        ui.add_space(8.0);
        ui.heading(tr!(l, "Hanging & stand", "Aufhängung & Standfuss"));
        egui::Grid::new("hang").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tr!(l, "Hanger", "Aufhängung"));
            egui::ComboBox::from_id_salt("hanger")
                .selected_text(p.hanger.name(l))
                .show_ui(ui, |ui| {
                    for f in Hanger::ALL {
                        ui.selectable_value(&mut p.hanger, f, f.name(l));
                    }
                });
            ui.end_row();
            ui.label(tr!(l, "Stand", "Standfuss"));
            egui::ComboBox::from_id_salt("stand")
                .selected_text(p.stand.name(l))
                .show_ui(ui, |ui| {
                    for f in Stand::ALL {
                        ui.selectable_value(&mut p.stand, f, f.name(l));
                    }
                });
            ui.end_row();
            if p.stand != Stand::None {
                ui.label(tr!(l, "Tilt", "Neigung"));
                ui.add(egui::Slider::new(&mut p.tilt, 5.0..=30.0).suffix("°"));
                ui.end_row();
            }
        });

        ui.add_space(8.0);
        ui.heading(tr!(l, "3D printer", "3D-Drucker"));
        egui::Grid::new("printer").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tr!(l, "Printer", "Drucker"));
            egui::ComboBox::from_id_salt("printer")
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
                .width(230.0)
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
            ui.end_row();
            mm(ui, tr!(l, "Bed X", "Druckbett X"), &mut p.bed_x, 80.0..=1000.0, tr!(l, "Usable width of the print bed", "Nutzbare Breite des Druckbetts"));
            mm(ui, tr!(l, "Bed Y", "Druckbett Y"), &mut p.bed_y, 80.0..=1000.0, tr!(l, "Usable depth of the print bed", "Nutzbare Tiefe des Druckbetts"));
            ui.label(tr!(l, "Joint type", "Verbindungsart")).on_hover_text(tr!(
                l,
                "How the frame pieces are joined if the frame has to be split",
                "Wie die Rahmenteile verbunden werden, wenn der Rahmen geteilt werden muss"
            ));
            egui::ComboBox::from_id_salt("joint")
                .selected_text(p.joint.name(l))
                .show_ui(ui, |ui| {
                    for f in Joint::ALL {
                        ui.selectable_value(&mut p.joint, f, f.name(l));
                    }
                });
            ui.end_row();
            ui.label("");
            ui.checkbox(
                &mut p.always_split,
                tr!(l, "Always split frame (4 pieces)", "Rahmen immer teilen (4 Teile)"),
            )
            .on_hover_text(tr!(
                l,
                "Split the frame into at least 4 pieces even if it would fit on the bed \
                 (dovetail: one per side centre, mitre joints: 4 bars)",
                "Rahmen auch dann in mindestens 4 Teile teilen, wenn er aufs Druckbett passen würde \
                 (Schwalbenschwanz: in den Seitenmitten, Gehrung: 4 Leisten)"
            ));
            ui.end_row();
            mm(ui, tr!(l, "Joint tolerance", "Passungsspiel"), &mut p.tolerance, 0.0..=1.0, tr!(l, "Clearance of the dovetail joints", "Spiel der Schwalbenschwanz-Steckverbindungen"));
        });
        ui.add_space(8.0);
        if ui.button(tr!(l, "Reset to defaults", "Standardwerte")).clicked() {
            *p = Params {
                language: l,
                ..Params::default()
            };
        }
    }

    fn update_design(&mut self, ctx: &egui::Context) {
        // collect a finished job
        if let Some(job) = &self.job {
            if let Ok((res, ms)) = job.rx.try_recv() {
                let job = self.job.take().unwrap();
                if let Ok(d) = &res {
                    if self.selected >= d.parts.len() {
                        self.selected = 0;
                    }
                }
                self.result = Some(res);
                self.result_params = Some(job.params);
                self.gen_ms = ms;
            }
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
            self.job = Some(Job { params, rx });
        }
    }

    fn preview(&mut self, ui: &mut egui::Ui, items: &[(&Mesh, [u8; 3])], show_bed: bool) {
        let size = ui.available_size();
        let (resp, painter) = ui.allocate_painter(size, Sense::drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 4.0, Color32::from_rgb(38, 41, 46));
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
        let c = [
            (lo[0] + hi[0]) / 2.0,
            (lo[1] + hi[1]) / 2.0,
            (lo[2] + hi[2]) / 2.0,
        ];
        let diag = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
            .sqrt()
            .max(1.0);
        let scale = rect.width().min(rect.height()) / diag as f32 * 0.95 * self.zoom;
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let center = rect.center();
        // model -> view: (right, up, depth)
        let xf = |v: [f64; 3]| -> [f32; 3] {
            let x = (v[0] - c[0]) as f32;
            let y = (v[1] - c[1]) as f32;
            let z = (v[2] - c[2]) as f32;
            let x1 = x * cy - y * sy;
            let y1 = x * sy + y * cy;
            let up = y1 * sp + z * cp;
            let depth = y1 * cp - z * sp;
            [x1, up, depth]
        };
        let to_screen = |v: [f32; 3]| Pos2::new(center.x + v[0] * scale, center.y - v[1] * scale);

        if show_bed {
            // outline of the print bed
            let bed = [
                [c[0] - self.p.bed_x / 2.0, c[1] - self.p.bed_y / 2.0, lo[2]],
                [c[0] + self.p.bed_x / 2.0, c[1] - self.p.bed_y / 2.0, lo[2]],
                [c[0] + self.p.bed_x / 2.0, c[1] + self.p.bed_y / 2.0, lo[2]],
                [c[0] - self.p.bed_x / 2.0, c[1] + self.p.bed_y / 2.0, lo[2]],
            ];
            let pts: Vec<Pos2> = bed.iter().map(|&v| to_screen(xf(v))).collect();
            for i in 0..4 {
                painter.line_segment(
                    [pts[i], pts[(i + 1) % 4]],
                    Stroke::new(1.0_f32, Color32::from_rgb(90, 95, 105)),
                );
            }
        }

        let light = {
            let l = [-0.4f32, 0.6, -0.7];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            [l[0] / n, l[1] / n, l[2] / n]
        };
        // (depth, screen points, colour)
        let mut tris: Vec<(f32, [Pos2; 3], Color32)> = Vec::new();
        let max_edge2 = (diag as f32 / 25.0).powi(2);
        for (mesh, base_col) in items {
            let tv: Vec<[f32; 3]> = mesh.vertices.iter().map(|&v| xf(v)).collect();
            for t in &mesh.triangles {
                let a = tv[t[0] as usize];
                let b = tv[t[1] as usize];
                let cc = tv[t[2] as usize];
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let w = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
                // the view space (right, up, depth) is left-handed
                let n = [
                    -(u[1] * w[2] - u[2] * w[1]),
                    -(u[2] * w[0] - u[0] * w[2]),
                    -(u[0] * w[1] - u[1] * w[0]),
                ];
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if len < 1e-12 {
                    continue;
                }
                let n = [n[0] / len, n[1] / len, n[2] / len];
                if n[2] > 0.0 {
                    continue; // back face
                }
                let shade =
                    0.3 + 0.7 * (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
                let col = Color32::from_rgb(
                    (base_col[0] as f32 * shade) as u8,
                    (base_col[1] as f32 * shade) as u8,
                    (base_col[2] as f32 * shade) as u8,
                );
                // split long triangles so the depth sort works across parts
                let mut stack = vec![(a, b, cc, 0u8)];
                while let Some((a, b, cc, lvl)) = stack.pop() {
                    let d2 = |p: [f32; 3], q: [f32; 3]| {
                        (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)
                    };
                    let (ab, bc, ca) = (d2(a, b), d2(b, cc), d2(cc, a));
                    let longest = ab.max(bc).max(ca);
                    if lvl < 8 && longest > max_edge2 {
                        let mid = |p: [f32; 3], q: [f32; 3]| {
                            [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0]
                        };
                        if longest == ab {
                            let m = mid(a, b);
                            stack.push((a, m, cc, lvl + 1));
                            stack.push((m, b, cc, lvl + 1));
                        } else if longest == bc {
                            let m = mid(b, cc);
                            stack.push((a, b, m, lvl + 1));
                            stack.push((a, m, cc, lvl + 1));
                        } else {
                            let m = mid(cc, a);
                            stack.push((a, b, m, lvl + 1));
                            stack.push((m, b, cc, lvl + 1));
                        }
                        continue;
                    }
                    let depth = (a[2] + b[2] + cc[2]) / 3.0;
                    tris.push((depth, [to_screen(a), to_screen(b), to_screen(cc)], col));
                }
            }
        }
        tris.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut m = egui::Mesh::default();
        for (_, pts, col) in tris {
            let base = m.vertices.len() as u32;
            for p in pts {
                m.colored_vertex(p, col);
            }
            m.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(m));
        painter.text(
            rect.left_bottom() + Vec2::new(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            {
                let ms = self.gen_ms;
                if show_bed {
                    tr!(
                        self.p.language,
                        format!("Drag: rotate   Scroll: zoom   (part shown in print orientation, generated in {ms:.0} ms)"),
                        format!("Ziehen: drehen   Mausrad: zoomen   (Teil in Druckposition, erzeugt in {ms:.0} ms)")
                    )
                } else {
                    tr!(
                        self.p.language,
                        format!("Drag: rotate   Scroll: zoom   (assembled frame, front facing up, generated in {ms:.0} ms)"),
                        format!("Ziehen: drehen   Mausrad: zoomen   (zusammengebauter Rahmen, Sichtseite oben, erzeugt in {ms:.0} ms)")
                    )
                }
            },
            egui::FontId::proportional(12.0),
            Color32::GRAY,
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_design(ctx);

        egui::SidePanel::left("parameters")
            .resizable(true)
            .default_width(330.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(6.0);
                    self.parameter_ui(ui);
                    ui.add_space(12.0);
                });
            });

        let l = self.p.language;
        egui::TopBottomPanel::bottom("export").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(tr!(l, "Output folder:", "Zielordner:"));
                ui.add(egui::TextEdit::singleline(&mut self.output_dir).desired_width(420.0));
                let ready = matches!(self.result, Some(Ok(_)))
                    && self.result_params.as_ref() == Some(&self.p);
                if ui
                    .add_enabled(ready, egui::Button::new(tr!(l, "💾  Export STL files", "💾  STL-Dateien exportieren")))
                    .clicked()
                {
                    if let Some(Ok(d)) = &self.result {
                        self.status =
                            match export::export(d, &self.p, std::path::Path::new(&self.output_dir)) {
                                Ok(f) => {
                                    let (n, dir) = (f.len(), &self.output_dir);
                                    tr!(
                                        l,
                                        format!("{n} files written to {dir}."),
                                        format!("{n} Dateien nach {dir} geschrieben.")
                                    )
                                }
                                Err(e) => tr!(
                                    l,
                                    format!("Export failed: {e}"),
                                    format!("Export fehlgeschlagen: {e}")
                                ),
                            };
                    }
                }
            });
            if !self.status.is_empty() {
                ui.label(&self.status);
            }
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(res) = &self.result else {
                ui.centered_and_justified(|ui| ui.spinner());
                return;
            };
            match res {
                Err(e) => {
                    ui.colored_label(Color32::from_rgb(240, 110, 100), format!("⚠ {e}"));
                }
                Ok(d) => {
                    for i in &d.info {
                        ui.label(format!("ℹ {i}"));
                    }
                    for w in &d.warnings {
                        ui.colored_label(Color32::from_rgb(240, 190, 90), format!("⚠ {w}"));
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.show_assembly,
                            tr!(l, "Complete frame", "Kompletter Rahmen"),
                        )
                        .on_hover_text(tr!(
                            l,
                            "Show all parts assembled (front facing up)",
                            "Alle Teile zusammengebaut anzeigen (Sichtseite oben)"
                        ));
                        ui.separator();
                        for (i, part) in d.parts.iter().enumerate() {
                            let (lo, hi) = part.mesh.bbox();
                            let txt = format!(
                                "{}  ({:.0}×{:.0}×{:.1})",
                                part.name,
                                hi[0] - lo[0],
                                hi[1] - lo[1],
                                hi[2] - lo[2]
                            );
                            if ui
                                .selectable_label(!self.show_assembly && self.selected == i, txt)
                                .clicked()
                            {
                                self.selected = i;
                                self.show_assembly = false;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            }
            if let Some(Ok(d)) = self.result.take() {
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
    }
}
