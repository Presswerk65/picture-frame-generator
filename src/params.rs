//! All user-adjustable parameters.

use serde::{Deserialize, Serialize};

/// Language of the user interface, messages and instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::German];
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
        }
    }
    /// German if the system locale is German, English otherwise.
    pub fn from_system() -> Language {
        let lang = std::env::var("LC_ALL")
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var("LC_MESSAGES").ok().filter(|v| !v.is_empty()))
            .or_else(|| std::env::var("LANG").ok())
            .unwrap_or_default();
        if lang.starts_with("de") {
            Language::German
        } else {
            Language::English
        }
    }
}

/// Picks the text for the given language. Works for `&str` and `String`.
#[macro_export]
macro_rules! tr {
    ($lang:expr, $en:expr, $de:expr) => {
        if $lang == $crate::params::Language::German {
            $de
        } else {
            $en
        }
    };
}

/// Outline shape of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FrameShape {
    Rectangle,
    Rounded,
    Octagon,
    Oval,
}

impl FrameShape {
    pub const ALL: [FrameShape; 4] = [
        FrameShape::Rectangle,
        FrameShape::Rounded,
        FrameShape::Octagon,
        FrameShape::Oval,
    ];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            FrameShape::Rectangle => tr!(l, "Rectangular", "Rechteckig"),
            FrameShape::Rounded => tr!(l, "Rounded corners", "Abgerundete Ecken"),
            FrameShape::Octagon => tr!(l, "Octagonal", "Achteckig"),
            FrameShape::Oval => tr!(l, "Oval", "Oval"),
        }
    }
}

/// Profile of the front outer edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Profile {
    Flat,
    Chamfer,
    Round,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Flat, Profile::Chamfer, Profile::Round];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            Profile::Flat => tr!(l, "Flat (square)", "Flach (kantig)"),
            Profile::Chamfer => tr!(l, "45° chamfer", "Fase 45°"),
            Profile::Round => tr!(l, "Rounded", "Abgerundet"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Hanger {
    None,
    Keyhole,
    Sawtooth,
}

impl Hanger {
    pub const ALL: [Hanger; 3] = [Hanger::None, Hanger::Keyhole, Hanger::Sawtooth];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            Hanger::None => tr!(l, "None", "Keine"),
            Hanger::Keyhole => tr!(l, "Keyhole (integrated)", "Schlüsselloch (integriert)"),
            Hanger::Sawtooth => tr!(l, "Sawtooth hanger (integrated)", "Zackenaufhänger (integriert)"),
        }
    }
}

/// Which rails get a hanger: the short side (frame hangs in portrait), the
/// long side (landscape) or both (can be hung either way).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HangerSides {
    Short,
    Long,
    Both,
}

impl HangerSides {
    pub const ALL: [HangerSides; 3] = [HangerSides::Short, HangerSides::Long, HangerSides::Both];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            HangerSides::Short => tr!(l, "Short side (hangs portrait)", "Querseite (hängt hoch)"),
            HangerSides::Long => tr!(l, "Long side (hangs landscape)", "Längsseite (hängt quer)"),
            HangerSides::Both => tr!(l, "Long and short side", "Längs- und Querseite"),
        }
    }
    pub fn short(self) -> bool {
        self != HangerSides::Long
    }
    pub fn long(self) -> bool {
        self != HangerSides::Short
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stand {
    None,
    ClipOnFeet,
}

impl Stand {
    pub const ALL: [Stand; 2] = [Stand::None, Stand::ClipOnFeet];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            Stand::None => tr!(l, "No stand", "Kein Standfuss"),
            Stand::ClipOnFeet => tr!(l, "Clip-on feet", "Steckfüsse (aufsteckbar)"),
        }
    }
}

/// How the back panel is held in the frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum BackFix {
    /// Turn buttons on slotted pegs on the back of the frame (protrude 4.4 mm)
    TurnButtons,
    /// Turn buttons sunk into pockets, flush with the back (deeper frame)
    RecessedButtons,
    /// Spring tabs in the back panel snap into pockets in the rebate (flush, no extra parts)
    SnapTabs,
}

impl BackFix {
    pub const ALL: [BackFix; 3] = [BackFix::TurnButtons, BackFix::RecessedButtons, BackFix::SnapTabs];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            BackFix::TurnButtons => tr!(l, "Turn buttons (on top)", "Drehriegel (aufgesetzt)"),
            BackFix::RecessedButtons => tr!(l, "Turn buttons (recessed, flush)", "Drehriegel (versenkt, bündig)"),
            BackFix::SnapTabs => tr!(l, "Snap tabs (flush, no extra parts)", "Rastlaschen (bündig, ohne Zusatzteile)"),
        }
    }
    pub fn hint(self, l: Language) -> &'static str {
        match self {
            BackFix::TurnButtons => tr!(
                l,
                "Turn buttons snap onto pegs on the back of the frame and protrude 4.4 mm",
                "Drehriegel werden auf Zapfen an der Rahmenrückseite gesteckt und stehen 4.4 mm vor"
            ),
            BackFix::RecessedButtons => tr!(
                l,
                "The turn buttons sit in pockets – nothing protrudes, the frame gets 4.4 mm deeper",
                "Die Drehriegel liegen in Taschen – nichts steht vor, der Rahmen wird 4.4 mm tiefer"
            ),
            BackFix::SnapTabs => tr!(
                l,
                "Flexible tabs in the back panel snap into pockets in the rebate – completely flush, \
                 no extra parts. Release by pressing the tabs inwards through the slot.",
                "Federnde Laschen in der Rückwand rasten in Taschen im Falz ein – komplett bündig, \
                 keine Zusatzteile. Lösen durch Eindrücken der Laschen durch den Schlitz."
            ),
        }
    }
}

/// Surface texture pressed into the front of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Texture {
    None,
    Waves,
    Grooves,
    Knurl,
    Weave,
    Hexagons,
    Bricks,
    Dimples,
    Hammered,
    WoodGrain,
    Stucco,
    /// grey scale image (dark = deep)
    Image,
}

impl Texture {
    pub const ALL: [Texture; 12] = [
        Texture::None,
        Texture::Waves,
        Texture::Grooves,
        Texture::Knurl,
        Texture::Weave,
        Texture::Hexagons,
        Texture::Bricks,
        Texture::Dimples,
        Texture::Hammered,
        Texture::WoodGrain,
        Texture::Stucco,
        Texture::Image,
    ];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            Texture::None => tr!(l, "None (smooth)", "Keine (glatt)"),
            Texture::Waves => tr!(l, "Waves", "Wellen"),
            Texture::Grooves => tr!(l, "Grooves", "Rillen"),
            Texture::Knurl => tr!(l, "Knurl (diamonds)", "Rändel (Rauten)"),
            Texture::Weave => tr!(l, "Weave", "Gewebe"),
            Texture::Hexagons => tr!(l, "Honeycomb", "Waben"),
            Texture::Bricks => tr!(l, "Bricks", "Mauerwerk"),
            Texture::Dimples => tr!(l, "Dimples", "Noppen"),
            Texture::Hammered => tr!(l, "Hammered", "Hammerschlag"),
            Texture::WoodGrain => tr!(l, "Wood grain", "Holzmaserung"),
            Texture::Stucco => tr!(l, "Stucco (noise)", "Putz (Rauschen)"),
            Texture::Image => tr!(l, "Own image…", "Eigenes Bild…"),
        }
    }
}

/// How frame pieces are joined when the frame is split.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Joint {
    /// Dovetails at the centre of the sides
    Dovetail,
    /// 45° mitred corners with hidden bow-tie keys inserted from the back
    HiddenKey,
    /// 45° mitred corners with separate dowel pins inside the mitre faces
    Dowel,
}

impl Joint {
    pub const ALL: [Joint; 3] = [Joint::Dovetail, Joint::HiddenKey, Joint::Dowel];
    pub fn name(self, l: Language) -> &'static str {
        match self {
            Joint::Dovetail => tr!(l, "Dovetail (side centres)", "Schwalbenschwanz (Seitenmitte)"),
            Joint::HiddenKey => tr!(
                l,
                "Hidden key, 45° mitre",
                "Unsichtbare Steckverbindung, 45° Gehrung"
            ),
            Joint::Dowel => tr!(
                l,
                "Separate dowel pins, 45° mitre",
                "Separate Steckdübel, 45° Gehrung"
            ),
        }
    }
}

/// All dimensions in millimetres, angles in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    // Picture
    pub picture_width: f64,
    pub picture_height: f64,
    pub picture_thickness: f64,
    /// Glass or acrylic pane in front of the picture
    pub with_glass: bool,
    pub glass_thickness: f64,
    /// Clearance around the picture (per side)
    pub picture_clearance: f64,

    // Frame
    pub shape: FrameShape,
    pub corner_radius: f64,
    pub profile: Profile,
    pub profile_size: f64,
    /// Visible frame width (window edge to outer edge)
    pub frame_width: f64,
    /// How far the frame overlaps the picture at the front
    pub overlap: f64,
    pub front_wall: f64,
    pub inner_chamfer: f64,

    // Back panel
    pub back_panel_thickness: f64,
    /// How the back panel is held
    pub back_fix: BackFix,

    // Front texture
    pub texture: Texture,
    /// maximum depth pressed into the front
    pub texture_depth: f64,
    /// size of one pattern repeat (image: width of the image)
    pub texture_scale: f64,
    /// rotation of the pattern in degrees
    pub texture_rotation: f64,
    /// width of the smooth margin along the edges
    pub texture_border: f64,
    /// swap deep and flat parts
    pub texture_invert: bool,
    /// edge length of the texture mesh
    pub texture_resolution: f64,
    /// grey scale image for Texture::Image
    pub texture_image: String,

    // Hanging / stand
    pub hanger: Hanger,
    /// hangers per rail (1 or 2)
    pub hanger_count: u32,
    /// rails that get a hanger
    pub hanger_sides: HangerSides,
    pub stand: Stand,
    pub tilt: f64,

    // Printer
    pub bed_x: f64,
    pub bed_y: f64,
    /// Name of the selected printer preset (informational)
    pub printer: String,
    /// Joint type of the frame pieces
    pub joint: Joint,
    /// Split the frame even if it would fit on the bed
    pub always_split: bool,
    /// Clearance of the joints
    pub tolerance: f64,

    /// Language of messages and instructions
    pub language: Language,
}

impl Params {
    /// Effective glass thickness (0 without glass).
    pub fn glass(&self) -> f64 {
        if self.with_glass {
            self.glass_thickness.max(0.0)
        } else {
            0.0
        }
    }
}

impl Default for Params {
    fn default() -> Self {
        Params {
            picture_width: 100.0,
            picture_height: 150.0,
            picture_thickness: 0.5,
            with_glass: false,
            glass_thickness: 2.0,
            picture_clearance: 0.5,
            shape: FrameShape::Rectangle,
            corner_radius: 8.0,
            profile: Profile::Chamfer,
            profile_size: 3.0,
            frame_width: 25.0,
            overlap: 4.0,
            front_wall: 3.0,
            inner_chamfer: 1.0,
            back_panel_thickness: 2.4,
            hanger: Hanger::Keyhole,
            hanger_count: 1,
            hanger_sides: HangerSides::Short,
            back_fix: BackFix::SnapTabs,
            texture: Texture::None,
            texture_depth: 0.6,
            texture_scale: 5.0,
            texture_rotation: 0.0,
            texture_border: 1.5,
            texture_invert: false,
            texture_resolution: 0.4,
            texture_image: String::new(),
            stand: Stand::None,
            tilt: 15.0,
            bed_x: 220.0,
            bed_y: 220.0,
            printer: String::new(),
            joint: Joint::Dovetail,
            always_split: false,
            tolerance: 0.15,
            language: Language::English,
        }
    }
}

/// Common picture formats (width x height in mm, portrait).
pub const FORMATS: [(&str, f64, f64); 8] = [
    ("9 x 13 cm", 90.0, 130.0),
    ("10 x 15 cm", 100.0, 150.0),
    ("13 x 18 cm", 130.0, 180.0),
    ("15 x 20 cm", 150.0, 200.0),
    ("18 x 24 cm", 180.0, 240.0),
    ("20 x 30 cm", 200.0, 300.0),
    ("A5", 148.0, 210.0),
    ("A4", 210.0, 297.0),
];

/// Print bed presets (name, usable X, usable Y in mm). For printers with several
/// nozzles the area reachable by a single nozzle is used.
pub const PRINTERS: [(&str, f64, f64); 21] = [
    ("Prusa MINI / MINI+", 180.0, 180.0),
    ("Prusa i3 MK3S / MK3S+", 250.0, 210.0),
    ("Prusa MK3.5 / MK3.9", 250.0, 210.0),
    ("Prusa MK4 / MK4S", 250.0, 210.0),
    ("Prusa CORE One / CORE One+", 250.0, 220.0),
    ("Prusa CORE One+ with INDX", 248.0, 205.0),
    ("Prusa CORE One L", 300.0, 300.0),
    ("Prusa XL", 360.0, 360.0),
    ("Bambu Lab A1 mini", 180.0, 180.0),
    ("Bambu Lab A1", 256.0, 256.0),
    ("Bambu Lab P1P", 256.0, 256.0),
    ("Bambu Lab P1S", 256.0, 256.0),
    ("Bambu Lab P2S", 256.0, 256.0),
    ("Bambu Lab P3C", 256.0, 256.0),
    ("Bambu Lab X1 / X1C / X1E", 256.0, 256.0),
    ("Bambu Lab X2D", 256.0, 256.0),
    ("Bambu Lab H2D / H2D Pro", 325.0, 320.0),
    ("Bambu Lab H2S", 340.0, 320.0),
    ("Bambu Lab H2C", 305.0, 320.0),
    ("Bambu Lab H3C", 330.0, 320.0),
    ("Generic 220 x 220", 220.0, 220.0),
];
