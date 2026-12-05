//! Grafische Oberfläche mit Parametern, 3D-Vorschau und Export.

use crate::design::{self, Design};
use crate::export;
use crate::mesh::Mesh;
use crate::params::*;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1300.0, 850.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Bilderrahmen-Generator"),
        ..Default::default()
    };
    eframe::run_native(
        "Bilderrahmen-Generator",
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
    ergebnis: Option<Result<Design, String>>,
    ergebnis_params: Option<Params>,
    job: Option<Job>,
    dauer_ms: f64,
    auswahl: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    ausgabe: String,
    status: String,
}

impl Default for App {
    fn default() -> Self {
        let ausgabe = dirs_home()
            .map(|h| format!("{h}/bilderrahmen_stl"))
            .unwrap_or_else(|| "bilderrahmen_stl".into());
        App {
            p: Params::default(),
            ergebnis: None,
            ergebnis_params: None,
            job: None,
            dauer_ms: 0.0,
            auswahl: 0,
            yaw: 0.5,
            pitch: 0.9,
            zoom: 1.0,
            ausgabe,
            status: String::new(),
        }
    }
}

fn dirs_home() -> Option<String> {
    std::env::var("HOME").ok()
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
        let p = &mut self.p;

        ui.heading("Bild");
        egui::Grid::new("bild").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Format");
            egui::ComboBox::from_id_salt("format")
                .selected_text(
                    FORMATE
                        .iter()
                        .find(|f| {
                            (f.1 == p.bild_breite && f.2 == p.bild_hoehe)
                                || (f.2 == p.bild_breite && f.1 == p.bild_hoehe)
                        })
                        .map(|f| f.0)
                        .unwrap_or("Benutzerdefiniert"),
                )
                .show_ui(ui, |ui| {
                    for f in FORMATE {
                        if ui.selectable_label(false, f.0).clicked() {
                            let quer = p.bild_breite > p.bild_hoehe;
                            if quer {
                                p.bild_breite = f.2;
                                p.bild_hoehe = f.1;
                            } else {
                                p.bild_breite = f.1;
                                p.bild_hoehe = f.2;
                            }
                        }
                    }
                });
            ui.end_row();
            mm(ui, "Breite", &mut p.bild_breite, 30.0..=1000.0, "Bildbreite (horizontal, wie aufgehängt)");
            mm(ui, "Höhe", &mut p.bild_hoehe, 30.0..=1000.0, "Bildhöhe (vertikal, wie aufgehängt)");
            ui.label("");
            if ui.button("⟲ Hoch-/Querformat tauschen").clicked() {
                std::mem::swap(&mut p.bild_breite, &mut p.bild_hoehe);
            }
            ui.end_row();
            mm(ui, "Bilddicke", &mut p.bild_dicke, 0.0..=10.0, "Dicke von Foto/Papier (evtl. inkl. Passepartout)");
            mm(ui, "Glas/Acryl", &mut p.glas_dicke, 0.0..=6.0, "Dicke der Glas- oder Acrylglasscheibe, 0 = ohne Scheibe");
            mm(ui, "Spiel ums Bild", &mut p.bild_spiel, 0.0..=3.0, "Luft zwischen Bildkante und Falz (pro Seite)");
        });

        ui.add_space(8.0);
        ui.heading("Rahmen");
        egui::Grid::new("rahmen").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Form");
            egui::ComboBox::from_id_salt("form")
                .selected_text(p.form.name())
                .show_ui(ui, |ui| {
                    for f in Rahmenform::ALLE {
                        ui.selectable_value(&mut p.form, f, f.name());
                    }
                });
            ui.end_row();
            if p.form == Rahmenform::Abgerundet {
                mm(ui, "Eckradius", &mut p.eckradius, 1.0..=200.0, "Radius der äusseren Ecken");
            }
            ui.label("Profil");
            egui::ComboBox::from_id_salt("profil")
                .selected_text(p.profil.name())
                .show_ui(ui, |ui| {
                    for f in Profil::ALLE {
                        ui.selectable_value(&mut p.profil, f, f.name());
                    }
                });
            ui.end_row();
            if p.profil != Profil::Flach {
                mm(ui, "Profilgrösse", &mut p.profil_groesse, 0.5..=15.0, "Grösse der Fase bzw. Rundung an der vorderen Aussenkante");
            }
            mm(ui, "Rahmenbreite", &mut p.rahmen_breite, 10.0..=120.0, "Sichtbare Breite von der Fensterkante bis zur Aussenkante");
            mm(ui, "Bildüberdeckung", &mut p.ueberdeckung, 1.5..=40.0, "Wie weit der Rahmen vorne über das Bild greift");
            mm(ui, "Vorderwand", &mut p.vorderwand, 1.2..=10.0, "Materialstärke vor dem Glas/Bild");
            mm(ui, "Innenfase", &mut p.innenfase, 0.0..=5.0, "45°-Fase an der Fensterkante, 0 = keine");
            mm(ui, "Rückwand", &mut p.rueckwand_dicke, 1.2..=6.0, "Dicke der gedruckten Rückwand");
        });

        ui.add_space(8.0);
        ui.heading("Aufhängung & Standfuss");
        egui::Grid::new("auf").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Aufhängung");
            egui::ComboBox::from_id_salt("aufh")
                .selected_text(p.aufhaengung.name())
                .show_ui(ui, |ui| {
                    for f in Aufhaengung::ALLE {
                        ui.selectable_value(&mut p.aufhaengung, f, f.name());
                    }
                });
            ui.end_row();
            ui.label("Standfuss");
            egui::ComboBox::from_id_salt("fuss")
                .selected_text(p.standfuss.name())
                .show_ui(ui, |ui| {
                    for f in Standfuss::ALLE {
                        ui.selectable_value(&mut p.standfuss, f, f.name());
                    }
                });
            ui.end_row();
            if p.standfuss != Standfuss::Keiner {
                ui.label("Neigung");
                ui.add(egui::Slider::new(&mut p.neigung, 5.0..=30.0).suffix("°"));
                ui.end_row();
            }
        });

        ui.add_space(8.0);
        ui.heading("3D-Drucker");
        egui::Grid::new("druck").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            mm(ui, "Druckbett X", &mut p.druckbett_x, 80.0..=1000.0, "Nutzbare Breite des Druckbetts");
            mm(ui, "Druckbett Y", &mut p.druckbett_y, 80.0..=1000.0, "Nutzbare Tiefe des Druckbetts");
            mm(ui, "Passungsspiel", &mut p.toleranz, 0.0..=1.0, "Spiel der Schwalbenschwanz-Steckverbindungen");
        });
        ui.add_space(8.0);
        if ui.button("Standardwerte").clicked() {
            *p = Params::default();
        }
    }

    fn aktualisieren(&mut self, ctx: &egui::Context) {
        // fertigen Job abholen
        if let Some(job) = &self.job {
            if let Ok((res, ms)) = job.rx.try_recv() {
                let job = self.job.take().unwrap();
                if let Ok(d) = &res {
                    if self.auswahl >= d.parts.len() {
                        self.auswahl = 0;
                    }
                }
                self.ergebnis = Some(res);
                self.ergebnis_params = Some(job.params);
                self.dauer_ms = ms;
            }
        }
        // neuen Job starten, wenn sich Parameter geändert haben
        let aktuell = self.ergebnis_params.as_ref() == Some(&self.p);
        if !aktuell && self.job.is_none() {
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

    fn vorschau(&mut self, ui: &mut egui::Ui, mesh: &Mesh) {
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

        let (lo, hi) = mesh.bbox();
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
        // Modell -> Ansicht: (rechts, oben, Tiefe)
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

        // Druckbett andeuten
        let bett = [
            [c[0] - self.p.druckbett_x / 2.0, c[1] - self.p.druckbett_y / 2.0, lo[2]],
            [c[0] + self.p.druckbett_x / 2.0, c[1] - self.p.druckbett_y / 2.0, lo[2]],
            [c[0] + self.p.druckbett_x / 2.0, c[1] + self.p.druckbett_y / 2.0, lo[2]],
            [c[0] - self.p.druckbett_x / 2.0, c[1] + self.p.druckbett_y / 2.0, lo[2]],
        ];
        let pts: Vec<Pos2> = bett.iter().map(|&v| to_screen(xf(v))).collect();
        for i in 0..4 {
            painter.line_segment(
                [pts[i], pts[(i + 1) % 4]],
                Stroke::new(1.0_f32, Color32::from_rgb(90, 95, 105)),
            );
        }

        let tv: Vec<[f32; 3]> = mesh.vertices.iter().map(|&v| xf(v)).collect();
        let mut tris: Vec<(f32, usize, f32)> = Vec::with_capacity(mesh.triangles.len());
        let light = {
            let l = [-0.4f32, 0.6, -0.7];
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            [l[0] / n, l[1] / n, l[2] / n]
        };
        for (i, t) in mesh.triangles.iter().enumerate() {
            let a = tv[t[0] as usize];
            let b = tv[t[1] as usize];
            let cc = tv[t[2] as usize];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let w = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
            // Normale im Ansichtsraum (rechts, oben, Tiefe) ist linkshändig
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
                continue; // Rückseite
            }
            let shade = 0.3 + 0.7 * (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
            let depth = (a[2] + b[2] + cc[2]) / 3.0;
            tris.push((depth, i, shade));
        }
        tris.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut m = egui::Mesh::default();
        let basis = [222.0f32, 168.0, 96.0];
        for (_, i, shade) in tris {
            let t = mesh.triangles[i];
            let col = Color32::from_rgb(
                (basis[0] * shade) as u8,
                (basis[1] * shade) as u8,
                (basis[2] * shade) as u8,
            );
            let base = m.vertices.len() as u32;
            for k in 0..3 {
                m.colored_vertex(to_screen(tv[t[k] as usize]), col);
            }
            m.add_triangle(base, base + 1, base + 2);
        }
        painter.add(egui::Shape::mesh(m));
        painter.text(
            rect.left_bottom() + Vec2::new(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "Ziehen: drehen   Mausrad: zoomen   (Teil liegt in Druckposition)",
            egui::FontId::proportional(12.0),
            Color32::GRAY,
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.aktualisieren(ctx);

        egui::SidePanel::left("parameter")
            .resizable(true)
            .default_width(330.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(6.0);
                    self.parameter_ui(ui);
                    ui.add_space(12.0);
                });
            });

        egui::TopBottomPanel::bottom("export").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Zielordner:");
                ui.add(egui::TextEdit::singleline(&mut self.ausgabe).desired_width(420.0));
                let bereit = matches!(self.ergebnis, Some(Ok(_)))
                    && self.ergebnis_params.as_ref() == Some(&self.p);
                if ui
                    .add_enabled(bereit, egui::Button::new("💾  STL-Dateien exportieren"))
                    .clicked()
                {
                    if let Some(Ok(d)) = &self.ergebnis {
                        self.status = match export::export(d, &self.p, std::path::Path::new(&self.ausgabe)) {
                            Ok(f) => format!("{} Dateien nach {} geschrieben.", f.len(), self.ausgabe),
                            Err(e) => format!("Export fehlgeschlagen: {e}"),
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
            let Some(res) = &self.ergebnis else {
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
                    for w in &d.warnungen {
                        ui.colored_label(Color32::from_rgb(240, 190, 90), format!("⚠ {w}"));
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (i, part) in d.parts.iter().enumerate() {
                            let (lo, hi) = part.mesh.bbox();
                            let txt = format!(
                                "{}  ({:.0}×{:.0}×{:.1})",
                                part.name,
                                hi[0] - lo[0],
                                hi[1] - lo[1],
                                hi[2] - lo[2]
                            );
                            if ui.selectable_label(self.auswahl == i, txt).clicked() {
                                self.auswahl = i;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            }
            let mesh = match &self.ergebnis {
                Some(Ok(d)) => d.parts.get(self.auswahl).map(|p| p.mesh.clone()),
                _ => None,
            };
            if let Some(mesh) = mesh {
                self.vorschau(ui, &mesh);
            }
            if self.job.is_some() {
                ctx.request_repaint();
            }
        });
    }
}
