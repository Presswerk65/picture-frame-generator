mod design;
mod export;
mod extrude;
mod gui;
mod mesh;
mod params;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Bilderrahmen-Generator: erzeugt 3D-druckbare, werkzeuglos steckbare
/// Bilderrahmen als STL.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    befehl: Option<Befehl>,
}

#[derive(Subcommand)]
enum Befehl {
    /// Grafische Oberfläche starten (Standard)
    Gui,
    /// STL-Dateien ohne Oberfläche erzeugen
    Export {
        /// Konfiguration als JSON (siehe `standard-konfig`); ohne Angabe Standardwerte
        #[arg(short, long)]
        konfig: Option<PathBuf>,
        /// Zielordner
        #[arg(short, long, default_value = "bilderrahmen_stl")]
        ausgabe: PathBuf,
        /// Bildbreite in mm (überschreibt Konfiguration)
        #[arg(long)]
        breite: Option<f64>,
        /// Bildhöhe in mm (überschreibt Konfiguration)
        #[arg(long)]
        hoehe: Option<f64>,
    },
    /// Standardkonfiguration als JSON ausgeben
    StandardKonfig,
}

fn main() {
    let cli = Cli::parse();
    match cli.befehl.unwrap_or(Befehl::Gui) {
        Befehl::Gui => {
            if let Err(e) = gui::run() {
                eprintln!("Fehler beim Starten der Oberfläche: {e}");
                std::process::exit(1);
            }
        }
        Befehl::StandardKonfig => {
            println!(
                "{}",
                serde_json::to_string_pretty(&params::Params::default()).unwrap()
            );
        }
        Befehl::Export {
            konfig,
            ausgabe,
            breite,
            hoehe,
        } => {
            let mut p = match konfig {
                Some(f) => {
                    let txt = std::fs::read_to_string(&f).unwrap_or_else(|e| {
                        eprintln!("Kann {} nicht lesen: {e}", f.display());
                        std::process::exit(1)
                    });
                    serde_json::from_str(&txt).unwrap_or_else(|e| {
                        eprintln!("Ungültige Konfiguration: {e}");
                        std::process::exit(1)
                    })
                }
                None => params::Params::default(),
            };
            if let Some(b) = breite {
                p.bild_breite = b;
            }
            if let Some(h) = hoehe {
                p.bild_hoehe = h;
            }
            match design::generate(&p) {
                Ok(d) => {
                    for w in &d.warnungen {
                        eprintln!("Warnung: {w}");
                    }
                    for i in &d.info {
                        println!("{i}");
                    }
                    match export::export(&d, &p, &ausgabe) {
                        Ok(files) => {
                            for f in files {
                                println!("geschrieben: {}", f.display());
                            }
                        }
                        Err(e) => {
                            eprintln!("Export fehlgeschlagen: {e}");
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Fehler: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
