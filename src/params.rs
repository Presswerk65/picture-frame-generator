//! Alle vom Benutzer einstellbaren Parameter.

use serde::{Deserialize, Serialize};

/// Grundform (Umriss) des Rahmens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Rahmenform {
    Rechteck,
    Abgerundet,
    Achteck,
    Oval,
}

impl Rahmenform {
    pub const ALLE: [Rahmenform; 4] = [
        Rahmenform::Rechteck,
        Rahmenform::Abgerundet,
        Rahmenform::Achteck,
        Rahmenform::Oval,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Rahmenform::Rechteck => "Rechteckig",
            Rahmenform::Abgerundet => "Abgerundete Ecken",
            Rahmenform::Achteck => "Achteckig",
            Rahmenform::Oval => "Oval",
        }
    }
}

/// Profil der vorderen Aussenkante.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Profil {
    Flach,
    Fase,
    Rund,
}

impl Profil {
    pub const ALLE: [Profil; 3] = [Profil::Flach, Profil::Fase, Profil::Rund];
    pub fn name(self) -> &'static str {
        match self {
            Profil::Flach => "Flach (kantig)",
            Profil::Fase => "Fase 45°",
            Profil::Rund => "Abgerundet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Aufhaengung {
    Keine,
    Schluesselloch,
    Zackenleiste,
}

impl Aufhaengung {
    pub const ALLE: [Aufhaengung; 3] = [
        Aufhaengung::Keine,
        Aufhaengung::Schluesselloch,
        Aufhaengung::Zackenleiste,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Aufhaengung::Keine => "Keine",
            Aufhaengung::Schluesselloch => "Schlüsselloch (integriert)",
            Aufhaengung::Zackenleiste => "Zackenaufhänger (integriert)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Standfuss {
    Keiner,
    Steckfuesse,
}

impl Standfuss {
    pub const ALLE: [Standfuss; 2] = [Standfuss::Keiner, Standfuss::Steckfuesse];
    pub fn name(self) -> &'static str {
        match self {
            Standfuss::Keiner => "Kein Standfuss",
            Standfuss::Steckfuesse => "Steckfüsse (aufsteckbar)",
        }
    }
}

/// Sämtliche Masse in Millimeter, Winkel in Grad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    // Bild
    pub bild_breite: f64,
    pub bild_hoehe: f64,
    pub bild_dicke: f64,
    pub glas_dicke: f64,
    /// Spiel rund um das Bild (pro Seite)
    pub bild_spiel: f64,

    // Rahmen
    pub form: Rahmenform,
    pub eckradius: f64,
    pub profil: Profil,
    pub profil_groesse: f64,
    /// Sichtbare Rahmenbreite (Fensterkante bis Aussenkante)
    pub rahmen_breite: f64,
    /// Wie weit der Rahmen das Bild vorne überdeckt
    pub ueberdeckung: f64,
    pub vorderwand: f64,
    pub innenfase: f64,

    // Rückwand
    pub rueckwand_dicke: f64,

    // Aufhängung / Standfuss
    pub aufhaengung: Aufhaengung,
    pub standfuss: Standfuss,
    pub neigung: f64,

    // Drucker
    pub druckbett_x: f64,
    pub druckbett_y: f64,
    /// Passungsspiel für Steckverbindungen
    pub toleranz: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            bild_breite: 100.0,
            bild_hoehe: 150.0,
            bild_dicke: 0.5,
            glas_dicke: 2.0,
            bild_spiel: 0.5,
            form: Rahmenform::Rechteck,
            eckradius: 8.0,
            profil: Profil::Fase,
            profil_groesse: 3.0,
            rahmen_breite: 25.0,
            ueberdeckung: 4.0,
            vorderwand: 3.0,
            innenfase: 1.0,
            rueckwand_dicke: 2.4,
            aufhaengung: Aufhaengung::Schluesselloch,
            standfuss: Standfuss::Keiner,
            neigung: 15.0,
            druckbett_x: 220.0,
            druckbett_y: 220.0,
            toleranz: 0.15,
        }
    }
}

/// Gängige Bildformate (Breite x Höhe in mm, Hochformat).
pub const FORMATE: [(&str, f64, f64); 8] = [
    ("9 x 13 cm", 90.0, 130.0),
    ("10 x 15 cm", 100.0, 150.0),
    ("13 x 18 cm", 130.0, 180.0),
    ("15 x 20 cm", 150.0, 200.0),
    ("18 x 24 cm", 180.0, 240.0),
    ("20 x 30 cm", 200.0, 300.0),
    ("A5", 148.0, 210.0),
    ("A4", 210.0, 297.0),
];
