//! Construction of all parts of the picture frame.
//!
//! Coordinates: x to the right (rear view), y up, z = print direction.
//! The frame is printed face down (z = 0 is the front), the back panel sits
//! flush in the rebate and is held by turn buttons that snap onto slotted pegs.

use crate::extrude::{build_mesh, Layer, P2};
use crate::mesh::Mesh;
use crate::params::*;
use crate::tr;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Fixed design dimensions
// ---------------------------------------------------------------------------

/// Snap pegs for the turn buttons
const PEG_R: f64 = 3.0;
const PEG_HEAD_R: f64 = 3.45;
const PEG_TIP_R: f64 = 2.6;
const PEG_SLOT: f64 = 1.4;
const PEG_HEAD_H: f64 = 1.6;
/// Distance of the peg centre from the rebate edge
const PEG_OFFSET: f64 = 5.0;

/// Turn buttons
const BUTTON_THICKNESS: f64 = 2.5;
const BUTTON_R: f64 = 5.0;
const BUTTON_LENGTH: f64 = 12.0;
const BUTTON_HOLE_R: f64 = 3.2;

/// Keyhole
const KH_HEAD_R: f64 = 4.0;
const KH_SHANK_R: f64 = 1.75;
const KH_TRAVEL: f64 = 8.0;
const KH_LIP: f64 = 1.2;
const KH_POCKET: f64 = 2.6;

/// Sawtooth hanger
const ST_LIP: f64 = 1.6;
const ST_POCKET: f64 = 3.0;
const ST_OPENING_H: f64 = 11.0;
const ST_TOOTH_H: f64 = 2.0;
const ST_HEAD_ROOM: f64 = 3.5;

const WALL: f64 = 1.2;
const BED_MARGIN: f64 = 4.0;

// ---------------------------------------------------------------------------
// Result
// ---------------------------------------------------------------------------

pub struct Part {
    pub name: String,
    pub file: String,
    pub mesh: Mesh,
}

pub struct Design {
    pub parts: Vec<Part>,
    pub warnings: Vec<String>,
    pub info: Vec<String>,
    pub instructions: String,
}

// ---------------------------------------------------------------------------
// 2D outlines
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Outline {
    Rect,
    Rounded(f64),
    Octagon(f64),
    Ellipse,
}

/// Quarter contour from (a+off, 0) to (0, b+off), counter-clockwise.
/// The number of points does not depend on `off` (needed for slopes).
fn quarter(o: Outline, a: f64, b: f64, off: f64) -> Vec<P2> {
    match o {
        Outline::Rect => vec![[a + off, 0.0], [a + off, b + off], [0.0, b + off]],
        Outline::Rounded(r) => {
            let rr = (r + off).max(0.4);
            let (cx, cy) = (a - r, b - r);
            let n = 12;
            let mut v = vec![[a + off, 0.0]];
            for i in 0..=n {
                let t = FRAC_PI_2 * i as f64 / n as f64;
                v.push([cx + rr * t.cos(), cy + rr * t.sin()]);
            }
            v.push([0.0, b + off]);
            v
        }
        Outline::Octagon(c) => {
            let k = off * (2f64.sqrt() - 1.0);
            vec![
                [a + off, 0.0],
                [a + off, b - c + k],
                [a - c + k, b + off],
                [0.0, b + off],
            ]
        }
        Outline::Ellipse => {
            let n = 24;
            (0..=n)
                .map(|i| {
                    let t = FRAC_PI_2 * i as f64 / n as f64;
                    [(a + off) * t.cos(), (b + off) * t.sin()]
                })
                .collect()
        }
    }
}

/// Quarter k (0: +x→+y, 1: +y→−x, 2: −x→−y, 3: −y→+x)
fn quarter_k(q: &[P2], k: usize) -> Vec<P2> {
    match k % 4 {
        0 => q.to_vec(),
        1 => q.iter().rev().map(|p| [-p[0], p[1]]).collect(),
        2 => q.iter().map(|p| [-p[0], -p[1]]).collect(),
        _ => q.iter().rev().map(|p| [p[0], -p[1]]).collect(),
    }
}

fn chain(q: &[P2], k0: usize, k1: usize) -> Vec<P2> {
    let mut v: Vec<P2> = Vec::new();
    for k in k0..k1 {
        let part = quarter_k(q, k);
        let skip = if v.is_empty() { 0 } else { 1 };
        v.extend_from_slice(&part[skip..]);
    }
    v
}

fn full_ring(q: &[P2]) -> Vec<P2> {
    let mut v = chain(q, 0, 4);
    v.pop(); // end point = start point
    v
}

fn y_at_x(q: &[P2], x: f64) -> f64 {
    let x = x.abs();
    let mut best = f64::NEG_INFINITY;
    for w in q.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
        if x < lo - 1e-9 || x > hi + 1e-9 {
            continue;
        }
        let y = if (b[0] - a[0]).abs() < 1e-12 {
            a[1].max(b[1])
        } else {
            a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1])
        };
        best = best.max(y);
    }
    if best.is_finite() {
        best
    } else {
        0.0
    }
}

fn circle(c: P2, r: f64, n: usize) -> Vec<P2> {
    (0..n)
        .map(|i| {
            let t = TAU * i as f64 / n as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin()]
        })
        .collect()
}

fn rev(mut r: Vec<P2>) -> Vec<P2> {
    r.reverse();
    r
}

// ---------------------------------------------------------------------------
// Dovetail joints and splitting
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Dovetail {
    s_c: f64,
    neck: f64,
    head: f64,
    length: f64,
    clearance: f64,
}

fn axis(k: usize) -> (P2, P2) {
    match k % 4 {
        0 => ([1.0, 0.0], [0.0, 1.0]),
        1 => ([0.0, 1.0], [-1.0, 0.0]),
        2 => ([-1.0, 0.0], [0.0, -1.0]),
        _ => ([0.0, -1.0], [1.0, 0.0]),
    }
}

fn dovetail_points(k: usize, d: &Dovetail, tab: bool) -> Vec<P2> {
    let (u, t) = axis(k);
    let p = |s: f64, q: f64| [s * u[0] + q * t[0], s * u[1] + q * t[1]];
    if tab {
        // from outside to inside
        vec![
            p(d.s_c + d.neck / 2.0, 0.0),
            p(d.s_c + d.head / 2.0, d.length),
            p(d.s_c - d.head / 2.0, d.length),
            p(d.s_c - d.neck / 2.0, 0.0),
        ]
    } else {
        // socket, from inside to outside
        let c = d.clearance;
        vec![
            p(d.s_c - d.neck / 2.0 - c, 0.0),
            p(d.s_c - d.head / 2.0 - c, d.length + c),
            p(d.s_c + d.head / 2.0 + c, d.length + c),
            p(d.s_c + d.neck / 2.0 + c, 0.0),
        ]
    }
}

/// Contours of a piece covering quarters k0..k1.
fn piece_rings(
    outer: &[P2],
    inner: Option<&[P2]>,
    k0: usize,
    k1: usize,
    dovetails: &[Dovetail; 4],
) -> Vec<Vec<P2>> {
    if k1 - k0 == 4 {
        let mut rs = vec![full_ring(outer)];
        if let Some(i) = inner {
            rs.push(rev(full_ring(i)));
        }
        return rs;
    }
    let mut ring = chain(outer, k0, k1);
    ring.extend(dovetail_points(k1, &dovetails[k1 % 4], true));
    match inner {
        Some(i) => ring.extend(rev(chain(i, k0, k1))),
        None => ring.push([0.0, 0.0]),
    }
    ring.extend(dovetail_points(k0, &dovetails[k0 % 4], false));
    vec![ring]
}

fn piece_contains(k0: usize, k1: usize, p: P2) -> bool {
    let mut a = p[1].atan2(p[0]);
    if a < 0.0 {
        a += TAU;
    }
    let q = ((a / FRAC_PI_2).floor() as usize).min(3);
    (q + 4 - k0 % 4) % 4 < k1 - k0
}

fn piece_name(k0: usize, k1: usize, l: Language) -> &'static str {
    // x points right in the rear view => left when seen from the front
    match (k0 % 4, k1 - k0) {
        (_, 4) => "",
        (3, 2) => tr!(l, "left (front view)", "links (von vorne)"),
        (1, 2) => tr!(l, "right (front view)", "rechts (von vorne)"),
        (0, 2) => tr!(l, "top", "oben"),
        (2, 2) => tr!(l, "bottom", "unten"),
        (0, 1) => tr!(l, "top left (front view)", "oben links (von vorne)"),
        (1, 1) => tr!(l, "top right (front view)", "oben rechts (von vorne)"),
        (2, 1) => tr!(l, "bottom right (front view)", "unten rechts (von vorne)"),
        _ => tr!(l, "bottom left (front view)", "unten links (von vorne)"),
    }
}

const SPLITS: [&[(usize, usize)]; 4] = [
    &[(0, 4)],
    &[(3, 5), (1, 3)],
    &[(0, 2), (2, 4)],
    &[(0, 1), (1, 2), (2, 3), (3, 4)],
];

fn cut_axes(pieces: &[(usize, usize)]) -> [bool; 4] {
    let mut s = [false; 4];
    if pieces.len() > 1 {
        for &(k0, _) in pieces {
            s[k0 % 4] = true;
        }
    }
    s
}

fn bbox2(rings: &[Vec<P2>]) -> (f64, f64) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for r in rings {
        for p in r {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    (hi[0] - lo[0], hi[1] - lo[1])
}

fn fits(p: &Params, w: f64, h: f64) -> bool {
    let (bx, by) = (p.bed_x - BED_MARGIN, p.bed_y - BED_MARGIN);
    (w <= bx && h <= by) || (w <= by && h <= bx)
}

// ---------------------------------------------------------------------------
// Hanging features
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum HangerFeature {
    Keyhole { cx: f64, yb: f64, yt: f64 },
    Sawtooth { cx: f64, y0: f64, y1: f64, len: f64 },
}

impl HangerFeature {
    fn center(&self) -> P2 {
        match *self {
            HangerFeature::Keyhole { cx, yb, yt } => [cx, (yb + yt) / 2.0],
            HangerFeature::Sawtooth { cx, y0, y1, .. } => [cx, (y0 + y1) / 2.0],
        }
    }
    fn half_width(&self) -> f64 {
        match *self {
            HangerFeature::Keyhole { .. } => KH_HEAD_R,
            HangerFeature::Sawtooth { len, .. } => len / 2.0 + 2.5,
        }
    }
    fn depth(&self) -> f64 {
        match self {
            HangerFeature::Keyhole { .. } => KH_LIP + (KH_HEAD_R - KH_SHANK_R) + KH_POCKET,
            HangerFeature::Sawtooth { .. } => ST_LIP + ST_POCKET,
        }
    }
    fn z_planes(&self, d: f64) -> Vec<f64> {
        match self {
            HangerFeature::Keyhole { .. } => {
                let chamfer = KH_HEAD_R - KH_SHANK_R;
                let zp1 = d - KH_LIP - chamfer;
                let mut v = vec![d - self.depth(), d - KH_LIP];
                for i in 0..3 {
                    v.push(zp1 + chamfer * i as f64 / 3.0);
                }
                v
            }
            HangerFeature::Sawtooth { .. } => vec![d - self.depth(), d - ST_LIP],
        }
    }
    /// Hole contour (CCW) at height z inside the layer whose mid height is zm.
    fn ring(&self, d: f64, z: f64, zm: f64) -> Option<Vec<P2>> {
        if zm < d - self.depth() {
            return None;
        }
        match *self {
            HangerFeature::Keyhole { cx, yb, yt } => {
                let chamfer = KH_HEAD_R - KH_SHANK_R;
                let zp1 = d - KH_LIP - chamfer;
                let r = if zm < zp1 {
                    KH_HEAD_R
                } else if zm < d - KH_LIP {
                    (KH_HEAD_R - (z - zp1)).clamp(KH_SHANK_R, KH_HEAD_R)
                } else {
                    KH_SHANK_R
                };
                Some(keyhole(cx, yb, yt, r))
            }
            HangerFeature::Sawtooth { cx, y0, y1, len } => {
                if zm < d - ST_LIP {
                    let hw = len / 2.0 + 2.5;
                    let yt = y1 + ST_HEAD_ROOM;
                    Some(vec![[cx - hw, y0], [cx + hw, y0], [cx + hw, yt], [cx - hw, yt]])
                } else {
                    let (x0, x1) = (cx - len / 2.0, cx + len / 2.0);
                    let n = ((len / 5.0).floor() as usize).max(2);
                    let pitch = len / n as f64;
                    let mut v = vec![[x0, y0], [x1, y0], [x1, y1 - ST_TOOTH_H]];
                    for i in 0..n {
                        v.push([x1 - (i as f64 + 0.5) * pitch, y1]);
                        if i + 1 < n {
                            v.push([x1 - (i + 1) as f64 * pitch, y1 - ST_TOOTH_H]);
                        }
                    }
                    v.push([x0, y1 - ST_TOOTH_H]);
                    Some(v)
                }
            }
        }
    }
}

/// Keyhole contour: entry circle (radius KH_HEAD_R) at the bottom, slot of
/// radius r towards the top. For r = KH_HEAD_R this is the pocket (stadium).
fn keyhole(cx: f64, yb: f64, yt: f64, r: f64) -> Vec<P2> {
    let big = KH_HEAD_R;
    let mut v = Vec::new();
    let nt = 10;
    for i in 0..=nt {
        let t = PI * i as f64 / nt as f64;
        v.push([cx + r * t.cos(), yt + r * t.sin()]);
    }
    let h = (big * big - r * r).max(0.0).sqrt();
    let p1 = h.atan2(-r);
    let p2 = h.atan2(r) + TAU;
    let ne = 16;
    for i in 0..=ne {
        let t = p1 + (p2 - p1) * i as f64 / ne as f64;
        v.push([cx + big * t.cos(), yb + big * t.sin()]);
    }
    v
}

// ---------------------------------------------------------------------------
// Individual parts
// ---------------------------------------------------------------------------

/// The two halves of a slotted peg.
fn d_shape(c: P2, r: f64, n: usize) -> Vec<Vec<P2>> {
    let a = (PEG_SLOT / 2.0 / r).acos();
    let arc = |from: f64| -> Vec<P2> {
        (0..=n)
            .map(|i| {
                let t = from - a + 2.0 * a * i as f64 / n as f64;
                [c[0] + r * t.cos(), c[1] + r * t.sin()]
            })
            .collect()
    };
    vec![arc(0.0), arc(PI)]
}

fn peg_layers(c: P2, d: f64) -> Vec<Layer> {
    let h1 = BUTTON_THICKNESS + 0.3;
    vec![
        Layer::prism(d, d + h1, d_shape(c, PEG_R, 8)),
        Layer {
            z0: d + h1,
            z1: d + h1 + PEG_HEAD_H,
            rings0: d_shape(c, PEG_HEAD_R, 8),
            rings1: d_shape(c, PEG_TIP_R, 8),
        },
    ]
}

fn turn_button_mesh() -> Mesh {
    let n = 16;
    let mut outer = Vec::new();
    for i in 0..=n {
        let t = -FRAC_PI_2 + PI * i as f64 / n as f64;
        outer.push([BUTTON_LENGTH + BUTTON_R * t.cos(), BUTTON_R * t.sin()]);
    }
    for i in 0..=n {
        let t = FRAC_PI_2 + PI * i as f64 / n as f64;
        outer.push([BUTTON_R * t.cos(), BUTTON_R * t.sin()]);
    }
    let chamfer = 0.4; // counters "elephant's foot" in the bore
    let hole = |r: f64| rev(circle([0.0, 0.0], r, 24));
    build_mesh(&[
        Layer {
            z0: 0.0,
            z1: chamfer,
            rings0: vec![outer.clone(), hole(BUTTON_HOLE_R + chamfer)],
            rings1: vec![outer.clone(), hole(BUTTON_HOLE_R)],
        },
        Layer::prism(chamfer, BUTTON_THICKNESS, vec![outer, hole(BUTTON_HOLE_R)]),
    ])
}

/// Side profile of a clip-on foot (u = backwards, v = up).
fn foot_profile(frame_depth: f64, tilt_deg: f64, frame_height: f64) -> Vec<Vec<P2>> {
    use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
    let th = tilt_deg.to_radians();
    let hw = frame_depth / 2.0 + 0.2;
    let wt = 3.0;
    let ds = 10.0;
    let hb = (hw * th.sin() + 2.0).max(4.0);
    let e = [th.sin(), th.cos()];
    let n = [th.cos(), -th.sin()];
    let rect = |a0: f64, a1: f64, b0: f64, b1: f64| -> Polygon<f64> {
        let p = |a: f64, b: f64| Coord {
            x: a * e[0] + b * n[0],
            y: hb + a * e[1] + b * n[1],
        };
        Polygon::new(
            LineString::from(vec![p(a0, b0), p(a0, b1), p(a1, b1), p(a1, b0), p(a0, b0)]),
            vec![],
        )
    };
    let axis_rect = |x0: f64, x1: f64, y0: f64, y1: f64| -> Polygon<f64> {
        Polygon::new(
            LineString::from(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]),
            vec![],
        )
    };
    let u_front = -(hw + wt) * th.cos() - 12.0;
    let u_back = (frame_height / 2.0 * th.sin() + 18.0).max(35.0);
    let base = axis_rect(u_front, u_back, 0.0, hb);
    let holder = rect(-2.0 * hb - 4.0, ds, -hw - wt, hw + wt);
    let slot = rect(0.0, ds + 30.0, -hw, hw);
    let body = MultiPolygon::new(vec![base]).union(&MultiPolygon::new(vec![holder]));
    let body = body.intersection(&MultiPolygon::new(vec![axis_rect(
        -1000.0, 1000.0, 0.0, 1000.0,
    )]));
    let body = body.difference(&MultiPolygon::new(vec![slot]));
    let mut rings = Vec::new();
    for poly in body.0 {
        let to_ring = |ls: &LineString<f64>| -> Vec<P2> {
            let mut v: Vec<P2> = ls.0.iter().map(|c| [c.x, c.y]).collect();
            if v.len() > 1 && v.first() == v.last() {
                v.pop();
            }
            v
        };
        let area = |r: &Vec<P2>| -> f64 {
            let n = r.len();
            (0..n)
                .map(|i| r[i][0] * r[(i + 1) % n][1] - r[(i + 1) % n][0] * r[i][1])
                .sum::<f64>()
                / 2.0
        };
        let mut ext = to_ring(poly.exterior());
        if area(&ext) < 0.0 {
            ext.reverse();
        }
        rings.push(ext);
        for hole in poly.interiors() {
            let mut h = to_ring(hole);
            if area(&h) > 0.0 {
                h.reverse();
            }
            rings.push(h);
        }
    }
    rings
}

// ---------------------------------------------------------------------------
// Main function
// ---------------------------------------------------------------------------

/// Derived dimensions (half sizes).
struct Dims {
    /// rebate
    ar: f64,
    br: f64,
    /// window
    aw: f64,
    bw: f64,
    /// outer
    ao: f64,
    bo: f64,
    front: f64,
    depth: f64,
    inner_chamfer: f64,
    outer: Outline,
    inner: Outline,
    profile: Vec<(f64, f64)>, // (z, inset)
}

impl Dims {
    fn inset(&self, z: f64) -> f64 {
        let p = &self.profile;
        if p.is_empty() || z >= p.last().unwrap().0 {
            return 0.0;
        }
        for w in p.windows(2) {
            if z >= w[0].0 && z <= w[1].0 {
                let t = (z - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + t * (w[1].1 - w[0].1);
            }
        }
        p[0].1
    }
}

pub fn generate(p: &Params) -> Result<Design, String> {
    let l = p.language;
    let mut warnings = Vec::new();
    let mut info = Vec::new();

    if p.picture_width < 30.0 || p.picture_height < 30.0 {
        return Err(tr!(l, "The picture must be at least 30 x 30 mm.", "Das Bild muss mindestens 30 x 30 mm gross sein.").into());
    }
    if p.overlap < 1.5 {
        return Err(tr!(l, "The picture overlap must be at least 1.5 mm.", "Die Bildüberdeckung muss mindestens 1.5 mm betragen.").into());
    }
    if p.overlap > p.picture_width.min(p.picture_height) / 4.0 {
        return Err(tr!(l, "The picture overlap is too large for this picture size.", "Die Bildüberdeckung ist zu gross für dieses Bildformat.").into());
    }
    let rebate_width = p.frame_width - p.overlap - p.picture_clearance;
    if rebate_width < 13.0 {
        let min = 13.0 + p.overlap + p.picture_clearance;
        return Err(tr!(
            l,
            format!(
                "Frame too narrow: the frame width must be at least {min:.1} mm \
                 (room for the turn button pegs behind the picture)."
            ),
            format!(
                "Rahmen zu schmal: Die Rahmenbreite muss mindestens {min:.1} mm betragen \
                 (Platz für die Drehriegel-Zapfen hinter dem Bild)."
            )
        ));
    }
    if p.front_wall < 1.2 || p.back_panel_thickness < 1.2 {
        return Err(tr!(l, "Front wall and back panel must be at least 1.2 mm thick.", "Vorderwand und Rückwand müssen mindestens 1.2 mm dick sein.").into());
    }
    if p.tolerance < 0.0 || p.tolerance > 1.0 {
        return Err(tr!(l, "The tolerance must be between 0 and 1 mm.", "Die Toleranz muss zwischen 0 und 1 mm liegen.").into());
    }

    let ar = p.picture_width / 2.0 + p.picture_clearance;
    let br = p.picture_height / 2.0 + p.picture_clearance;
    let aw = p.picture_width / 2.0 - p.overlap;
    let bw = p.picture_height / 2.0 - p.overlap;
    let ao = aw + p.frame_width;
    let bo = bw + p.frame_width;

    let outer = match p.shape {
        FrameShape::Rectangle => Outline::Rect,
        FrameShape::Rounded => Outline::Rounded(
            p.corner_radius
                .clamp(1.0, (ao.min(bo) - 1.0).min(rebate_width + p.overlap)),
        ),
        FrameShape::Octagon => {
            let max_c = 2.0 * rebate_width - 4.5;
            Outline::Octagon(p.frame_width.min(max_c))
        }
        FrameShape::Oval => Outline::Ellipse,
    };
    let inner = if p.shape == FrameShape::Oval {
        Outline::Ellipse
    } else {
        Outline::Rect
    };
    if p.shape == FrameShape::Oval {
        info.push(tr!(l, "Oval frame: cut the picture (and glass) to an oval.", "Ovaler Rahmen: Bild (und Glas) oval zuschneiden.").into());
    }

    let mut front = p.front_wall;
    let rebate_depth =
        p.glass_thickness.max(0.0) + p.picture_thickness.max(0.0) + p.back_panel_thickness + 0.2;

    // Hanger: minimum depth
    let hanger_depth = match p.hanger {
        Hanger::None => 0.0,
        Hanger::Keyhole => KH_LIP + (KH_HEAD_R - KH_SHANK_R) + KH_POCKET + 1.2,
        Hanger::Sawtooth => ST_LIP + ST_POCKET + 1.2,
    };
    if front + rebate_depth < hanger_depth {
        let new = hanger_depth - rebate_depth;
        info.push(tr!(
            l,
            format!("Front wall increased to {new:.1} mm to make room for the hanger."),
            format!("Vorderwand auf {new:.1} mm verstärkt, damit die Aufhängung Platz hat.")
        ));
        front = new;
    }
    let depth = front + rebate_depth;

    // Profile
    let max_profile = (rebate_width - 4.0).min(depth - 1.0).max(0.0);
    let ps = p.profile_size.clamp(0.0, max_profile);
    if p.profile != Profile::Flat && ps + 1e-9 < p.profile_size {
        warnings.push(tr!(l, format!("Profile size limited to {ps:.1} mm."), format!("Profilgrösse auf {ps:.1} mm begrenzt.")));
    }
    let profile: Vec<(f64, f64)> = match p.profile {
        Profile::Flat => vec![],
        _ if ps < 0.2 => vec![],
        Profile::Chamfer => vec![(0.0, ps), (ps, 0.0)],
        Profile::Round => {
            // quarter round; its lower part is a 45° chamfer (printable without overhang)
            let r = ps;
            let k = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
            let mut v = vec![(0.0, 2.0 * k * r)];
            let n = 6;
            for i in 0..=n {
                let beta = PI / 4.0 * (1.0 - i as f64 / n as f64);
                v.push((r - r * beta.sin(), r - r * beta.cos()));
            }
            v
        }
    };
    let inner_chamfer = p
        .inner_chamfer
        .clamp(0.0, (front - 0.6).min(p.overlap - 0.5))
        .max(0.0);

    let m = Dims {
        ar,
        br,
        aw,
        bw,
        ao,
        bo,
        front,
        depth,
        inner_chamfer,
        outer,
        inner,
        profile,
    };
    let inset0 = m.inset(0.0);

    // ---------------- Splitting the frame ----------------
    let frame_dovetail = |k: usize| -> Dovetail {
        let s_in = if k % 2 == 0 { ar } else { br };
        let s_out = if k % 2 == 0 { ao } else { bo } - inset0;
        let usable = s_out - s_in - 3.0;
        let head = (usable - 2.0 * p.tolerance).max(4.0);
        Dovetail {
            s_c: (s_in + s_out) / 2.0,
            neck: head * 0.6,
            head,
            length: (head * 0.8).clamp(4.0, 10.0),
            clearance: p.tolerance,
        }
    };
    let frame_dovetails: [Dovetail; 4] = std::array::from_fn(frame_dovetail);

    let outer_q_max = quarter(outer, ao, bo, 0.0);
    let rebate_q = quarter(inner, ar, br, 0.0);
    let mut split = None;
    for s in SPLITS {
        let ok = s.iter().all(|&(k0, k1)| {
            let (w, h) = bbox2(&piece_rings(&outer_q_max, Some(&rebate_q), k0, k1, &frame_dovetails));
            fits(p, w, h)
        });
        if ok {
            split = Some(s);
            break;
        }
    }
    let Some(split) = split else {
        let (w, h) = (2.0 * ao, 2.0 * bo);
        return Err(tr!(
            l,
            format!("The frame ({w:.0} x {h:.0} mm) is too large for the print bed even in 4 pieces."),
            format!("Der Rahmen ({w:.0} x {h:.0} mm) ist auch in 4 Teilen zu gross für das Druckbett.")
        ));
    };
    let cuts = cut_axes(split);
    if split.len() > 1 {
        let n = split.len();
        info.push(tr!(
            l,
            format!("The frame is split into {n} pieces joined by dovetails."),
            format!("Der Rahmen wird in {n} Teile mit Schwalbenschwanz-Verbindungen geteilt.")
        ));
    }

    // ---------------- Feet (position) ----------------
    let foot_width;
    let mut foot_x: Vec<f64> = Vec::new();
    if p.stand == Stand::ClipOnFeet {
        let corner = match outer {
            Outline::Rect | Outline::Ellipse => 0.0,
            Outline::Rounded(r) => r,
            Outline::Octagon(c) => c,
        };
        let fw = 20.0;
        let fx = ao - corner - fw / 2.0 - 4.0;
        if matches!(outer, Outline::Ellipse) || fx < fw / 2.0 + 15.0 {
            foot_width = 30.0;
            foot_x.push(0.0);
        } else {
            foot_width = fw;
            foot_x.push(-fx);
            foot_x.push(fx);
        }
    } else {
        foot_width = 0.0;
    }

    // ---------------- Hanger (position) ----------------
    let mut hangers: Vec<HangerFeature> = Vec::new();
    if p.hanger != Hanger::None {
        let oq = &outer_q_max;
        let iq = &rebate_q;
        let two = cuts[1] || 2.0 * ao > 300.0;
        let xs: Vec<f64> = if two { vec![-ar / 2.0, ar / 2.0] } else { vec![0.0] };
        let mut ok = true;
        let mut new = Vec::new();
        for &cx in &xs {
            let (hw, height) = match p.hanger {
                Hanger::Keyhole => (KH_HEAD_R, KH_TRAVEL + 2.0 * KH_HEAD_R),
                _ => {
                    let len = if two { (ar * 0.3).min(30.0) } else { (ar * 0.6).min(50.0) };
                    (len / 2.0 + 2.5, ST_OPENING_H + ST_HEAD_ROOM)
                }
            };
            let samples: Vec<f64> = (0..=8)
                .map(|i| cx - hw - WALL + (2.0 * (hw + WALL)) * i as f64 / 8.0)
                .collect();
            let y_in = samples
                .iter()
                .map(|&x| y_at_x(iq, x))
                .fold(f64::NEG_INFINITY, f64::max);
            let y_out = samples
                .iter()
                .map(|&x| y_at_x(oq, x))
                .fold(f64::INFINITY, f64::min);
            if y_out - y_in < height + 2.0 * WALL {
                ok = false;
                break;
            }
            let yc = (y_in + y_out) / 2.0;
            new.push(match p.hanger {
                Hanger::Keyhole => HangerFeature::Keyhole {
                    cx,
                    yb: yc - KH_TRAVEL / 2.0,
                    yt: yc + KH_TRAVEL / 2.0,
                },
                _ => {
                    let len = 2.0 * (hw - 2.5);
                    let y0 = yc - height / 2.0;
                    HangerFeature::Sawtooth {
                        cx,
                        y0,
                        y1: y0 + ST_OPENING_H,
                        len,
                    }
                }
            });
        }
        if ok {
            hangers = new;
            let (n, name) = (hangers.len(), p.hanger.name(l));
            info.push(tr!(
                l,
                format!("Hanger: {n} x {name} in the top rail."),
                format!("Aufhängung: {n} x {name} in der oberen Leiste.")
            ));
        } else {
            warnings.push(
                tr!(
                    l,
                    "The top rail is too narrow for the selected hanger – \
                     please choose a wider frame. The hanger was omitted.",
                    "Die obere Rahmenleiste ist zu schmal für die gewählte Aufhängung – \
                     bitte Rahmen breiter wählen. Die Aufhängung wurde weggelassen."
                )
                .into(),
            );
        }
    }

    // ---------------- Pegs for the turn buttons ----------------
    let pegs = peg_positions(
        &m,
        &cuts,
        &frame_dovetails,
        &hangers,
        &foot_x,
        foot_width,
        l,
        &mut warnings,
    );

    // ---------------- Frame pieces ----------------
    let mut parts = Vec::new();
    for (pi, &(k0, k1)) in split.iter().enumerate() {
        let my_hangers: Vec<HangerFeature> = hangers
            .iter()
            .copied()
            .filter(|h| piece_contains(k0, k1, h.center()))
            .collect();
        let mut zs = vec![0.0, m.depth, m.front];
        if m.inner_chamfer > 0.0 {
            zs.push(m.inner_chamfer);
        }
        zs.extend(m.profile.iter().map(|x| x.0));
        for h in &my_hangers {
            zs.extend(h.z_planes(m.depth));
        }
        zs.retain(|&z| z >= 0.0 && z <= m.depth);
        zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

        let rings = |z: f64, zm: f64| -> Vec<Vec<P2>> {
            let oq = quarter(m.outer, m.ao, m.bo, -m.inset(z));
            let iq = if zm < m.front {
                quarter(m.inner, m.aw, m.bw, (m.inner_chamfer - z).max(0.0))
            } else {
                quarter(m.inner, m.ar, m.br, 0.0)
            };
            let mut rs = piece_rings(&oq, Some(&iq), k0, k1, &frame_dovetails);
            for h in &my_hangers {
                if let Some(r) = h.ring(m.depth, z, zm) {
                    rs.push(rev(r));
                }
            }
            rs
        };
        let mut layers = Vec::new();
        for w in zs.windows(2) {
            let (z0, z1) = (w[0], w[1]);
            let zm = (z0 + z1) / 2.0;
            layers.push(Layer {
                z0,
                z1,
                rings0: rings(z0, zm),
                rings1: rings(z1, zm),
            });
        }
        for c in pegs.iter().filter(|c| piece_contains(k0, k1, **c)) {
            layers.extend(peg_layers(*c, m.depth));
        }
        let mut mesh = build_mesh(&layers);
        mesh.center_on_bed();
        rotate_to_fit(p, &mut mesh);
        let single = split.len() == 1;
        parts.push(Part {
            name: if single {
                tr!(l, "Frame", "Rahmen").to_string()
            } else {
                let (n, pos) = (pi + 1, piece_name(k0, k1, l));
                tr!(l, format!("Frame piece {n} – {pos}"), format!("Rahmen Teil {n} – {pos}"))
            },
            file: if single {
                "frame.stl".into()
            } else {
                format!("frame_piece_{}.stl", pi + 1)
            },
            mesh,
        });
    }

    // ---------------- Back panel ----------------
    let ap = ar - 0.3;
    let bp = br - 0.3;
    let bp_q = quarter(inner, ap, bp, 0.0);
    let bp_dovetails: [Dovetail; 4] = std::array::from_fn(|k| {
        let s_out = if k % 2 == 0 { ap } else { bp };
        let head = (s_out * 0.35).min(14.0);
        Dovetail {
            s_c: s_out / 2.0,
            neck: head * 0.6,
            head,
            length: (head * 0.7).min(9.0),
            clearance: p.tolerance,
        }
    });
    let mut bp_split = None;
    for s in SPLITS {
        if s.iter().all(|&(k0, k1)| {
            let (w, h) = bbox2(&piece_rings(&bp_q, None, k0, k1, &bp_dovetails));
            fits(p, w, h)
        }) {
            bp_split = Some(s);
            break;
        }
    }
    let bp_split = bp_split.ok_or(tr!(l, "The back panel is too large for the print bed.", "Die Rückwand ist zu gross für das Druckbett."))?;
    for (pi, &(k0, k1)) in bp_split.iter().enumerate() {
        let rings = piece_rings(&bp_q, None, k0, k1, &bp_dovetails);
        let mut mesh = build_mesh(&[Layer::prism(0.0, p.back_panel_thickness, rings)]);
        mesh.center_on_bed();
        rotate_to_fit(p, &mut mesh);
        let (name, file) = if bp_split.len() == 1 {
            (tr!(l, "Back panel", "Rückwand").to_string(), "back_panel.stl".to_string())
        } else {
            (
                {
                    let (n, pos) = (pi + 1, piece_name(k0, k1, l));
                    tr!(l, format!("Back panel piece {n} – {pos}"), format!("Rückwand Teil {n} – {pos}"))
                },
                format!("back_panel_piece_{}.stl", pi + 1),
            )
        };
        parts.push(Part { name, file, mesh });
    }

    // ---------------- Turn buttons ----------------
    let button = turn_button_mesh();
    let mut button_plate = Mesh::default();
    let columns = 4usize;
    for i in 0..pegs.len() {
        let (r, c) = (i / columns, i % columns);
        button_plate.append(&button, [c as f64 * 22.0, r as f64 * 14.0, 0.0]);
    }
    button_plate.center_on_bed();
    parts.push(Part {
        name: tr!(l, format!("Turn buttons ({} pcs)", pegs.len()), format!("Drehriegel ({} Stück)", pegs.len())),
        file: "turn_buttons.stl".into(),
        mesh: button_plate,
    });

    // ---------------- Feet ----------------
    if !foot_x.is_empty() {
        let rings = foot_profile(m.depth, p.tilt.clamp(0.0, 35.0), 2.0 * m.bo);
        let foot = build_mesh(&[Layer::prism(0.0, foot_width, rings)]);
        let (lo, hi) = foot.bbox();
        let mut plate = Mesh::default();
        for i in 0..foot_x.len() {
            plate.append(&foot, [0.0, i as f64 * (hi[1] - lo[1] + 6.0), 0.0]);
        }
        plate.center_on_bed();
        parts.push(Part {
            name: tr!(l, format!("Stand feet ({} pcs)", foot_x.len()), format!("Standfüsse ({} Stück)", foot_x.len())),
            file: "stand_feet.stl".into(),
            mesh: plate,
        });
    }

    // Self check: all meshes must be closed
    for part in &parts {
        let open = part.mesh.open_edges();
        if open > 0 || part.mesh.volume() <= 0.0 {
            let name = &part.name;
            warnings.push(tr!(
                l,
                format!("Internal note: {name} has {open} open edges – let your slicer repair it."),
                format!("Interner Hinweis: {name} hat {open} offene Kanten – bitte im Slicer reparieren lassen.")
            ));
        }
    }

    // ---------------- Info ----------------
    let (ow, oh, dp, bt) = (2.0 * ao, 2.0 * bo, m.depth, BUTTON_THICKNESS + 0.3 + PEG_HEAD_H);
    info.insert(
        0,
        tr!(
            l,
            format!("Outer size {ow:.1} x {oh:.1} mm, depth {dp:.1} mm (+{bt:.1} mm turn buttons)"),
            format!("Aussenmass {ow:.1} x {oh:.1} mm, Tiefe {dp:.1} mm (+{bt:.1} mm Drehriegel)")
        ),
    );
    let (ww, wh, rw, rh) = (2.0 * aw, 2.0 * bw, 2.0 * ar, 2.0 * br);
    info.insert(
        1,
        tr!(
            l,
            format!("Visible window {ww:.1} x {wh:.1} mm, rebate {rw:.1} x {rh:.1} x {rebate_depth:.1} mm"),
            format!("Sichtausschnitt {ww:.1} x {wh:.1} mm, Falz {rw:.1} x {rh:.1} x {rebate_depth:.1} mm")
        ),
    );

    let instructions = instructions(
        p,
        &m,
        &parts,
        &pegs,
        split.len(),
        bp_split.len(),
        &hangers,
        foot_x.len(),
    );

    Ok(Design {
        parts,
        warnings,
        info,
        instructions,
    })
}

fn rotate_to_fit(p: &Params, mesh: &mut Mesh) {
    let (lo, hi) = mesh.bbox();
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    if w > p.bed_x - BED_MARGIN || h > p.bed_y - BED_MARGIN {
        mesh.rotate_z90();
        mesh.center_on_bed();
    }
}

#[allow(clippy::too_many_arguments)]
fn peg_positions(
    m: &Dims,
    cuts: &[bool; 4],
    dovetails: &[Dovetail; 4],
    hangers: &[HangerFeature],
    foot_x: &[f64],
    foot_width: f64,
    l: Language,
    warnings: &mut Vec<String>,
) -> Vec<P2> {
    let oval = matches!(m.inner, Outline::Ellipse);
    let d = PEG_OFFSET;
    let mut res = Vec::new();
    for k in 0..4usize {
        let half = if k % 2 == 0 { m.br } else { m.ar };
        let usable = if oval { half * 0.6 } else { half - 9.0 };
        let mut n = ((2.0 * half / 110.0).round() as usize).max(1);
        if cuts[k] && n % 2 == 1 {
            n += 1;
        }
        // keep-out zones along the side
        let mut blocked: Vec<(f64, f64)> = Vec::new();
        if cuts[k] {
            let l = dovetails[k].length + 9.0;
            blocked.push((-l, l));
        }
        if k == 1 {
            for h in hangers {
                let c = h.center()[0];
                let w = h.half_width() + BUTTON_R + 3.0;
                blocked.push((c - w, c + w));
            }
        }
        if k == 3 {
            for &fx in foot_x {
                let w = foot_width / 2.0 + BUTTON_R + 4.0;
                blocked.push((fx - w, fx + w));
            }
        }
        let free = |s: f64| s.abs() <= usable && blocked.iter().all(|&(a, b)| s < a || s > b);
        for i in 0..n {
            let s0 = (i as f64 + 0.5) / n as f64 * 2.0 * half - half;
            let mut found = None;
            for step in 0..200 {
                let delta = (step / 2) as f64 * 2.0 * if step % 2 == 0 { 1.0 } else { -1.0 };
                let s = s0 + delta;
                if free(s) {
                    found = Some(s);
                    break;
                }
            }
            let Some(s) = found else {
                warnings.push(tr!(l, "A turn button could not be placed.", "Ein Drehriegel konnte nicht platziert werden.").into());
                continue;
            };
            let (u, t) = axis(k);
            let pos = if oval {
                let (a, b) = (m.ar, m.br);
                let (x, y) = if k % 2 == 0 {
                    let y = s * t[1];
                    let x = u[0] * a * (1.0 - (y / b).powi(2)).max(0.0).sqrt();
                    (x, y)
                } else {
                    let x = s * t[0];
                    let y = u[1] * b * (1.0 - (x / a).powi(2)).max(0.0).sqrt();
                    (x, y)
                };
                let nrm = [x / (a * a), y / (b * b)];
                let l = (nrm[0] * nrm[0] + nrm[1] * nrm[1]).sqrt();
                [x + d * nrm[0] / l, y + d * nrm[1] / l]
            } else {
                let base = if k % 2 == 0 { m.ar } else { m.br };
                [u[0] * (base + d) + t[0] * s, u[1] * (base + d) + t[1] * s]
            };
            res.push(pos);
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn instructions(
    p: &Params,
    m: &Dims,
    parts: &[Part],
    pegs: &[P2],
    frame_pieces: usize,
    bp_pieces: usize,
    hangers: &[HangerFeature],
    feet: usize,
) -> String {
    let l = p.language;
    let mut s = String::new();
    s += tr!(
        l,
        "PICTURE FRAME – PRINTING AND ASSEMBLY INSTRUCTIONS\n\
         ==================================================\n\n",
        "BILDERRAHMEN – DRUCK- UND MONTAGEANLEITUNG\n\
         ==========================================\n\n"
    );
    let (pw, ph, shape, profile) = (
        p.picture_width,
        p.picture_height,
        p.shape.name(l),
        p.profile.name(l),
    );
    s += &tr!(
        l,
        format!("Picture: {pw:.0} x {ph:.0} mm   Shape: {shape}   Profile: {profile}\n"),
        format!("Bild: {pw:.0} x {ph:.0} mm   Form: {shape}   Profil: {profile}\n")
    );
    let (ow, oh, dp) = (2.0 * m.ao, 2.0 * m.bo, m.depth);
    s += &tr!(
        l,
        format!("Outer size: {ow:.1} x {oh:.1} mm, frame depth: {dp:.1} mm\n\n"),
        format!("Aussenmass: {ow:.1} x {oh:.1} mm, Rahmentiefe: {dp:.1} mm\n\n")
    );
    s += tr!(l, "FILES\n", "DATEIEN\n");
    for part in parts {
        let (lo, hi) = part.mesh.bbox();
        s += &format!(
            "  {:<24} {}  ({:.0} x {:.0} x {:.1} mm)\n",
            part.file,
            part.name,
            hi[0] - lo[0],
            hi[1] - lo[1],
            hi[2] - lo[2]
        );
    }
    s += tr!(
        l,
        "\nPRINTING\n\
         \x20 * All parts are already oriented for printing – no supports needed.\n\
         \x20 * The frame lies face down on the bed (smooth front).\n\
         \x20 * Recommended: PLA/PETG, 0.2 mm layer height, 3 perimeters, 15–20 % infill.\n\
         \x20 * Turn buttons and pegs: at least 3 perimeters, 100 % infill for the pegs.\n",
        "\nDRUCKEN\n\
         \x20 * Alle Teile sind bereits in Druckrichtung ausgerichtet – keine Stützen nötig.\n\
         \x20 * Der Rahmen liegt mit der Sichtseite auf dem Bett (glatte Front).\n\
         \x20 * Empfehlung: PLA/PETG, 0.2 mm Schichthöhe, 3 Perimeter, 15–20 % Infill.\n\
         \x20 * Drehriegel und Zapfen: mindestens 3 Perimeter, 100 % Infill für die Zapfen.\n"
    );
    if frame_pieces > 1 || bp_pieces > 1 {
        let t = p.tolerance;
        s += &tr!(
            l,
            format!(
                "  * Dovetail fit with {t:.2} mm clearance. If too tight, increase the tolerance \
                 or enable elephant's-foot compensation in your slicer.\n"
            ),
            format!(
                "  * Schwalbenschwanz-Passung mit {t:.2} mm Spiel. Bei zu strammem Sitz die \
                 Toleranz erhöhen oder die Elefantenfuss-Kompensation im Slicer aktivieren.\n"
            )
        );
    }
    s += tr!(
        l,
        "\nASSEMBLY (no tools, no glue)\n",
        "\nZUSAMMENBAU (ohne Werkzeug, ohne Kleber)\n"
    );
    let mut n = 1;
    if frame_pieces > 1 {
        s += &tr!(
            l,
            format!(
                "  {n}. Lay the frame pieces face down on a flat surface and push the dovetails \
                 together vertically from above.\n"
            ),
            format!(
                "  {n}. Rahmenteile mit der Sichtseite nach unten auf eine ebene Fläche legen und \
                 die Schwalbenschwänze von oben senkrecht ineinanderschieben.\n"
            )
        );
        n += 1;
    }
    if p.glass_thickness > 0.0 {
        let gt = p.glass_thickness;
        s += &tr!(
            l,
            format!("  {n}. Place the glass/acrylic ({pw:.0} x {ph:.0} mm, {gt:.1} mm) in the rebate.\n"),
            format!("  {n}. Glas/Acrylglas ({pw:.0} x {ph:.0} mm, {gt:.1} mm) in die Falz legen.\n")
        );
        n += 1;
    }
    s += &tr!(
        l,
        format!("  {n}. Insert the picture face down.\n"),
        format!("  {n}. Bild mit der Bildseite nach unten einlegen.\n")
    );
    n += 1;
    if bp_pieces > 1 {
        s += &tr!(
            l,
            format!("  {n}. Join the back panel pieces with their dovetails and lay them on the picture.\n"),
            format!("  {n}. Rückwandteile über die Schwalbenschwänze verbinden und auf das Bild legen.\n")
        );
    } else {
        s += &tr!(
            l,
            format!("  {n}. Lay the back panel on the picture (flush with the back of the frame).\n"),
            format!("  {n}. Rückwand auf das Bild legen (bündig mit der Rahmenrückseite).\n")
        );
    }
    n += 1;
    let np = pegs.len();
    s += &tr!(
        l,
        format!(
            "  {n}. Press the {np} turn buttons onto the slotted pegs until they snap in,\n\
             \x20    then turn them over the back panel. Turn them back to open.\n"
        ),
        format!(
            "  {n}. Die {np} Drehriegel mit dem Loch auf die geschlitzten Zapfen drücken, bis sie\n\
             \x20    einrasten, und über die Rückwand drehen. Zum Öffnen einfach zurückdrehen.\n"
        )
    );
    n += 1;
    if !hangers.is_empty() {
        let txt = match hangers[0] {
            HangerFeature::Keyhole { .. } => tr!(
                l,
                "Leave a nail or screw head (max. 7.5 mm head, max. 3.2 mm shank) \
                 protruding about 4 mm from the wall, insert it into the round opening \
                 and pull the frame down.",
                "Nagel- oder Schraubenkopf (max. 7.5 mm Kopf, max. 3.2 mm Schaft) \
                 ca. 4 mm aus der Wand stehen lassen, in die runde Öffnung stecken \
                 und den Rahmen nach unten ziehen."
            ),
            HangerFeature::Sawtooth { .. } => tr!(
                l,
                "Leave a nail protruding about 4–5 mm from the wall, guide the opening \
                 over it and let it rest in one of the teeth (pick a tooth to level the frame).",
                "Nagel ca. 4–5 mm aus der Wand stehen lassen, den Rahmen mit der Öffnung \
                 darüberführen und in einer Zacke einrasten lassen (über die Zackenwahl \
                 lässt sich der Rahmen ausrichten)."
            ),
        };
        let dist = m.ar;
        let more = if hangers.len() > 1 {
            tr!(
                l,
                format!(" Two hanging points, {dist:.0} mm apart."),
                format!(" Zwei Aufhängepunkte im Abstand von {dist:.0} mm.")
            )
        } else {
            String::new()
        };
        s += &tr!(
            l,
            format!("  {n}. Hanging: {txt}{more}\n"),
            format!("  {n}. Aufhängen: {txt}{more}\n")
        );
        n += 1;
    }
    if feet > 0 {
        let tilt = p.tilt;
        s += &tr!(
            l,
            format!(
                "  {n}. Standing: push the {feet} stand foot/feet onto the bottom rail from below \
                 (tilt {tilt:.0}°).\n"
            ),
            format!(
                "  {n}. Aufstellen: {feet} Standfuss/-füsse von unten auf die untere Rahmenleiste \
                 stecken (Neigung {tilt:.0}°).\n"
            )
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(p: &Params) -> Design {
        let d = generate(p).expect("design");
        for part in &d.parts {
            assert_eq!(part.mesh.open_edges(), 0, "{} is not closed", part.name);
            assert!(part.mesh.volume() > 0.0, "{} volume", part.name);
            let (lo, hi) = part.mesh.bbox();
            assert!(lo[2].abs() < 1e-9);
            let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
            assert!(
                w <= p.bed_x && h <= p.bed_y,
                "{} does not fit the bed: {w} x {h}",
                part.name
            );
        }
        d
    }

    #[test]
    fn default_design() {
        let d = check(&Params::default());
        assert_eq!(d.parts[0].name, "Frame");
        assert!(d.warnings.is_empty(), "{:?}", d.warnings);
    }

    #[test]
    fn german() {
        let d = check(&Params {
            language: Language::German,
            stand: Stand::ClipOnFeet,
            ..Params::default()
        });
        assert_eq!(d.parts[0].name, "Rahmen");
        assert!(d.instructions.contains("ZUSAMMENBAU"));
        assert!(d.info[0].starts_with("Aussenmass"));
    }

    #[test]
    fn all_variants() {
        for shape in FrameShape::ALL {
            for profile in Profile::ALL {
                for hanger in Hanger::ALL {
                    for stand in Stand::ALL {
                        let p = Params {
                            shape,
                            profile,
                            hanger,
                            stand,
                            ..Params::default()
                        };
                        check(&p);
                    }
                }
            }
        }
    }

    #[test]
    fn large_split() {
        for (w, h) in [(210.0, 150.0), (150.0, 210.0), (210.0, 297.0), (300.0, 200.0)] {
            for shape in FrameShape::ALL {
                let p = Params {
                    picture_width: w,
                    picture_height: h,
                    shape,
                    stand: Stand::ClipOnFeet,
                    ..Params::default()
                };
                let d = check(&p);
                assert!(d.parts.iter().filter(|x| x.file.starts_with("frame")).count() > 1);
            }
        }
    }
}
