//! All user-adjustable parameters.

use serde::{Deserialize, Serialize};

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
    pub fn name(self) -> &'static str {
        match self {
            FrameShape::Rectangle => "Rectangular",
            FrameShape::Rounded => "Rounded corners",
            FrameShape::Octagon => "Octagonal",
            FrameShape::Oval => "Oval",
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
    pub fn name(self) -> &'static str {
        match self {
            Profile::Flat => "Flat (square)",
            Profile::Chamfer => "45° chamfer",
            Profile::Round => "Rounded",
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
    pub fn name(self) -> &'static str {
        match self {
            Hanger::None => "None",
            Hanger::Keyhole => "Keyhole (integrated)",
            Hanger::Sawtooth => "Sawtooth hanger (integrated)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stand {
    None,
    ClipOnFeet,
}

impl Stand {
    pub const ALL: [Stand; 2] = [Stand::None, Stand::ClipOnFeet];
    pub fn name(self) -> &'static str {
        match self {
            Stand::None => "No stand",
            Stand::ClipOnFeet => "Clip-on feet",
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

    // Hanging / stand
    pub hanger: Hanger,
    pub stand: Stand,
    pub tilt: f64,

    // Printer
    pub bed_x: f64,
    pub bed_y: f64,
    /// Clearance of the dovetail joints
    pub tolerance: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            picture_width: 100.0,
            picture_height: 150.0,
            picture_thickness: 0.5,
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
            stand: Stand::None,
            tilt: 15.0,
            bed_x: 220.0,
            bed_y: 220.0,
            tolerance: 0.15,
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
