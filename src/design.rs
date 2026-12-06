//! Construction of all parts of the picture frame.
//!
//! Coordinates: x to the right (rear view), y up, z = print direction.
//! The frame is printed face down (z = 0 is the front), the back panel sits
//! in the rebate and is held either by turn buttons that snap onto slotted
//! pegs (on top of the back or recessed in pockets) or by spring tabs in the
//! panel that snap into pockets in the rebate wall.
//!
//! If the frame is split, the pieces are joined either by dovetails at the
//! centre of the sides or by 45° mitres with hidden bow-tie keys that are
//! pressed into recesses on the back.

use crate::extrude::{build_mesh, point_in_rings, Layer, P2};
use crate::mesh::Mesh;
use crate::params::*;
use crate::tr;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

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

/// Dowel pins
const DOWEL_MAX_R: f64 = 2.0;
const DOWEL_MIN_R: f64 = 1.25;
const DOWEL_SKIN: f64 = 1.0;
/// width of the flat top of the teardrop (short bridge)
const DOWEL_CAP: f64 = 0.3;

/// Hidden keys
const KEY_MAX_DEPTH: f64 = 5.0;
const KEY_FRONT_SKIN: f64 = 1.6;
const KEY_CHAMFER: f64 = 0.3;

/// Height of peg + button above the surface the button rests on
const PEG_TOTAL: f64 = BUTTON_THICKNESS + 0.3 + PEG_HEAD_H;
/// Radius swept by a turn button (plus clearance) – size of the pockets for recessed buttons
const BUTTON_SWEEP: f64 = BUTTON_LENGTH + BUTTON_R + 0.6;

/// Snap tabs in the back panel
const SNAP_ENGAGE: f64 = 0.8; // how far the nub reaches into the rebate wall
const SNAP_NUB_W: f64 = 8.0;
const SNAP_BEAM: f64 = 1.8; // width of the spring beam
const SNAP_SLOT: f64 = 2.0; // slot behind the beam (room to flex, fingernail)
const SNAP_CLEAR: f64 = 0.2;
const SNAP_MIN_PANEL: f64 = 2.0;
/// Gap between back panel and rebate (per side)
const PANEL_GAP: f64 = 0.3;

/// Stand legs hooked into slots on the back of the side rails
const LEG_THICK: f64 = 8.0; // thickness of the leg (= slot width without clearance)
const LEG_LIP: f64 = 1.6; // lip over the hook
const LEG_CAV: f64 = 2.4; // height of the cavity under the lip
const LEG_HOOK: f64 = 5.0; // hook length (travel when locking)
const LEG_STEM: f64 = 10.0; // part of the tongue that stays in the opening
const LEG_CLEAR: f64 = 0.2;
const LEG_SHOULDER: f64 = 4.0; // plate resting on the back of the frame
const LEG_STRUT: f64 = 9.0; // width of the strut
const LEG_PAD: f64 = 4.0; // thickness of the foot pad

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

/// Colours of the assembled view.
pub const WOOD_A: [u8; 3] = [222, 168, 96];
pub const WOOD_B: [u8; 3] = [196, 140, 74];
pub const PANEL: [u8; 3] = [150, 150, 158];
pub const HARDWARE: [u8; 3] = [70, 74, 82];
pub const CONNECTOR: [u8; 3] = [210, 70, 60];
pub const PICTURE: [u8; 3] = [150, 200, 235];

pub struct Design {
    pub parts: Vec<Part>,
    /// All parts in their assembled position (front facing up) with colours
    pub assembly: Vec<(Mesh, [u8; 3])>,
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
///
/// The number of points does not depend on `off` (needed for slopes), and
/// the point with index `mitre` always lies on the 45° line x − y = a − b
/// through the corner, where mitre cuts are made.
struct Quarter {
    pts: Vec<P2>,
    mitre: usize,
}

fn quarter(o: Outline, a: f64, b: f64, off: f64) -> Quarter {
    match o {
        Outline::Rect => Quarter {
            pts: vec![[a + off, 0.0], [a + off, b + off], [0.0, b + off]],
            mitre: 1,
        },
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
            Quarter {
                pts: v,
                mitre: 1 + n / 2,
            }
        }
        Outline::Octagon(c) => {
            let k = off * (2f64.sqrt() - 1.0);
            let p1 = [a + off, b - c + k];
            let p2 = [a - c + k, b + off];
            Quarter {
                pts: vec![
                    [a + off, 0.0],
                    p1,
                    [(p1[0] + p2[0]) / 2.0, (p1[1] + p2[1]) / 2.0],
                    p2,
                    [0.0, b + off],
                ],
                mitre: 2,
            }
        }
        Outline::Ellipse => {
            let (ea, eb) = (a + off, b + off);
            let r = (ea * ea + eb * eb).sqrt();
            let phi = eb.atan2(ea);
            let tm = (((a - b) / r).clamp(-1.0, 1.0).acos() - phi).clamp(0.05, FRAC_PI_2 - 0.05);
            let n = 12;
            let mut v = Vec::new();
            for i in 0..n {
                let t = tm * i as f64 / n as f64;
                v.push([ea * t.cos(), eb * t.sin()]);
            }
            for i in 0..=n {
                let t = tm + (FRAC_PI_2 - tm) * i as f64 / n as f64;
                v.push([ea * t.cos(), eb * t.sin()]);
            }
            Quarter { pts: v, mitre: n }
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

fn full_ring(q: &Quarter) -> Vec<P2> {
    let mut v = Vec::new();
    for k in 0..4 {
        let part = quarter_k(&q.pts, k);
        v.extend_from_slice(&part[..part.len() - 1]);
    }
    v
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

// ---------------------------------------------------------------------------
// Cuts and joints
// ---------------------------------------------------------------------------

/// Position of a cut: on axis k (centre of a side) or at the corner in quarter k.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    Axis(usize),
    Mitre(usize),
}

impl Cut {
    fn order(self) -> f64 {
        match self {
            Cut::Axis(k) => k as f64,
            Cut::Mitre(k) => k as f64 + 0.5,
        }
    }
}

/// Index of the cut point in the full ring of a quarter outline.
fn ring_index(q: &Quarter, c: Cut) -> usize {
    let l = q.pts.len() - 1;
    match c {
        Cut::Axis(k) => k * l,
        Cut::Mitre(k) => k * l + if k % 2 == 0 { q.mitre } else { l - q.mitre },
    }
}

fn ring_point(q: &Quarter, c: Cut) -> P2 {
    full_ring(q)[ring_index(q, c) % (4 * (q.pts.len() - 1))]
}

/// Points of the ring from cut `a` to cut `b` (counter-clockwise, inclusive).
fn ring_arc(q: &Quarter, a: Cut, b: Cut) -> Vec<P2> {
    let ring = full_ring(q);
    let n = ring.len();
    let i0 = ring_index(q, a) % n;
    let mut i1 = ring_index(q, b) % n;
    if i1 <= i0 {
        i1 += n;
    }
    (i0..=i1).map(|i| ring[i % n]).collect()
}

fn cut_dirs(c: Cut) -> (P2, P2) {
    let u = match c {
        Cut::Axis(k) => match k % 4 {
            0 => [1.0, 0.0],
            1 => [0.0, 1.0],
            2 => [-1.0, 0.0],
            _ => [0.0, -1.0],
        },
        Cut::Mitre(k) => {
            let sx = if k % 4 == 0 || k % 4 == 3 { 1.0 } else { -1.0 };
            let sy = if k % 4 < 2 { 1.0 } else { -1.0 };
            [sx * FRAC_1_SQRT_2, sy * FRAC_1_SQRT_2]
        }
    };
    (u, [-u[1], u[0]])
}

/// Geometry of a joint on a cut line. `u` points outwards along the cut,
/// `t` towards the piece that starts at this cut (counter-clockwise).
#[derive(Clone, Copy, Debug)]
struct JointGeo {
    o: P2,
    u: P2,
    t: P2,
    s_c: f64,
    neck: f64,
    head: f64,
    length: f64,
    clearance: f64,
    /// dowel positions along the cut (only for dowel joints)
    pins: [f64; 2],
    n_pins: usize,
}

impl JointGeo {
    fn p(&self, s: f64, d: f64) -> P2 {
        [
            self.o[0] + s * self.u[0] + d * self.t[0],
            self.o[1] + s * self.u[1] + d * self.t[1],
        ]
    }
    fn center(&self) -> P2 {
        self.p(self.s_c, 0.0)
    }
    /// Dovetail tab of the piece ending at the cut (outside → inside).
    fn tab(&self) -> Vec<P2> {
        vec![
            self.p(self.s_c + self.neck / 2.0, 0.0),
            self.p(self.s_c + self.head / 2.0, self.length),
            self.p(self.s_c - self.head / 2.0, self.length),
            self.p(self.s_c - self.neck / 2.0, 0.0),
        ]
    }
    /// Socket of the piece starting at the cut (inside → outside).
    fn socket_start(&self) -> Vec<P2> {
        let c = self.clearance;
        vec![
            self.p(self.s_c - self.neck / 2.0 - c, 0.0),
            self.p(self.s_c - self.head / 2.0 - c, self.length + c),
            self.p(self.s_c + self.head / 2.0 + c, self.length + c),
            self.p(self.s_c + self.neck / 2.0 + c, 0.0),
        ]
    }
    /// Dowel holes of the piece starting at the cut (inside → outside).
    fn dowel_start(&self, hw: f64) -> Vec<P2> {
        let l = self.length + self.clearance;
        let mut v = Vec::new();
        for &s in &self.pins[..self.n_pins] {
            v.extend([self.p(s - hw, 0.0), self.p(s - hw, l), self.p(s + hw, l), self.p(s + hw, 0.0)]);
        }
        v
    }
    /// Dowel holes of the piece ending at the cut (outside → inside).
    fn dowel_end(&self, hw: f64) -> Vec<P2> {
        let l = self.length + self.clearance;
        let mut v = Vec::new();
        for &s in self.pins[..self.n_pins].iter().rev() {
            v.extend([self.p(s + hw, 0.0), self.p(s + hw, -l), self.p(s - hw, -l), self.p(s - hw, 0.0)]);
        }
        v
    }
    /// Key socket of the piece ending at the cut (outside → inside).
    fn socket_end(&self) -> Vec<P2> {
        let c = self.clearance;
        vec![
            self.p(self.s_c + self.neck / 2.0 + c, 0.0),
            self.p(self.s_c + self.head / 2.0 + c, -self.length - c),
            self.p(self.s_c - self.head / 2.0 - c, -self.length - c),
            self.p(self.s_c - self.neck / 2.0 - c, 0.0),
        ]
    }
}

/// How the cut edges of a piece are shaped in a given layer.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Plain,
    Dovetail,
    KeySocket,
    /// dowel holes with the given half width
    Dowel(f64),
}

/// Contours of piece `i` of a ring (outer/inner quarters) split at `cuts`.
fn piece_rings(
    outer: &Quarter,
    inner: Option<&Quarter>,
    cuts: &[Cut],
    joints: &[JointGeo],
    i: usize,
    edge: Edge,
) -> Vec<Vec<P2>> {
    if cuts.is_empty() {
        let mut rs = vec![full_ring(outer)];
        if let Some(q) = inner {
            rs.push(rev(full_ring(q)));
        }
        return rs;
    }
    let n = cuts.len();
    let (a, b) = (cuts[i], cuts[(i + 1) % n]);
    let (ja, jb) = (&joints[i], &joints[(i + 1) % n]);
    let mut ring = ring_arc(outer, a, b);
    match edge {
        Edge::Plain => {}
        Edge::Dovetail => ring.extend(jb.tab()),
        Edge::KeySocket => ring.extend(jb.socket_end()),
        Edge::Dowel(hw) => ring.extend(jb.dowel_end(hw)),
    }
    match inner {
        Some(q) => ring.extend(rev(ring_arc(q, a, b))),
        None => ring.push([0.0, 0.0]),
    }
    match edge {
        Edge::Plain => {}
        Edge::Dowel(hw) => ring.extend(ja.dowel_start(hw)),
        _ => ring.extend(ja.socket_start()),
    }
    vec![ring]
}

fn bbox2(rings: &[Vec<P2>]) -> ([f64; 2], [f64; 2]) {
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
    (lo, hi)
}

/// Rotation (degrees) at which the contours fit on the print bed, if any.
/// Axis-aligned placements are preferred, diagonal ones are tried as well.
fn fit_angle(p: &Params, rings: &[Vec<P2>]) -> Option<f64> {
    let (bx, by) = (p.bed_x - BED_MARGIN, p.bed_y - BED_MARGIN);
    let mut angles = vec![0.0, 90.0];
    angles.extend((1..60).map(|i| i as f64 * 3.0).filter(|a| *a != 90.0));
    angles.into_iter().find(|&deg| {
        let (sa, ca) = (deg as f64).to_radians().sin_cos();
        let rot: Vec<Vec<P2>> = rings
            .iter()
            .map(|r| r.iter().map(|q| [q[0] * ca - q[1] * sa, q[0] * sa + q[1] * ca]).collect())
            .collect();
        let (lo, hi) = bbox2(&rot);
        hi[0] - lo[0] <= bx && hi[1] - lo[1] <= by
    })
}

fn fits(p: &Params, rings: &[Vec<P2>]) -> bool {
    fit_angle(p, rings).is_some()
}

fn contains(rings: &[Vec<P2>], p: P2) -> bool {
    let refs: Vec<&Vec<P2>> = rings.iter().collect();
    point_in_rings(&refs, p)
}

/// Position name of a piece, as seen from the front (x is mirrored).
fn piece_position(rings: &[Vec<P2>], ao: f64, bo: f64, l: Language) -> &'static str {
    let r = &rings[0];
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for i in 0..r.len() {
        let (p0, p1) = (r[i], r[(i + 1) % r.len()]);
        let cr = p0[0] * p1[1] - p1[0] * p0[1];
        a += cr;
        cx += (p0[0] + p1[0]) * cr;
        cy += (p0[1] + p1[1]) * cr;
    }
    let c = [cx / (3.0 * a), cy / (3.0 * a)];
    let h = if c[0] > ao * 0.25 {
        1
    } else if c[0] < -ao * 0.25 {
        -1
    } else {
        0
    };
    let v = if c[1] > bo * 0.25 {
        1
    } else if c[1] < -bo * 0.25 {
        -1
    } else {
        0
    };
    match (v, h) {
        (1, 0) => tr!(l, "top", "oben"),
        (-1, 0) => tr!(l, "bottom", "unten"),
        (0, 1) => tr!(l, "left (front view)", "links (von vorne)"),
        (0, -1) => tr!(l, "right (front view)", "rechts (von vorne)"),
        (1, 1) => tr!(l, "top left (front view)", "oben links (von vorne)"),
        (1, -1) => tr!(l, "top right (front view)", "oben rechts (von vorne)"),
        (-1, 1) => tr!(l, "bottom left (front view)", "unten links (von vorne)"),
        (-1, -1) => tr!(l, "bottom right (front view)", "unten rechts (von vorne)"),
        _ => "",
    }
}

fn split_candidates(joint: Joint) -> Vec<Vec<Cut>> {
    use Cut::*;
    let mut v: Vec<Vec<Cut>> = match joint {
        Joint::Dovetail => vec![
            vec![],
            vec![Axis(1), Axis(3)],
            vec![Axis(0), Axis(2)],
            vec![Axis(0), Axis(1), Axis(2), Axis(3)],
        ],
        Joint::HiddenKey | Joint::Dowel => {
            let m = vec![Mitre(0), Mitre(1), Mitre(2), Mitre(3)];
            let with = |extra: &[Cut]| {
                let mut x = m.clone();
                x.extend_from_slice(extra);
                x
            };
            vec![
                vec![],
                vec![Mitre(0), Mitre(2)],
                vec![Mitre(1), Mitre(3)],
                m.clone(),
                with(&[Axis(1), Axis(3)]),
                with(&[Axis(0), Axis(2)]),
                with(&[Axis(0), Axis(1), Axis(2), Axis(3)]),
            ]
        }
    };
    for c in &mut v {
        c.sort_by(|a, b| a.order().partial_cmp(&b.order()).unwrap());
    }
    v
}

// ---------------------------------------------------------------------------
// Hanging features
// ---------------------------------------------------------------------------

/// Shape of a hanger in the local coordinates of its rail: x along the rail,
/// y pointing up when the frame hangs from this rail.
#[derive(Clone, Copy, Debug)]
enum HangerShape {
    Keyhole { cx: f64, yb: f64, yt: f64 },
    Sawtooth { cx: f64, y0: f64, y1: f64, len: f64 },
}

/// A hanger in the rail on side `k` (1 = top rail, 0 = side rail, see `cut_dirs`).
#[derive(Clone, Copy, Debug)]
struct HangerFeature {
    shape: HangerShape,
    k: usize,
}

/// "Up" direction and direction along the rail (local x) for the rail on side k.
/// The mapping is a rotation, so contours keep their orientation.
fn rail_axes(k: usize) -> (P2, P2) {
    let (up, _) = cut_dirs(Cut::Axis(k));
    (up, [up[1], -up[0]])
}

fn rail_to_world(k: usize, p: P2) -> P2 {
    let (up, along) = rail_axes(k);
    [
        p[0] * along[0] + p[1] * up[0],
        p[0] * along[1] + p[1] * up[1],
    ]
}

/// Extent of a (symmetric) quarter outline towards the rail on side k, at
/// position x along the rail.
fn rail_extent(q: &[P2], k: usize, x: f64) -> f64 {
    if k % 2 == 1 {
        y_at_x(q, x)
    } else {
        let sw: Vec<P2> = q.iter().map(|p| [p[1], p[0]]).collect();
        y_at_x(&sw, x)
    }
}

impl HangerFeature {
    /// Centre in local rail coordinates.
    fn local_center(&self) -> P2 {
        match self.shape {
            HangerShape::Keyhole { cx, yb, yt } => [cx, (yb + yt) / 2.0],
            HangerShape::Sawtooth { cx, y0, y1, .. } => [cx, (y0 + y1) / 2.0],
        }
    }
    fn center(&self) -> P2 {
        rail_to_world(self.k, self.local_center())
    }
    /// Lowest point (local y) of the cut-out.
    fn local_bottom(&self) -> f64 {
        match self.shape {
            HangerShape::Keyhole { yb, .. } => yb - KH_HEAD_R,
            HangerShape::Sawtooth { y0, .. } => y0,
        }
    }
    fn half_width(&self) -> f64 {
        match self.shape {
            HangerShape::Keyhole { .. } => KH_HEAD_R,
            HangerShape::Sawtooth { len, .. } => len / 2.0 + 2.5,
        }
    }
    fn depth(&self) -> f64 {
        match self.shape {
            HangerShape::Keyhole { .. } => KH_LIP + (KH_HEAD_R - KH_SHANK_R) + KH_POCKET,
            HangerShape::Sawtooth { .. } => ST_LIP + ST_POCKET,
        }
    }
    fn z_planes(&self, d: f64) -> Vec<f64> {
        match self.shape {
            HangerShape::Keyhole { .. } => {
                let chamfer = KH_HEAD_R - KH_SHANK_R;
                let zp1 = d - KH_LIP - chamfer;
                let mut v = vec![d - self.depth(), d - KH_LIP];
                for i in 0..3 {
                    v.push(zp1 + chamfer * i as f64 / 3.0);
                }
                v
            }
            HangerShape::Sawtooth { .. } => vec![d - self.depth(), d - ST_LIP],
        }
    }
    /// Hole contour (CCW) at height z inside the layer whose mid height is zm.
    fn ring(&self, d: f64, z: f64, zm: f64) -> Option<Vec<P2>> {
        if zm < d - self.depth() {
            return None;
        }
        let local = match self.shape {
            HangerShape::Keyhole { cx, yb, yt } => {
                let chamfer = KH_HEAD_R - KH_SHANK_R;
                let zp1 = d - KH_LIP - chamfer;
                let r = if zm < zp1 {
                    KH_HEAD_R
                } else if zm < d - KH_LIP {
                    (KH_HEAD_R - (z - zp1)).clamp(KH_SHANK_R, KH_HEAD_R)
                } else {
                    KH_SHANK_R
                };
                keyhole(cx, yb, yt, r)
            }
            HangerShape::Sawtooth { cx, y0, y1, len } => {
                if zm < d - ST_LIP {
                    let hw = len / 2.0 + 2.5;
                    let yt = y1 + ST_HEAD_ROOM;
                    vec![[cx - hw, y0], [cx + hw, y0], [cx + hw, yt], [cx - hw, yt]]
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
                    v
                }
            }
        };
        Some(
            local
                .into_iter()
                .map(|p| rail_to_world(self.k, p))
                .collect(),
        )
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

/// Bow-tie key (double dovetail) with a small chamfer at the bottom edge.
fn key_mesh(j: &JointGeo, thickness: f64) -> Mesh {
    let shape = |inset: f64| -> Vec<P2> {
        let (n, h, l) = (j.neck / 2.0 - inset, j.head / 2.0 - inset, j.length - inset);
        vec![[h, -l], [n, 0.0], [h, l], [-h, l], [-n, 0.0], [-h, -l]]
    };
    build_mesh(&[
        Layer {
            z0: 0.0,
            z1: KEY_CHAMFER,
            rings0: vec![shape(KEY_CHAMFER)],
            rings1: vec![shape(0.0)],
        },
        Layer::prism(KEY_CHAMFER, thickness, vec![shape(0.0)]),
    ])
}

/// Dowel pin lying on its flat side, with the same teardrop profile as the holes.
/// Its top is trimmed a little so it does not touch the bridge of the hole.
fn dowel_mesh(profile: &[(f64, f64)], length: f64) -> Mesh {
    let z0 = profile[0].0;
    let mut pts: Vec<(f64, f64)> = profile.to_vec();
    let top = pts.last().unwrap().0 - 0.3;
    pts.retain(|x| x.0 < top - 1e-6);
    let (za, ha) = *pts.last().unwrap();
    let (zb, hb) = profile[pts.len()];
    pts.push((top, ha + (top - za) / (zb - za) * (hb - ha)));
    let rect = |hw: f64| vec![[-length / 2.0, -hw], [length / 2.0, -hw], [length / 2.0, hw], [-length / 2.0, hw]];
    let layers: Vec<Layer> = pts
        .windows(2)
        .map(|w| Layer {
            z0: w[0].0 - z0,
            z1: w[1].0 - z0,
            rings0: vec![rect(w[0].1)],
            rings1: vec![rect(w[1].1)],
        })
        .collect();
    build_mesh(&layers)
}

/// Side profile of a stand leg in frame coordinates (a = y up along the frame,
/// b = distance behind the back of the frame). `y0` is the lower end of the
/// slot, `bo` the half outer height of the frame (its bottom edge lies at
/// y = -bo and rests on the table), `tilt_deg` the backward tilt.
fn leg_profile(y0: f64, bo: f64, depth: f64, tilt_deg: f64) -> Vec<Vec<P2>> {
    use geo::{BooleanOps, LineString, MultiPolygon, Polygon};
    let poly = |pts: Vec<P2>| -> MultiPolygon<f64> {
        let mut v: Vec<(f64, f64)> = pts.iter().map(|p| (p[0], p[1])).collect();
        v.push(v[0]);
        MultiPolygon::new(vec![Polygon::new(LineString::from(v), vec![])])
    };
    let rect = |a0: f64, a1: f64, b0: f64, b1: f64| poly(vec![[a0, b0], [a1, b0], [a1, b1], [a0, b1]]);
    let c = LEG_CLEAR;
    let len = 2.0 * LEG_HOOK + LEG_STEM + 2.0 * c;
    let y1 = y0 + len;
    // tongue in its locked position: hook under the lip, stem in the opening
    let hook = rect(y0 + c, y0 + c + LEG_HOOK + LEG_STEM, -LEG_LIP - LEG_CAV + c, -LEG_LIP - c);
    let stem = rect(y0 + LEG_HOOK + c, y0 + LEG_HOOK + c + LEG_STEM, -LEG_LIP - c - 0.5, 0.5);
    // shoulder resting on the back of the frame
    let shoulder = rect(y0 - 3.0, y1 + 3.0, 0.0, LEG_SHOULDER);
    // the table: line through the bottom back edge of the frame, tilted by `tilt`
    let th = tilt_deg.to_radians();
    let along = [th.sin(), th.cos()]; // horizontally backwards
    let up = [th.cos(), -th.sin()]; // vertically up
    let table = |t: f64, h: f64| -> P2 { [-bo + t * along[0] + h * up[0], t * along[1] + h * up[1]] };
    // the strut starts at the shoulder and ends at a foot behind the centre of gravity
    let s_rel = (y0 + y1) / 2.0 + bo;
    let (h_s, w_s) = (s_rel * th.cos(), s_rel * th.sin() + LEG_SHOULDER * th.cos());
    let t_foot = (w_s + 0.55 * h_s).max(bo * th.sin() + depth + 20.0);
    let top = [(y0 + y1) / 2.0, LEG_SHOULDER / 2.0];
    let foot = table(t_foot, LEG_PAD / 2.0);
    let d = [foot[0] - top[0], foot[1] - top[1]];
    let l = d[0].hypot(d[1]);
    let n = [-d[1] / l * LEG_STRUT / 2.0, d[0] / l * LEG_STRUT / 2.0];
    let strut = poly(vec![
        [top[0] + n[0], top[1] + n[1]],
        [top[0] - n[0], top[1] - n[1]],
        [foot[0] - n[0], foot[1] - n[1]],
        [foot[0] + n[0], foot[1] + n[1]],
    ]);
    let pad = poly(vec![
        table(t_foot - 14.0, 0.0),
        table(t_foot + 8.0, 0.0),
        table(t_foot + 8.0, LEG_PAD),
        table(t_foot - 14.0, LEG_PAD),
    ]);
    // gusset between the lower end of the shoulder and the strut
    let along_strut = |t: f64| [top[0] + d[0] / l * t, top[1] + d[1] / l * t];
    let gusset = poly(vec![[y0 - 3.0, 0.0], along_strut(0.0), along_strut(18.0f64.min(l * 0.4))]);
    // everything except the tongue stays behind the frame
    let behind = rect(-10_000.0, 10_000.0, 0.0, 10_000.0);
    let body = shoulder.union(&strut).union(&gusset).union(&pad).intersection(&behind);
    mp_to_rings(&body.union(&stem).union(&hook))
}

/// Height of the bottom of the frame slot above the table (side profile of a foot).
fn foot_slot_height(frame_depth: f64, tilt_deg: f64) -> f64 {
    let hw = frame_depth / 2.0 + 0.2;
    (hw * tilt_deg.to_radians().sin() + 2.0).max(4.0)
}

/// Side profile of a clip-on foot (u = backwards, v = up).
fn foot_profile(frame_depth: f64, tilt_deg: f64, frame_height: f64) -> Vec<Vec<P2>> {
    use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
    let th = tilt_deg.to_radians();
    let hw = frame_depth / 2.0 + 0.2;
    let wt = 3.0;
    let ds = 10.0;
    let hb = foot_slot_height(frame_depth, tilt_deg);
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
    mp_to_rings(&body)
}

// ---------------------------------------------------------------------------
// Polygon booleans (geo) for pockets and tabs
// ---------------------------------------------------------------------------

fn ring_area(r: &[P2]) -> f64 {
    let n = r.len();
    (0..n)
        .map(|i| r[i][0] * r[(i + 1) % n][1] - r[(i + 1) % n][0] * r[i][1])
        .sum::<f64>()
        / 2.0
}

fn mp_to_rings(mp: &geo::MultiPolygon<f64>) -> Vec<Vec<P2>> {
    use geo::LineString;
    let to_ring = |ls: &LineString<f64>| -> Vec<P2> {
        let mut v: Vec<P2> = ls.0.iter().map(|c| [c.x, c.y]).collect();
        if v.len() > 1 && v.first() == v.last() {
            v.pop();
        }
        v
    };
    let mut rings = Vec::new();
    for poly in &mp.0 {
        let mut ext = to_ring(poly.exterior());
        if ext.len() < 3 {
            continue;
        }
        if ring_area(&ext) < 0.0 {
            ext.reverse();
        }
        rings.push(ext);
        for hole in poly.interiors() {
            let mut h = to_ring(hole);
            if h.len() < 3 {
                continue;
            }
            if ring_area(&h) > 0.0 {
                h.reverse();
            }
            rings.push(h);
        }
    }
    rings
}

/// Rings (outer CCW, holes CW) to a multipolygon.
fn rings_to_mp(rings: &[Vec<P2>]) -> geo::MultiPolygon<f64> {
    use geo::{LineString, MultiPolygon, Polygon};
    let ls = |r: &Vec<P2>| LineString::from(r.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>());
    let outers: Vec<&Vec<P2>> = rings.iter().filter(|r| ring_area(r) > 0.0).collect();
    let mut holes: Vec<Vec<LineString<f64>>> = vec![Vec::new(); outers.len()];
    for h in rings.iter().filter(|r| ring_area(r) < 0.0) {
        if let Some(i) = outers.iter().position(|o| point_in_rings(&[*o], h[0])) {
            holes[i].push(ls(h));
        }
    }
    MultiPolygon::new(
        outers
            .iter()
            .zip(holes)
            .map(|(o, h)| Polygon::new(ls(o), h))
            .collect(),
    )
}

fn bbox(r: &[P2]) -> [f64; 4] {
    r.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    )
}

fn bbox_overlap(a: &[f64; 4], b: &[f64; 4], margin: f64) -> bool {
    a[0] - margin <= b[2] && b[0] - margin <= a[2] && a[1] - margin <= b[3] && b[1] - margin <= a[3]
}

fn boolean(rings: &[Vec<P2>], add: &[Vec<P2>], sub: &[Vec<P2>]) -> Vec<Vec<P2>> {
    use geo::BooleanOps;
    let mut mp = rings_to_mp(rings);
    if !add.is_empty() {
        mp = mp.union(&rings_to_mp(add));
    }
    if !sub.is_empty() {
        mp = mp.difference(&rings_to_mp(sub));
    }
    mp_to_rings(&mp)
}

/// Rectangle in a local frame: origin `o`, tangent `t`, normal `n`;
/// t-range [t0, t1], n-range [n0, n1]. Counter-clockwise.
fn local_rect(o: P2, t: P2, n: P2, t0: f64, t1: f64, n0: f64, n1: f64) -> Vec<P2> {
    let p = |a: f64, b: f64| [o[0] + a * t[0] + b * n[0], o[1] + a * t[1] + b * n[1]];
    let mut r = vec![p(t0, n0), p(t1, n0), p(t1, n1), p(t0, n1)];
    if ring_area(&r) < 0.0 {
        r.reverse();
    }
    r
}

/// A place for a back panel fastener on side k of the rebate.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    k: usize,
    s: f64,
    /// peg position (PEG_OFFSET outside the rebate edge)
    peg: P2,
    /// point on the rebate edge
    edge: P2,
    /// outward normal (from the panel into the frame) and tangent
    n: P2,
    t: P2,
    /// direction along t into which the fastener extends (0: both)
    dir: f64,
}

/// Point on side k of the rebate at parameter s, offset by d along the outward normal.
fn side_point(m: &Dims, k: usize, s: f64, d: f64) -> (P2, P2) {
    let (u, t) = cut_dirs(Cut::Axis(k));
    if matches!(m.inner, Outline::Ellipse) {
        let (a, b) = (m.ar, m.br);
        let (x, y) = if k % 2 == 0 {
            let y = (s * t[1]).clamp(-b, b);
            (u[0] * a * (1.0 - (y / b).powi(2)).max(0.0).sqrt(), y)
        } else {
            let x = (s * t[0]).clamp(-a, a);
            (x, u[1] * b * (1.0 - (x / a).powi(2)).max(0.0).sqrt())
        };
        let nrm = [x / (a * a), y / (b * b)];
        let len = (nrm[0] * nrm[0] + nrm[1] * nrm[1]).sqrt();
        let n = [nrm[0] / len, nrm[1] / len];
        ([x + d * n[0], y + d * n[1]], n)
    } else {
        let base = if k % 2 == 0 { m.ar } else { m.br };
        ([u[0] * (base + d) + t[0] * s, u[1] * (base + d) + t[1] * s], u)
    }
}

/// Points along the rebate edge around an anchor, spanning the arc length
/// `len` (centred), offset by `d` along the outward normal.
fn edge_path(m: &Dims, a: &Anchor, len: f64, d: f64, n: usize) -> Vec<P2> {
    if matches!(m.inner, Outline::Ellipse) {
        let (ea, eb) = (m.ar, m.br);
        let th0 = (a.edge[1] / eb).atan2(a.edge[0] / ea);
        let speed = |th: f64| (ea * ea * th.sin().powi(2) + eb * eb * th.cos().powi(2)).sqrt();
        // parameter at arc length `l` from the anchor (l may be negative)
        let theta_at = |l: f64| {
            let steps = 200;
            let h = l / steps as f64;
            let mut th = th0;
            for _ in 0..steps {
                th += h / speed(th + h / (2.0 * speed(th)));
            }
            th
        };
        (0..=n)
            .map(|i| {
                let th = theta_at(-len / 2.0 + len * i as f64 / n as f64);
                let (x, y) = (ea * th.cos(), eb * th.sin());
                let nrm = [x / (ea * ea), y / (eb * eb)];
                let ln = nrm[0].hypot(nrm[1]);
                [x + d * nrm[0] / ln, y + d * nrm[1] / ln]
            })
            .collect()
    } else {
        (0..=n)
            .map(|i| side_point(m, a.k, a.s - len / 2.0 + len * i as f64 / n as f64, d).0)
            .collect()
    }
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
    fn outer_q(&self, z: f64) -> Quarter {
        quarter(self.outer, self.ao, self.bo, -self.inset(z))
    }
    fn rebate_q(&self) -> Quarter {
        quarter(self.inner, self.ar, self.br, 0.0)
    }
}

pub fn generate(p: &Params) -> Result<Design, String> {
    let l = p.language;
    let mut warnings = Vec::new();
    let mut info = Vec::new();

    if p.picture_width < 30.0 || p.picture_height < 30.0 {
        return Err(tr!(
            l,
            "The picture must be at least 30 x 30 mm.",
            "Das Bild muss mindestens 30 x 30 mm gross sein."
        )
        .into());
    }
    if p.overlap < 1.5 {
        return Err(tr!(
            l,
            "The picture overlap must be at least 1.5 mm.",
            "Die Bildüberdeckung muss mindestens 1.5 mm betragen."
        )
        .into());
    }
    if p.overlap > p.picture_width.min(p.picture_height) / 4.0 {
        return Err(tr!(
            l,
            "The picture overlap is too large for this picture size.",
            "Die Bildüberdeckung ist zu gross für dieses Bildformat."
        )
        .into());
    }
    let rebate_width = p.frame_width - p.overlap - p.picture_clearance;
    if rebate_width < 13.0 {
        let min = 13.0 + p.overlap + p.picture_clearance;
        return Err(tr!(
            l,
            format!(
                "Frame too narrow: the frame width must be at least {min:.1} mm \
                 (room for the back panel fasteners behind the picture)."
            ),
            format!(
                "Rahmen zu schmal: Die Rahmenbreite muss mindestens {min:.1} mm betragen \
                 (Platz für die Rückwandbefestigung hinter dem Bild)."
            )
        ));
    }
    if p.front_wall < 1.2 || p.back_panel_thickness < 1.2 {
        return Err(tr!(
            l,
            "Front wall and back panel must be at least 1.2 mm thick.",
            "Vorderwand und Rückwand müssen mindestens 1.2 mm dick sein."
        )
        .into());
    }
    if p.tolerance < 0.0 || p.tolerance > 1.0 {
        return Err(tr!(
            l,
            "The tolerance must be between 0 and 1 mm.",
            "Die Toleranz muss zwischen 0 und 1 mm liegen."
        )
        .into());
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
        info.push(
            tr!(
                l,
                "Oval frame: cut the picture (and glass) to an oval.",
                "Ovaler Rahmen: Bild (und Glas) oval zuschneiden."
            )
            .into(),
        );
    }

    let mut front = p.front_wall;
    if p.back_fix == BackFix::SnapTabs && p.back_panel_thickness < SNAP_MIN_PANEL {
        return Err(tr!(
            l,
            format!("Snap tabs need a back panel of at least {SNAP_MIN_PANEL:.1} mm."),
            format!("Rastlaschen brauchen eine Rückwand von mindestens {SNAP_MIN_PANEL:.1} mm.")
        ));
    }
    // recessed turn buttons: the panel sits PEG_TOTAL below the back of the frame
    let recess = if p.back_fix == BackFix::RecessedButtons { PEG_TOTAL } else { 0.0 };
    let rebate_depth = p.glass()
        + p.picture_thickness.max(0.0)
        + p.back_panel_thickness
        + 0.2
        + recess;

    // Hanger: minimum depth
    let hanger_depth = match p.hanger {
        Hanger::None => 0.0,
        Hanger::Keyhole => KH_LIP + (KH_HEAD_R - KH_SHANK_R) + KH_POCKET + 1.2,
        Hanger::Sawtooth => ST_LIP + ST_POCKET + 1.2,
    };
    let hanger_depth = if hanger_depth > 0.0 && p.texture != Texture::None {
        hanger_depth + p.texture_depth.clamp(0.1, 2.0)
    } else {
        hanger_depth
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
    if p.stand == Stand::BackLegs {
        // the slot must also stay clear of the front profile (sloped layers)
        let profile = if p.profile == Profile::Flat { 0.0 } else { p.profile_size.max(0.0) };
        let tex = if p.texture == Texture::None { 0.0 } else { p.texture_depth.clamp(0.1, 2.0) };
        let need = LEG_LIP + LEG_CAV + (1.2 + tex).max(profile + 0.5);
        if front + rebate_depth < need {
            let new = need - rebate_depth;
            info.push(tr!(
                l,
                format!("Front wall increased to {new:.1} mm to make room for the stand slots."),
                format!("Vorderwand auf {new:.1} mm verstärkt, damit die Schlitze der Stützbeine Platz haben.")
            ));
            front = new;
        }
    }
    // front texture: pressed in from the front, so features near the front get more material
    let tex_depth = if p.texture == Texture::None { 0.0 } else { p.texture_depth.clamp(0.1, 2.0) };
    if tex_depth > 0.0 && front < tex_depth + 1.2 {
        let new = tex_depth + 1.2;
        info.push(tr!(
            l,
            format!("Front wall increased to {new:.1} mm because of the texture."),
            format!("Vorderwand wegen der Textur auf {new:.1} mm verstärkt.")
        ));
        front = new;
    }
    let depth = front + rebate_depth;

    // Profile
    let max_profile = (rebate_width - 4.0).min(depth - 1.0).max(0.0);
    let ps = p.profile_size.clamp(0.0, max_profile);
    if p.profile != Profile::Flat && ps + 1e-9 < p.profile_size {
        warnings.push(tr!(
            l,
            format!("Profile size limited to {ps:.1} mm."),
            format!("Profilgrösse auf {ps:.1} mm begrenzt.")
        ));
    }
    let profile: Vec<(f64, f64)> = match p.profile {
        Profile::Flat => vec![],
        _ if ps < 0.2 => vec![],
        Profile::Chamfer => vec![(0.0, ps), (ps, 0.0)],
        Profile::Round => {
            // quarter round; its lower part is a 45° chamfer (printable without overhang)
            let r = ps;
            let k = 1.0 - FRAC_1_SQRT_2;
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

    // ---------------- Joints ----------------
    // keep the key behind the front profile (full width there) if the frame is deep enough
    let profile_top = m.profile.last().map_or(0.0, |x| x.0);
    let key_skin = KEY_FRONT_SKIN + tex_depth;
    let mut key_depth = (m.depth - key_skin.max(profile_top)).min(KEY_MAX_DEPTH);
    if key_depth < 3.0 {
        key_depth = (m.depth - key_skin).min(KEY_MAX_DEPTH);
    }
    let key_z = m.depth - key_depth;
    if p.joint == Joint::HiddenKey && key_depth < 2.5 {
        return Err(tr!(
            l,
            "The frame is too thin for hidden keys – increase the front wall.",
            "Der Rahmen ist zu dünn für unsichtbare Steckverbindungen – Vorderwand verstärken."
        )
        .into());
    }
    // Dowel holes: teardrop profile (z, half width), printable without supports
    let dowel_r =
        ((m.depth - 2.0 * DOWEL_SKIN - tex_depth - DOWEL_CAP) / (0.917 + 2f64.sqrt())).min(DOWEL_MAX_R);
    if p.joint == Joint::Dowel && dowel_r < DOWEL_MIN_R {
        return Err(tr!(
            l,
            "The frame is too thin for dowel pins – increase the front wall.",
            "Der Rahmen ist zu dünn für Steckdübel – Vorderwand verstärken."
        )
        .into());
    }
    let dowel_profile: Vec<(f64, f64)> = {
        let r = dowel_r;
        let lo = DOWEL_SKIN + tex_depth + 0.917 * r;
        let hi = m.depth - DOWEL_SKIN - 2f64.sqrt() * r + DOWEL_CAP;
        let zc = (lo + hi) / 2.0;
        let pb = (-0.917f64).asin();
        let mut v: Vec<(f64, f64)> = (0..=6)
            .map(|i| {
                let phi = pb + (PI / 4.0 - pb) * i as f64 / 6.0;
                (zc + r * phi.sin(), r * phi.cos())
            })
            .collect();
        let (z45, hw45) = *v.last().unwrap();
        v.push((z45 + hw45 - DOWEL_CAP, DOWEL_CAP));
        v
    };
    let dowel_hw = |z: f64| -> f64 {
        let v = &dowel_profile;
        for w in v.windows(2) {
            if z >= w[0].0 - 1e-9 && z <= w[1].0 + 1e-9 {
                let t = (z - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + t * (w[1].1 - w[0].1);
            }
        }
        0.0
    };
    let dowel_clear = p.tolerance / 2.0;
    let (dowel_z0, dowel_z1) = (dowel_profile[0].0, dowel_profile.last().unwrap().0);

    let rebate_q = m.rebate_q();
    let joint_geo = |c: Cut| -> Result<JointGeo, String> {
        let (u, t) = cut_dirs(c);
        let o = match c {
            Cut::Axis(_) => [0.0, 0.0],
            Cut::Mitre(_) => ring_point(&rebate_q, c),
        };
        let s_of = |q: &Quarter| {
            let pt = ring_point(q, c);
            (pt[0] - o[0]) * u[0] + (pt[1] - o[1]) * u[1]
        };
        let s_in = s_of(&rebate_q);
        match p.joint {
            Joint::Dovetail => {
                let s_out = s_of(&m.outer_q(0.0));
                let head = (s_out - s_in - 3.0 - 2.0 * p.tolerance).max(4.0);
                Ok(JointGeo {
                    o,
                    u,
                    t,
                    s_c: (s_in + s_out) / 2.0,
                    neck: head * 0.6,
                    head,
                    length: (head * 0.8).clamp(4.0, 10.0),
                    clearance: p.tolerance,
                    pins: [0.0; 2],
                    n_pins: 0,
                })
            }
            Joint::HiddenKey => {
                let oq = m.outer_q(key_z);
                let s_out = s_of(&oq);
                let outer_ring = vec![full_ring(&oq)];
                let rebate_ring = vec![full_ring(&rebate_q)];
                let c = p.tolerance;
                let head0 = (s_out - s_in - 2.0 * c - 4.0).min(14.0);
                // Try to place the key fully inside the material (with a minimum wall),
                // moving it towards the inner corner and shrinking it if necessary.
                for step in 0..=10 {
                    let scale = 1.0 - 0.05 * step as f64;
                    let head = head0 * scale;
                    if head < 6.0 {
                        break;
                    }
                    let length = (head * 0.6).clamp(4.0, 8.0);
                    let mid = (s_in + s_out) / 2.0;
                    let mut s_c = mid;
                    while s_c - head / 2.0 - c >= s_in + 1.5 - 1e-9 {
                        let j = JointGeo {
                            o,
                            u,
                            t,
                            s_c,
                            neck: head * 0.55,
                            head,
                            length,
                            clearance: c + WALL,
                            pins: [0.0; 2],
                            n_pins: 0,
                        };
                        let pts: Vec<P2> = j.socket_start().into_iter().chain(j.socket_end()).collect();
                        let ok = pts
                            .iter()
                            .all(|&q| contains(&outer_ring, q) && !contains(&rebate_ring, q));
                        if ok {
                            return Ok(JointGeo { clearance: c, ..j });
                        }
                        s_c -= 0.5;
                    }
                }
                Err(tr!(
                    l,
                    "The frame is too narrow for hidden keys – choose a wider frame.",
                    "Der Rahmen ist zu schmal für unsichtbare Steckverbindungen – Rahmen breiter wählen."
                )
                .into())
            }
            Joint::Dowel => {
                let oq = m.outer_q(dowel_z0);
                let s_out = s_of(&oq);
                let outer_ring = vec![full_ring(&oq)];
                let rebate_ring = vec![full_ring(&rebate_q)];
                let hw = dowel_r + dowel_clear;
                for length in [8.0, 6.5, 5.0] {
                    // positions along the cut where a hole fits completely inside the material
                    let fits_at = |s: f64| {
                        let (a, d) = (hw + WALL, length + dowel_clear + WALL);
                        let j = JointGeo {
                            o,
                            u,
                            t,
                            s_c: s,
                            neck: 0.0,
                            head: 0.0,
                            length: 0.0,
                            clearance: 0.0,
                            pins: [0.0; 2],
                            n_pins: 0,
                        };
                        [(-a, -d), (-a, 0.0), (-a, d), (a, -d), (a, 0.0), (a, d)]
                            .iter()
                            .map(|&(ds, dd)| j.p(s + ds, dd))
                            .all(|q| contains(&outer_ring, q) && !contains(&rebate_ring, q))
                    };
                    let valid: Vec<f64> = (0..)
                        .map(|i| s_in + 0.25 * i as f64)
                        .take_while(|&s| s <= s_out)
                        .filter(|&s| fits_at(s))
                        .collect();
                    let (Some(&lo), Some(&hi)) = (valid.first(), valid.last()) else {
                        continue;
                    };
                    let span = hi - lo;
                    let (pins, n_pins) = if span >= 2.0 * hw + 3.0 {
                        let inset = (span * 0.2).min((span - 2.0 * hw - 3.0) / 2.0);
                        ([lo + inset, hi - inset], 2)
                    } else {
                        ([(lo + hi) / 2.0, 0.0], 1)
                    };
                    return Ok(JointGeo {
                        o,
                        u,
                        t,
                        s_c: (lo + hi) / 2.0,
                        neck: 0.0,
                        head: span + 2.0 * hw,
                        length,
                        clearance: dowel_clear,
                        pins,
                        n_pins,
                    });
                }
                Err(tr!(
                    l,
                    "The frame is too narrow for dowel pins – choose a wider frame.",
                    "Der Rahmen ist zu schmal für Steckdübel – Rahmen breiter wählen."
                )
                .into())
            }
        }
    };
    let edge_type = |z: f64, zm: f64| -> Edge {
        match p.joint {
            Joint::Dovetail => Edge::Dovetail,
            Joint::HiddenKey if zm > key_z => Edge::KeySocket,
            Joint::Dowel if zm > dowel_z0 && zm < dowel_z1 => Edge::Dowel(dowel_hw(z) + dowel_clear),
            _ => Edge::Plain,
        }
    };

    // ---------------- Splitting the frame ----------------
    let outer_q_back = m.outer_q(m.depth);
    let mut split: Option<(Vec<Cut>, Vec<JointGeo>)> = None;
    for cuts in split_candidates(p.joint) {
        if p.always_split && cuts.len() < 4 {
            continue;
        }
        let joints = cuts.iter().map(|&c| joint_geo(c)).collect::<Result<Vec<_>, _>>()?;
        let ok = (0..cuts.len().max(1)).all(|i| {
            fits(
                p,
                &piece_rings(&outer_q_back, Some(&rebate_q), &cuts, &joints, i, edge_type(m.depth, m.depth)),
            )
        });
        if ok {
            split = Some((cuts, joints));
            break;
        }
    }
    let Some((cuts, joints)) = split else {
        let (w, h) = (2.0 * ao, 2.0 * bo);
        let n = if p.joint == Joint::Dovetail { 4 } else { 8 };
        let hint = if p.joint == Joint::Dovetail {
            tr!(
                l,
                " Tip: the 45° mitre joints allow up to 8 pieces.",
                " Tipp: Die Verbindungen mit 45° Gehrung erlauben bis zu 8 Teile."
            )
        } else {
            ""
        };
        return Err(tr!(
            l,
            format!("The frame ({w:.0} x {h:.0} mm) is too large for the print bed even in {n} pieces.{hint}"),
            format!("Der Rahmen ({w:.0} x {h:.0} mm) ist auch in {n} Teilen zu gross für das Druckbett.{hint}")
        ));
    };
    let n_pieces = cuts.len().max(1);
    if n_pieces > 1 {
        info.push(match p.joint {
            Joint::Dovetail => tr!(
                l,
                format!("The frame is split into {n_pieces} pieces joined by dovetails."),
                format!("Der Rahmen wird in {n_pieces} Teile mit Schwalbenschwanz-Verbindungen geteilt.")
            ),
            Joint::HiddenKey => tr!(
                l,
                format!(
                    "The frame is split into {n_pieces} pieces (45° mitres) joined by {} hidden keys.",
                    cuts.len()
                ),
                format!(
                    "Der Rahmen wird in {n_pieces} Teile (45° Gehrung) mit {} unsichtbaren Steckverbindungen geteilt.",
                    cuts.len()
                )
            ),
            Joint::Dowel => {
                let pins: usize = joints.iter().map(|j| j.n_pins).sum();
                tr!(
                    l,
                    format!("The frame is split into {n_pieces} pieces (45° mitres) joined by {pins} dowel pins."),
                    format!("Der Rahmen wird in {n_pieces} Teile (45° Gehrung) mit {pins} Steckdübeln geteilt.")
                )
            }
        });
    }
    let axis_cut = |k: usize| cuts.contains(&Cut::Axis(k));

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
        let oq = &quarter(outer, ao, bo, 0.0).pts;
        let iq = &rebate_q.pts;
        // the top rail (k = 1) runs along the picture width
        let top_is_long = p.picture_width > p.picture_height;
        let mut rails = Vec::new();
        if p.hanger_sides.short() {
            rails.push(if top_is_long { 0 } else { 1 });
        }
        if p.hanger_sides.long() {
            rails.push(if top_is_long { 1 } else { 0 });
        }
        rails.sort();
        for &k in rails.iter().rev() {
            let long = (k == 1) == top_is_long;
            let side_name = if long {
                tr!(l, "long side", "Längsseite")
            } else {
                tr!(l, "short side", "Querseite")
            };
            // half length of the rail (rebate)
            let half = if k == 1 { ar } else { br };
            let mut count = p.hanger_count.clamp(1, 2);
            if count == 1 && axis_cut(k) {
                count = 2;
                info.push(tr!(
                    l,
                    format!(
                        "The rail on the {side_name} is split in the middle: \
                         two hangers are used instead of one."
                    ),
                    format!(
                        "Die Leiste der {side_name} ist in der Mitte geteilt: \
                         es werden zwei statt einer Aufhängung verwendet."
                    )
                ));
            }
            let two = count == 2;
            // extent of a joint on the cut in the middle of this rail
            let joint_ext = cuts
                .iter()
                .zip(&joints)
                .filter(|(c, _)| **c == Cut::Axis(k))
                .map(|(_, j)| (j.head / 2.0).hypot(j.length) + j.clearance)
                .fold(0.0, f64::max);
            let (hw, height) = match p.hanger {
                Hanger::Keyhole => (KH_HEAD_R, KH_TRAVEL + 2.0 * KH_HEAD_R),
                _ => {
                    let len = if two { (half * 0.3).min(30.0) } else { (half * 0.6).min(50.0) };
                    (len / 2.0 + 2.5, ST_OPENING_H + ST_HEAD_ROOM)
                }
            };
            // two hangers at half the rail length; on curved rails (oval) they
            // move closer together until they fit
            let spreads: &[f64] = if two {
                &[0.5, 0.45, 0.4, 0.35, 0.3, 0.25, 0.2]
            } else {
                &[0.0]
            };
            let place = |cx: f64| -> Option<HangerFeature> {
                let samples: Vec<f64> = (0..=8)
                    .map(|i| cx - hw - WALL + (2.0 * (hw + WALL)) * i as f64 / 8.0)
                    .collect();
                let y_in = samples
                    .iter()
                    .map(|&x| rail_extent(iq, k, x))
                    .fold(f64::NEG_INFINITY, f64::max);
                let y_out = samples
                    .iter()
                    .map(|&x| rail_extent(oq, k, x))
                    .fold(f64::INFINITY, f64::min);
                if y_out - y_in < height + 2.0 * WALL {
                    return None;
                }
                let yc = (y_in + y_out) / 2.0;
                let shape = match p.hanger {
                    Hanger::Keyhole => HangerShape::Keyhole {
                        cx,
                        yb: yc - KH_TRAVEL / 2.0,
                        yt: yc + KH_TRAVEL / 2.0,
                    },
                    _ => {
                        let y0 = yc - height / 2.0;
                        HangerShape::Sawtooth {
                            cx,
                            y0,
                            y1: y0 + ST_OPENING_H,
                            len: 2.0 * (hw - 2.5),
                        }
                    }
                };
                Some(HangerFeature { shape, k })
            };
            let found = spreads.iter().find_map(|&f| {
                let xs: Vec<f64> = if two {
                    vec![-half * f, half * f]
                } else {
                    vec![0.0]
                };
                // the two hangers must keep apart and clear of a joint in the middle
                if two
                    && (2.0 * half * f < 2.0 * hw + 10.0 || half * f - hw - WALL < joint_ext + 1.0)
                {
                    return None;
                }
                xs.iter().map(|&cx| place(cx)).collect::<Option<Vec<_>>>()
            });
            // two do not fit (curved rail): one in the middle, unless the rail is split there
            let found = match found {
                None if two && !axis_cut(k) => {
                    let one = place(0.0).map(|h| vec![h]);
                    if one.is_some() {
                        info.push(tr!(
                            l,
                            format!(
                                "There is only room for one hanger in the rail on the {side_name}."
                            ),
                            format!("In der Leiste der {side_name} hat nur eine Aufhängung Platz.")
                        ));
                    }
                    one
                }
                f => f,
            };
            let ok = found.is_some();
            let new = found.unwrap_or_default();
            if ok {
                let (n, name) = (new.len(), p.hanger.name(l));
                hangers.extend(new);
                info.push(tr!(
                    l,
                    format!("Hanger: {n} x {name} in the rail on the {side_name}."),
                    format!("Aufhängung: {n} x {name} in der Leiste der {side_name}.")
                ));
            } else {
                warnings.push(tr!(
                    l,
                    format!(
                        "The rail on the {side_name} is too narrow for the selected hanger – \
                         please choose a wider frame. The hanger was omitted there."
                    ),
                    format!(
                        "Die Rahmenleiste der {side_name} ist zu schmal für die gewählte Aufhängung – \
                         bitte Rahmen breiter wählen. Die Aufhängung wurde dort weggelassen."
                    )
                ));
            }
        }
    }

    // ---------------- Back panel (split) ----------------
    let ap = ar - PANEL_GAP;
    let bp = br - PANEL_GAP;
    let bp_q = quarter(inner, ap, bp, 0.0);
    let bp_joint = |c: Cut, scale: f64| -> JointGeo {
        let (u, t) = cut_dirs(c);
        let s_out = match c {
            Cut::Axis(k) if k % 2 == 0 => ap,
            _ => bp,
        };
        let head = (s_out * 0.35).min(14.0) * scale;
        JointGeo {
            o: [0.0, 0.0],
            u,
            t,
            s_c: s_out / 2.0,
            neck: head * 0.6,
            head,
            length: (head * 0.7).min(9.0),
            clearance: p.tolerance,
            pins: [0.0; 2],
            n_pins: 0,
        }
    };
    let mut bp_split = None;
    'search: for cuts in split_candidates(Joint::Dovetail) {
        // shorter dovetails if the normal ones make a piece too large
        for scale in [1.0, 0.75, 0.55] {
            let joints: Vec<JointGeo> = cuts.iter().map(|&c| bp_joint(c, scale)).collect();
            if (0..cuts.len().max(1))
                .all(|i| fits(p, &piece_rings(&bp_q, None, &cuts, &joints, i, Edge::Dovetail)))
            {
                bp_split = Some((cuts, joints));
                break 'search;
            }
        }
    }
    let (bp_cuts, bp_joints) = bp_split.ok_or(tr!(
        l,
        "The back panel is too large for the print bed.",
        "Die Rückwand ist zu gross für das Druckbett."
    ))?;
    let bp_pieces = bp_cuts.len().max(1);

    // ---------------- Stand legs (slots in the side rails) ----------------
    // y range of the slot (cavity) and x centres of the two slots
    let leg_len = 2.0 * LEG_HOOK + LEG_STEM + 2.0 * LEG_CLEAR;
    let mut leg_slot: Option<(f64, Vec<f64>)> = None; // (y0, x centres)
    if p.stand == Stand::BackLegs {
        let oq_back = quarter(outer, ao, bo, 0.0);
        // keep-out circles of the corner joints
        let joint_circles: Vec<(P2, f64)> = cuts
            .iter()
            .zip(&joints)
            .filter(|(c, _)| matches!(c, Cut::Mitre(_)))
            .map(|(_, j)| (j.center(), (j.head / 2.0).hypot(j.length) + j.clearance + 3.0))
            .collect();
        let side_cut = |y0: f64, y1: f64| {
            cuts.iter().zip(&joints).any(|(c, j)| {
                matches!(c, Cut::Axis(0) | Cut::Axis(2)) && {
                    let w = j.length + j.clearance + 4.0;
                    y1 > -w && y0 < w
                }
            })
        };
        let place = |y0: f64, hs: &[HangerFeature]| -> Option<Vec<f64>> {
            let y1 = y0 + leg_len;
            let (ya, yb) = (y0 - 3.0, y1 + 3.0); // incl. the shoulder of the leg
            if yb > bo - 10.0 || ya < -bo + 8.0 || side_cut(ya, yb) {
                return None;
            }
            let mut xs = Vec::new();
            for sign in [1.0, -1.0] {
                let ys: Vec<f64> = (0..=6).map(|i| y0 + (y1 - y0) * i as f64 / 6.0).collect();
                let x_in = ys.iter().map(|&y| rail_extent(&rebate_q.pts, 0, y)).fold(0.0, f64::max);
                let x_out = ys.iter().map(|&y| rail_extent(&oq_back.pts, 0, y)).fold(f64::INFINITY, f64::min);
                let hw = LEG_THICK / 2.0 + LEG_CLEAR;
                if x_out - x_in < 2.0 * (hw + WALL) {
                    return None;
                }
                let xc = sign * (x_in + x_out) / 2.0;
                let rect = [xc - hw - 2.0, y0 - 2.0, xc + hw + 2.0, y1 + 2.0];
                let dist_rect = |c: P2| {
                    let dx = (rect[0] - c[0]).max(c[0] - rect[2]).max(0.0);
                    let dy = (rect[1] - c[1]).max(c[1] - rect[3]).max(0.0);
                    dx.hypot(dy)
                };
                if joint_circles.iter().any(|(c, r)| dist_rect(*c) < *r) {
                    return None;
                }
                for h in hs {
                    let c = h.center();
                    let r = h.half_width().max(KH_TRAVEL / 2.0 + KH_HEAD_R) + 2.0;
                    if dist_rect(c) < r {
                        return None;
                    }
                }
                xs.push(xc);
            }
            Some(xs)
        };
        // at about 40 % of the frame height, searching up and down from there
        let target = -0.2 * bo - leg_len / 2.0;
        let search = |hs: &[HangerFeature]| {
            (0..200).find_map(|step| {
                let y0 = target + (step / 2) as f64 * if step % 2 == 0 { 1.0 } else { -1.0 };
                place(y0, hs).map(|xs| (y0, xs))
            })
        };
        leg_slot = search(&hangers);
        // the stand has priority over hangers in the side rails
        if leg_slot.is_none() && hangers.iter().any(|h| h.k % 2 == 0) {
            let top: Vec<HangerFeature> = hangers.iter().filter(|h| h.k % 2 == 1).cloned().collect();
            leg_slot = search(&top);
            if leg_slot.is_some() {
                hangers = top;
                info.push(tr!(
                    l,
                    "The hangers in the side rails were omitted to make room for the stand legs.",
                    "Die Aufhängungen in den Seitenleisten wurden zugunsten der Stützbeine weggelassen."
                )
                .into());
            }
        }
        if leg_slot.is_none() {
            warnings.push(
                tr!(
                    l,
                    "The side rails are too narrow (or occupied) for the stand legs – \
                     choose a wider frame. The stand was omitted.",
                    "Die Seitenleisten sind zu schmal (oder belegt) für die Stützbeine – \
                     bitte Rahmen breiter wählen. Der Standfuss wurde weggelassen."
                )
                .into(),
            );
        }
    }
    let side_blocks: Vec<(f64, f64)> = leg_slot
        .iter()
        .map(|(y0, _)| (y0 - 3.0, y0 + leg_len + 3.0))
        .collect();

    // ---------------- Back panel fasteners ----------------
    let mut blocked_axis = [None; 4];
    let mut blocked_circles: Vec<(P2, f64)> = Vec::new();
    for (c, j) in cuts.iter().zip(&joints) {
        if let Cut::Axis(k) = c {
            blocked_axis[*k] = Some(j.length + j.clearance + 9.0);
        }
        if p.joint != Joint::Dowel {
            let r = ((j.head / 2.0).powi(2) + j.length.powi(2)).sqrt() + j.clearance;
            blocked_circles.push((j.center(), r + PEG_HEAD_R + 1.5));
        }
    }
    // snap slots must not cross the cuts of the back panel
    let snap_len = (ar.min(br) - 8.0).clamp(14.0, 30.0);
    let mut panel_axis = [None; 4];
    if p.back_fix == BackFix::SnapTabs {
        for (c, j) in bp_cuts.iter().zip(&bp_joints) {
            if let Cut::Axis(k) = c {
                panel_axis[*k] = Some(j.length + j.clearance + 2.0);
            }
        }
    }
    let outer_back = vec![full_ring(&quarter(outer, ao, bo, 0.0))];
    // pocket of a recessed turn button (in the plane)
    let button_pocket = |a: &Anchor| -> Vec<Vec<P2>> {
        use geo::BooleanOps;
        let r = BUTTON_SWEEP + 1.0;
        let sh = BUTTON_R + 0.6;
        let (t0, t1) = if a.dir > 0.0 { (-sh, r) } else { (-r, sh) };
        let clip = local_rect(a.peg, a.t, a.n, t0, t1, -r, sh);
        let disc = circle(a.peg, BUTTON_SWEEP, 48);
        mp_to_rings(&rings_to_mp(&[disc]).intersection(&rings_to_mp(&[clip])))
    };
    type Check<'a> = Box<dyn Fn(&Anchor) -> bool + 'a>;
    let (reach, short, dirs, check): (f64, f64, Vec<f64>, Check) = match p.back_fix {
        BackFix::TurnButtons => (BUTTON_R, BUTTON_R, vec![0.0], Box::new(|_: &Anchor| true)),
        BackFix::RecessedButtons => (
            BUTTON_SWEEP,
            BUTTON_R + 0.6,
            vec![1.0, -1.0],
            Box::new(|a: &Anchor| {
                // the pocket must stay inside the frame with a minimum wall
                let lim = BUTTON_R + 0.6 + WALL;
                let r = BUTTON_SWEEP + WALL;
                (0..36).all(|i| {
                    let th = TAU * i as f64 / 36.0;
                    let ct = r * th.cos();
                    let ct = if a.dir > 0.0 { ct.max(-lim) } else { ct.min(lim) };
                    let cn = (r * th.sin()).min(lim);
                    let q = [
                        a.peg[0] + ct * a.t[0] + cn * a.n[0],
                        a.peg[1] + ct * a.t[1] + cn * a.n[1],
                    ];
                    contains(&outer_back, q)
                })
            }),
        ),
        BackFix::SnapTabs => {
            let r = SNAP_NUB_W / 2.0 + 1.5;
            (r, r, vec![0.0], Box::new(|_: &Anchor| true))
        }
    };
    // snap pockets are shallow: hangers further away from the rebate do not interfere
    let near_hangers: Vec<HangerFeature> = hangers
        .iter()
        .copied()
        .filter(|h| {
            if p.back_fix != BackFix::SnapTabs {
                return true;
            }
            let y_min = h.local_bottom();
            let hw = h.half_width();
            let cx = h.local_center()[0];
            let y_reb = [cx - hw, cx, cx + hw]
                .iter()
                .map(|&x| rail_extent(&rebate_q.pts, h.k, x))
                .fold(f64::NEG_INFINITY, f64::max);
            y_min - y_reb < SNAP_ENGAGE + SNAP_CLEAR + WALL
        })
        .collect();
    let (anchors, missing) = anchor_positions(
        &m,
        &blocked_axis,
        &blocked_circles,
        &near_hangers,
        &foot_x,
        foot_width,
        &side_blocks,
        reach,
        short,
        &dirs,
        &panel_axis,
        if p.back_fix == BackFix::SnapTabs { snap_len / 2.0 + 2.0 } else { 0.0 },
        check.as_ref(),
    );
    if missing > 0 {
        let sides = (0..4).filter(|k| anchors.iter().any(|a| a.k == *k)).count();
        let msg = tr!(
            l,
            format!(
                "{missing} back panel fastener(s) omitted for lack of space (joints, hanger, feet); \
                 {} remain on {sides} sides.",
                anchors.len()
            ),
            format!(
                "{missing} Rückwandbefestigung(en) aus Platzgründen weggelassen (Verbindungen, \
                 Aufhängung, Füsse); {} verbleiben auf {sides} Seiten.",
                anchors.len()
            )
        );
        if sides >= 3 {
            info.push(msg);
        } else {
            warnings.push(msg);
        }
    }
    let buttons = p.back_fix != BackFix::SnapTabs;
    let pegs: Vec<P2> = if buttons { anchors.iter().map(|a| a.peg).collect() } else { Vec::new() };
    // z where the turn buttons rest (= back of the back panel)
    let button_z = m.depth - recess;
    let panel_z = button_z - p.back_panel_thickness;
    let nub_h = p.back_panel_thickness / 2.0;
    // frame pockets: (z0, z1, contour, test point inside the frame)
    let mut pockets: Vec<(f64, f64, Vec<Vec<P2>>, P2)> = Vec::new();
    for a in &anchors {
        let inside = [a.edge[0] + 0.6 * a.n[0], a.edge[1] + 0.6 * a.n[1]];
        match p.back_fix {
            BackFix::TurnButtons => {}
            BackFix::RecessedButtons => pockets.push((button_z, m.depth, button_pocket(a), inside)),
            BackFix::SnapTabs => {
                let hw = SNAP_NUB_W / 2.0 + 0.3;
                pockets.push((
                    panel_z - 0.2,
                    panel_z + nub_h + SNAP_CLEAR,
                    vec![local_rect(a.edge, a.t, a.n, -hw, hw, -1.0, SNAP_ENGAGE + SNAP_CLEAR)],
                    inside,
                ));
            }
        }
    }
    let n_fasteners = anchors.len();
    // slots for the stand legs: opening under the lip, cavity below it for the hook
    if let Some((y0, xs)) = &leg_slot {
        let (y0, y1) = (*y0, *y0 + leg_len);
        let hw = LEG_THICK / 2.0 + LEG_CLEAR;
        for &xc in xs {
            let r = |ya: f64, yb: f64| vec![vec![[xc - hw, ya], [xc + hw, ya], [xc + hw, yb], [xc - hw, yb]]];
            let inside = [xc, (y0 + y1) / 2.0];
            pockets.push((m.depth - LEG_LIP, m.depth, r(y0 + LEG_HOOK, y1), inside));
            pockets.push((m.depth - LEG_LIP - LEG_CAV, m.depth - LEG_LIP, r(y0, y1), inside));
        }
    }

    // ---------------- Front texture ----------------
    let pattern = if p.texture != Texture::None {
        match crate::texture::Pattern::new(p) {
            Ok(pat) => Some(pat),
            Err(e) => {
                warnings.push(tr!(
                    l,
                    format!("Texture omitted: {e}"),
                    format!("Textur weggelassen: {e}")
                ));
                None
            }
        }
    } else {
        None
    };
    let tex_res = p.texture_resolution.clamp(0.15, 2.0);

    // ---------------- Frame pieces ----------------
    let mut parts = Vec::new();
    let mut assembly: Vec<(Mesh, [u8; 3])> = Vec::new();
    let mut zs = vec![0.0, m.depth, m.front];
    if m.inner_chamfer > 0.0 {
        zs.push(m.inner_chamfer);
    }
    zs.extend(m.profile.iter().map(|x| x.0));
    if p.joint == Joint::HiddenKey && !cuts.is_empty() {
        zs.push(key_z);
    }
    if p.joint == Joint::Dowel && !cuts.is_empty() {
        zs.extend(dowel_profile.iter().map(|x| x.0));
    }
    for pi in 0..n_pieces {
        let reference = piece_rings(&outer_q_back, Some(&rebate_q), &cuts, &joints, pi, Edge::Plain);
        let my_hangers: Vec<HangerFeature> = hangers
            .iter()
            .copied()
            .filter(|h| contains(&reference, h.center()))
            .collect();
        let my_pockets: Vec<&(f64, f64, Vec<Vec<P2>>, P2)> =
            pockets.iter().filter(|x| contains(&reference, x.3)).collect();
        let mut zs = zs.clone();
        for h in &my_hangers {
            zs.extend(h.z_planes(m.depth));
        }
        for x in &my_pockets {
            zs.push(x.0);
            zs.push(x.1);
        }
        zs.retain(|&z| z >= 0.0 && z <= m.depth);
        zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

        let rings = |z: f64, zm: f64| -> Vec<Vec<P2>> {
            let oq = m.outer_q(z);
            let iq = if zm < m.front {
                quarter(m.inner, m.aw, m.bw, (m.inner_chamfer - z).max(0.0))
            } else {
                m.rebate_q()
            };
            let mut rs = piece_rings(&oq, Some(&iq), &cuts, &joints, pi, edge_type(z, zm));
            let cut: Vec<Vec<P2>> = my_pockets
                .iter()
                .filter(|x| zm > x.0 && zm < x.1)
                .flat_map(|x| x.2.iter().cloned())
                .collect();
            // hanger holes that keep clear of the pockets are added after the
            // boolean operation, which could move their vertices slightly
            let mut separate = Vec::new();
            for h in &my_hangers {
                if let Some(r) = h.ring(m.depth, z, zm) {
                    let rb = bbox(&r);
                    if cut.iter().any(|c| bbox_overlap(&rb, &bbox(c), 0.5)) {
                        rs.push(rev(r));
                    } else {
                        separate.push(rev(r));
                    }
                }
            }
            let mut rs = if cut.is_empty() {
                rs
            } else {
                boolean(&rs, &[], &cut)
            };
            rs.extend(separate);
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
        for c in pegs.iter().filter(|c| contains(&reference, **c)) {
            layers.extend(peg_layers(*c, button_z));
        }
        let mut mesh = build_mesh(&layers);
        if let Some(pat) = &pattern {
            if let Err(e) =
                crate::texture::apply_front(&mut mesh, pat, tex_depth, p.texture_border.max(0.0), tex_res)
            {
                warnings.push(tr!(
                    l,
                    format!("Texture could not be applied: {e}"),
                    format!("Textur konnte nicht aufgebracht werden: {e}")
                ));
            }
        }
        assembly.push((mesh.clone(), if pi % 2 == 0 { WOOD_A } else { WOOD_B }));
        mesh.rotate_z(fit_angle(p, &reference).unwrap_or(0.0));
        mesh.center_on_bed();
        let single = n_pieces == 1;
        parts.push(Part {
            name: if single {
                tr!(l, "Frame", "Rahmen").to_string()
            } else {
                let (n, pos) = (pi + 1, piece_position(&reference, ao, bo, l));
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
    for pi in 0..bp_pieces {
        let rings = piece_rings(&bp_q, None, &bp_cuts, &bp_joints, pi, Edge::Dovetail);
        let pos = piece_position(&rings, ap, bp, l);
        let angle = fit_angle(p, &rings).unwrap_or(0.0);
        let t = p.back_panel_thickness;
        let mut layers = Vec::new();
        let mine: Vec<&Anchor> = if p.back_fix == BackFix::SnapTabs {
            anchors
                .iter()
                .filter(|a| contains(&rings, [a.edge[0] - 2.0 * a.n[0], a.edge[1] - 2.0 * a.n[1]]))
                .collect()
        } else {
            Vec::new()
        };
        if mine.is_empty() {
            layers.push(Layer::prism(0.0, t, rings.clone()));
        } else {
            // slot behind the spring beam (follows the edge, also on ovals)
            let slots: Vec<Vec<P2>> = mine
                .iter()
                .map(|a| {
                    let (d0, d1) = (-PANEL_GAP - SNAP_BEAM, -PANEL_GAP - SNAP_BEAM - SNAP_SLOT);
                    let mut r = edge_path(&m, a, snap_len, d0, 12);
                    r.extend(edge_path(&m, a, snap_len, d1, 12).into_iter().rev());
                    if ring_area(&r) < 0.0 {
                        r.reverse();
                    }
                    r
                })
                .collect();
            // nub: 45° lead-in at the bottom (in 0.2 mm steps), then straight
            let nub = |reach: f64| -> Vec<Vec<P2>> {
                let hw = SNAP_NUB_W / 2.0;
                mine.iter()
                    .map(|a| local_rect(a.edge, a.t, a.n, -hw, hw, -PANEL_GAP - 1.0, reach))
                    .collect()
            };
            let steps = 4;
            let ramp = SNAP_ENGAGE + PANEL_GAP;
            for i in 0..steps {
                let (z0, z1) = (ramp * i as f64 / steps as f64, ramp * (i + 1) as f64 / steps as f64);
                let reach = -PANEL_GAP + ramp * (i + 1) as f64 / steps as f64;
                layers.push(Layer::prism(z0, z1, boolean(&rings, &nub(reach), &slots)));
            }
            layers.push(Layer::prism(ramp, nub_h, boolean(&rings, &nub(SNAP_ENGAGE), &slots)));
            layers.push(Layer::prism(nub_h, t, boolean(&rings, &[], &slots)));
        }
        let mut mesh = build_mesh(&layers);
        let mut placed = mesh.clone();
        placed.translate([0.0, 0.0, panel_z]);
        assembly.push((placed, PANEL));
        mesh.rotate_z(angle);
        mesh.center_on_bed();
        let (name, file) = if bp_pieces == 1 {
            (tr!(l, "Back panel", "Rückwand").to_string(), "back_panel.stl".to_string())
        } else {
            let n = pi + 1;
            (
                tr!(l, format!("Back panel piece {n} – {pos}"), format!("Rückwand Teil {n} – {pos}")),
                format!("back_panel_piece_{n}.stl"),
            )
        };
        parts.push(Part { name, file, mesh });
    }

    // ---------------- Turn buttons ----------------
    let button = turn_button_mesh();
    if buttons && !pegs.is_empty() {
    for q in &pegs {
        // turn the button towards the back panel
        let (dx, dy) = (q[0].abs() - ar, q[1].abs() - br);
        let dir: P2 = if dy > dx {
            [0.0, -q[1].signum()]
        } else {
            [-q[0].signum(), 0.0]
        };
        let mut b = button.clone();
        b.rotate_z(dir[1].atan2(dir[0]).to_degrees());
        b.translate([q[0], q[1], button_z]);
        assembly.push((b, HARDWARE));
    }
    let mut button_plate = Mesh::default();
    let columns = 4usize;
    for i in 0..pegs.len() {
        let (r, c) = (i / columns, i % columns);
        button_plate.append(&button, [c as f64 * 22.0, r as f64 * 14.0, 0.0]);
    }
    button_plate.center_on_bed();
    parts.push(Part {
        name: tr!(
            l,
            format!("Turn buttons ({} pcs)", pegs.len()),
            format!("Drehriegel ({} Stück)", pegs.len())
        ),
        file: "turn_buttons.stl".into(),
        mesh: button_plate,
    });
    }

    // ---------------- Hidden keys ----------------
    if p.joint == Joint::HiddenKey && !cuts.is_empty() {
        let thickness = key_depth - 0.2;
        let mut plate = Mesh::default();
        let mut x = 0.0;
        for j in &joints {
            let key = key_mesh(j, thickness);
            let mut placed = key.clone();
            placed.rotate_z(j.u[1].atan2(j.u[0]).to_degrees());
            let c = j.center();
            placed.translate([c[0], c[1], key_z]);
            assembly.push((placed, CONNECTOR));
            plate.append(&key, [x + j.head / 2.0, 0.0, 0.0]);
            x += j.head + 4.0;
        }
        plate.center_on_bed();
        parts.push(Part {
            name: tr!(
                l,
                format!("Hidden keys ({} pcs)", joints.len()),
                format!("Steckkeile ({} Stück)", joints.len())
            ),
            file: "hidden_keys.stl".into(),
            mesh: plate,
        });
    }

    // ---------------- Dowel pins ----------------
    let n_dowels: usize = if p.joint == Joint::Dowel {
        joints.iter().map(|j| j.n_pins).sum()
    } else {
        0
    };
    if n_dowels > 0 {
        let length = joints.iter().map(|j| j.length).fold(f64::INFINITY, f64::min);
        let pin = dowel_mesh(&dowel_profile, 2.0 * length - 1.0);
        for j in &joints {
            for &sp in &j.pins[..j.n_pins] {
                let mut placed = dowel_mesh(&dowel_profile, 2.0 * j.length - 1.0);
                placed.rotate_z(j.t[1].atan2(j.t[0]).to_degrees());
                let c = j.p(sp, 0.0);
                placed.translate([c[0], c[1], dowel_z0]);
                assembly.push((placed, CONNECTOR));
            }
        }
        let mut plate = Mesh::default();
        for i in 0..n_dowels {
            plate.append(&pin, [0.0, i as f64 * (2.0 * dowel_r + 3.0), 0.0]);
        }
        plate.center_on_bed();
        parts.push(Part {
            name: tr!(
                l,
                format!("Dowel pins ({n_dowels} pcs)"),
                format!("Steckdübel ({n_dowels} Stück)")
            ),
            file: "dowel_pins.stl".into(),
            mesh: plate,
        });
    }

    // ---------------- Stand legs ----------------
    let mut n_legs = 0;
    if let Some((y0, xs)) = &leg_slot {
        let tilt = p.tilt.clamp(5.0, 35.0);
        let rings = leg_profile(*y0, m.bo, m.depth, tilt);
        let leg = build_mesh(&[Layer::prism(0.0, LEG_THICK, rings.clone())]);
        // assembly: (a, b, w) -> (x, y, z)
        for &xc in xs {
            let mut f = leg.clone();
            for v in &mut f.vertices {
                *v = [xc + v[2] - LEG_THICK / 2.0, v[0], m.depth + v[1]];
            }
            assembly.push((f, HARDWARE));
        }
        n_legs = xs.len();
        // print plate: both legs lying flat next to each other
        let angle = fit_angle(p, &rings).unwrap_or(0.0);
        let mut one = leg.clone();
        one.rotate_z(angle);
        let (lo, hi) = one.bbox();
        let mut plate = Mesh::default();
        let gap = 4.0;
        let side_by_side = 2.0 * (hi[1] - lo[1]) + gap <= p.bed_y - 2.0 * BED_MARGIN;
        for i in 0..n_legs {
            let off = if side_by_side {
                [0.0, i as f64 * (hi[1] - lo[1] + gap), 0.0]
            } else {
                [i as f64 * (hi[0] - lo[0] + gap), 0.0, 0.0]
            };
            plate.append(&one, off);
        }
        plate.center_on_bed();
        let (plo, phi) = plate.bbox();
        if fit_angle(p, &rings).is_none() {
            warnings.push(tr!(
                l,
                "The stand legs are too long for the print bed – reduce the tilt or the frame size.",
                "Die Stützbeine sind zu lang für das Druckbett – Neigung oder Rahmengrösse verkleinern."
            ).into());
        }
        let plate_fits = phi[0] - plo[0] <= p.bed_x && phi[1] - plo[1] <= p.bed_y;
        if plate_fits {
            parts.push(Part {
                name: tr!(l, format!("Stand legs ({n_legs} pcs)"), format!("Stützbeine ({n_legs} Stück)")),
                file: "stand_legs.stl".into(),
                mesh: plate,
            });
        } else {
            one.center_on_bed();
            parts.push(Part {
                name: tr!(
                    l,
                    format!("Stand leg (print {n_legs} x)"),
                    format!("Stützbein ({n_legs} x drucken)")
                ),
                file: "stand_leg.stl".into(),
                mesh: one,
            });
        }
    }

    // ---------------- Feet ----------------
    if !foot_x.is_empty() {
        let rings = foot_profile(m.depth, p.tilt.clamp(0.0, 35.0), 2.0 * m.bo);
        let foot = build_mesh(&[Layer::prism(0.0, foot_width, rings)]);
        // assembly: profile (u backwards, v up) -> frame (slot axis = +y, across = +z)
        {
            let tilt = p.tilt.clamp(0.0, 35.0);
            let th = tilt.to_radians();
            let hb = foot_slot_height(m.depth, tilt);
            let (e, n) = ([th.sin(), th.cos()], [th.cos(), -th.sin()]);
            for &fx in &foot_x {
                let mut f = foot.clone();
                for v in &mut f.vertices {
                    let (du, dv) = (v[0], v[1] - hb);
                    let a = du * e[0] + dv * e[1];
                    let b = du * n[0] + dv * n[1];
                    // x mirrored to keep the orientation of the triangles
                    *v = [fx - (v[2] - foot_width / 2.0), -m.bo + a, m.depth / 2.0 + b];
                }
                assembly.push((f, HARDWARE));
            }
        }
        let (lo, hi) = foot.bbox();
        let mut plate = Mesh::default();
        for i in 0..foot_x.len() {
            plate.append(&foot, [0.0, i as f64 * (hi[1] - lo[1] + 6.0), 0.0]);
        }
        plate.center_on_bed();
        parts.push(Part {
            name: tr!(
                l,
                format!("Stand feet ({} pcs)", foot_x.len()),
                format!("Standfüsse ({} Stück)", foot_x.len())
            ),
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
                format!(
                    "Interner Hinweis: {name} hat {open} offene Kanten – bitte im Slicer reparieren lassen."
                )
            ));
        }
    }

    // ---------------- Info ----------------
    let (ow, oh, dp, bt) = (2.0 * ao, 2.0 * bo, m.depth, PEG_TOTAL);
    info.insert(
        0,
        if p.back_fix == BackFix::TurnButtons {
            tr!(
                l,
                format!("Outer size {ow:.1} x {oh:.1} mm, depth {dp:.1} mm (+{bt:.1} mm turn buttons)"),
                format!("Aussenmass {ow:.1} x {oh:.1} mm, Tiefe {dp:.1} mm (+{bt:.1} mm Drehriegel)")
            )
        } else {
            tr!(
                l,
                format!("Outer size {ow:.1} x {oh:.1} mm, depth {dp:.1} mm (flat back)"),
                format!("Aussenmass {ow:.1} x {oh:.1} mm, Tiefe {dp:.1} mm (flache Rückseite)")
            )
        },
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
        n_fasteners,
        n_pieces,
        bp_pieces,
        if p.joint == Joint::HiddenKey { cuts.len() } else { 0 },
        n_dowels,
        &hangers,
        foot_x.len(),
        n_legs,
    );

    // picture (with glass) in the rebate
    {
        let q = quarter(inner, p.picture_width / 2.0, p.picture_height / 2.0, 0.0);
        let t = (p.glass() + p.picture_thickness).max(0.3);
        let pic = build_mesh(&[Layer::prism(m.front, m.front + t, vec![full_ring(&q)])]);
        assembly.push((pic, PICTURE));
    }
    // turn over: front facing up, as seen from the front
    for (mesh, _) in &mut assembly {
        mesh.flip_front_up();
    }

    Ok(Design {
        assembly,
        parts,
        warnings,
        info,
        instructions,
    })
}

/// Places the back panel fasteners along the rebate sides. A fastener extends
/// `reach` along the side from its centre in direction `dir` (both ways for
/// dir = 0) and `short` the other way; `dirs` are the directions to try.
/// In the back panel it extends `panel_reach` both ways and must keep clear of
/// the panel cuts `panel_axis`. `ok` can veto a position.
#[allow(clippy::too_many_arguments)]
fn anchor_positions(
    m: &Dims,
    blocked_axis: &[Option<f64>; 4],
    blocked_circles: &[(P2, f64)],
    hangers: &[HangerFeature],
    foot_x: &[f64],
    foot_width: f64,
    side_blocks: &[(f64, f64)],
    reach: f64,
    short: f64,
    dirs: &[f64],
    panel_axis: &[Option<f64>; 4],
    panel_reach: f64,
    ok: &dyn Fn(&Anchor) -> bool,
) -> (Vec<Anchor>, usize) {
    let oval = matches!(m.inner, Outline::Ellipse);
    let span = |dir: f64| -> (f64, f64) {
        if dir > 0.0 {
            (-short, reach)
        } else if dir < 0.0 {
            (-reach, short)
        } else {
            (-reach, reach)
        }
    };
    let mut res: Vec<Anchor> = Vec::new();
    let mut missing = 0;
    for k in 0..4usize {
        let half = if k % 2 == 0 { m.br } else { m.ar };
        let mut n = ((2.0 * half / 110.0).round() as usize).max(1);
        if blocked_axis[k].is_some() && n % 2 == 1 {
            n += 1;
        }
        // keep-out zones along the side (without the size of the fastener)
        let mut blocked: Vec<(f64, f64)> = Vec::new();
        if let Some(w) = blocked_axis[k] {
            let w = w - BUTTON_R;
            blocked.push((-w, w));
        }
        for h in hangers.iter().filter(|h| h.k == k) {
            // position along the side (s runs along t, see side_point)
            let (_, t) = cut_dirs(Cut::Axis(k));
            let c = h.center();
            let c = c[0] * t[0] + c[1] * t[1];
            let w = h.half_width() + 3.0;
            blocked.push((c - w, c + w));
        }
        if k == 3 {
            for &fx in foot_x {
                let w = foot_width / 2.0 + 4.0;
                blocked.push((fx - w, fx + w));
            }
        }
        // slots of the stand legs in the side rails (s = y on side 0, -y on side 2)
        for &(y0, y1) in side_blocks {
            match k {
                0 => blocked.push((y0, y1)),
                2 => blocked.push((-y1, -y0)),
                _ => {}
            }
        }
        let anchor = |s: f64, dir: f64| -> Anchor {
            let (peg, _) = side_point(m, k, s, PEG_OFFSET);
            let (edge, n) = side_point(m, k, s, 0.0);
            Anchor {
                k,
                s,
                peg,
                edge,
                n,
                t: [-n[1], n[0]],
                dir,
            }
        };
        let free = |a: &Anchor, res: &[Anchor]| {
            let (lo, hi) = span(a.dir);
            let (s0, s1) = (a.s + lo, a.s + hi);
            let (p0, p1) = (a.s - panel_reach, a.s + panel_reach);
            let inner_ok = if oval {
                s0 + BUTTON_R >= -half * 0.6 && s1 - BUTTON_R <= half * 0.6
            } else {
                true
            };
            // peg positions covered by the fastener (for the round keep-out zones)
            let (c0, c1) = (s0 + BUTTON_R, (s1 - BUTTON_R).max(s0 + BUTTON_R));
            let samples: Vec<P2> = (0..=8)
                .map(|i| side_point(m, k, c0 + (c1 - c0) * i as f64 / 8.0, PEG_OFFSET).0)
                .collect();
            s0.min(p0) >= -(half - 4.0)
                && s1.max(p1) <= half - 4.0
                && panel_axis[k].is_none_or(|w| p1 < -w || p0 > w)
                && inner_ok
                && blocked.iter().all(|&(b0, b1)| s1 < b0 || s0 > b1)
                && blocked_circles.iter().all(|(c, r)| {
                    samples.iter().all(|q| (q[0] - c[0]).hypot(q[1] - c[1]) > *r)
                })
                && res.iter().all(|r| {
                    if r.k == k && !oval {
                        let (rl, rh) = span(r.dir);
                        let (rl, rh) = (rl.min(-panel_reach), rh.max(panel_reach));
                        s1.max(p1) < r.s + rl || s0.min(p0) > r.s + rh
                    } else {
                        // on ovals the sides merge: keep the whole fasteners apart
                        let ext = |x: &Anchor| {
                            let (l, h) = span(x.dir);
                            l.abs().max(h).max(panel_reach)
                        };
                        let min = if oval { ext(a) + ext(r) + 2.0 } else { 2.0 * BUTTON_R };
                        (r.peg[0] - a.peg[0]).hypot(r.peg[1] - a.peg[1]) > min
                    }
                })
                && ok(a)
        };
        for i in 0..n {
            let s0 = (i as f64 + 0.5) / n as f64 * 2.0 * half - half;
            let mut found = None;
            'search: for step in 0..200 {
                let delta = (step / 2) as f64 * 2.0 * if step % 2 == 0 { 1.0 } else { -1.0 };
                for &dir in dirs {
                    // prefer pointing away from the centre of the side
                    let dir = if s0 < 0.0 { -dir } else { dir };
                    let a = anchor(s0 + delta, dir);
                    if free(&a, &res) {
                        found = Some(a);
                        break 'search;
                    }
                }
            }
            match found {
                Some(a) => res.push(a),
                None => missing += 1,
            }
        }
    }
    (res, missing)
}

#[allow(clippy::too_many_arguments)]
fn instructions(
    p: &Params,
    m: &Dims,
    parts: &[Part],
    n_fasteners: usize,
    frame_pieces: usize,
    bp_pieces: usize,
    n_keys: usize,
    n_dowels: usize,
    hangers: &[HangerFeature],
    feet: usize,
    legs: usize,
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
",
        "\nDRUCKEN\n\
         \x20 * Alle Teile sind bereits in Druckrichtung ausgerichtet – keine Stützen nötig.\n\
         \x20 * Der Rahmen liegt mit der Sichtseite auf dem Bett (glatte Front).\n\
         \x20 * Empfehlung: PLA/PETG, 0.2 mm Schichthöhe, 3 Perimeter, 15–20 % Infill.\n\
"
    );
    s += match p.back_fix {
        BackFix::SnapTabs => tr!(
            l,
            "  * Back panel: print it with the side that has the small nubs on the bed \
             (as exported); 3 perimeters make the spring tabs durable. PETG is more forgiving than PLA.\n",
            "  * Rückwand: mit der Seite der kleinen Rastnasen auf dem Bett drucken (wie exportiert); \
             3 Perimeter machen die Federlaschen haltbar. PETG ist nachsichtiger als PLA.\n"
        ),
        _ => tr!(
            l,
            "  * Turn buttons and pegs: at least 3 perimeters, 100 % infill for the pegs.\n",
            "  * Drehriegel und Zapfen: mindestens 3 Perimeter, 100 % Infill für die Zapfen.\n"
        ),
    };
    if p.texture != Texture::None {
        let (td, z) = (p.texture_depth, p.texture_depth + 0.4);
        s += &tr!(
            l,
            format!(
                "  * Front texture: it is pressed up to {td:.1} mm into the face that lies on the bed. \
                 For fine detail print the first {z:.1} mm with 0.1 mm layers (height range modifier \
                 or variable layer height). A smooth PEI sheet shows the texture best.\n"
            ),
            format!(
                "  * Front-Textur: Sie ist bis {td:.1} mm in die Fläche auf dem Druckbett eingeprägt. \
                 Für feine Details die ersten {z:.1} mm mit 0.1 mm Schichthöhe drucken \
                 (Höhenbereich-Modifier oder variable Schichthöhe). Eine glatte PEI-Platte zeigt \
                 die Textur am besten.\n"
            )
        );
    }
    if frame_pieces > 1 || bp_pieces > 1 {
        let t = p.tolerance;
        s += &tr!(
            l,
            format!(
                "  * Joint clearance {t:.2} mm. If too tight, increase the tolerance \
                 or enable elephant's-foot compensation in your slicer.\n"
            ),
            format!(
                "  * Passungsspiel der Verbindungen {t:.2} mm. Bei zu strammem Sitz die \
                 Toleranz erhöhen oder die Elefantenfuss-Kompensation im Slicer aktivieren.\n"
            )
        );
    }
    if n_keys > 0 {
        s += tr!(
            l,
            "  * Hidden keys: 100 % infill for maximum strength.\n",
            "  * Steckkeile: 100 % Infill für maximale Festigkeit.\n"
        );
    }
    if n_dowels > 0 {
        s += tr!(
            l,
            "  * Dowel pins: 100 % infill. The holes have a teardrop profile so they print without \
             supports.\n",
            "  * Steckdübel: 100 % Infill. Die Bohrungen haben ein Tropfenprofil und drucken ohne \
             Stützen.\n"
        );
    }
    s += tr!(
        l,
        "\nASSEMBLY (no tools, no glue)\n",
        "\nZUSAMMENBAU (ohne Werkzeug, ohne Kleber)\n"
    );
    let mut n = 1;
    if frame_pieces > 1 {
        if n_dowels > 0 {
            s += &tr!(
                l,
                format!(
                    "  {n}. Push the {n_dowels} dowel pins halfway into the holes in the mitre faces \
                     (pointed side towards the back of the frame).\n\
                     \x20 {}. Lay the frame pieces face down on a flat surface and push them together \
                     at the 45° mitres until the joints are closed. The pins are completely hidden.\n",
                    n + 1
                ),
                format!(
                    "  {n}. Die {n_dowels} Steckdübel zur Hälfte in die Bohrungen der Gehrungsflächen \
                     stecken (spitze Seite zur Rahmenrückseite).\n\
                     \x20 {}. Rahmenteile mit der Sichtseite nach unten auf eine ebene Fläche legen und \
                     an den 45°-Gehrungen zusammenschieben, bis die Fugen geschlossen sind. Die Dübel \
                     sind vollständig verdeckt.\n",
                    n + 1
                )
            );
            n += 2;
        } else if n_keys > 0 && p.joint == Joint::HiddenKey {
            s += &tr!(
                l,
                format!(
                    "  {n}. Lay the frame pieces face down on a flat surface and push them together \
                     at the 45° mitres.\n\
                     \x20 {}. Press the {n_keys} bow-tie keys (chamfered side down) into the recesses on \
                     the back that span the joints, until they are flush. The keys are invisible \
                     from the front.\n",
                    n + 1
                ),
                format!(
                    "  {n}. Rahmenteile mit der Sichtseite nach unten auf eine ebene Fläche legen und \
                     an den 45°-Gehrungen zusammenschieben.\n\
                     \x20 {}. Die {n_keys} Steckkeile (angefaste Seite nach unten) von hinten in die \
                     Aussparungen über den Fugen drücken, bis sie bündig sind. Von vorne sind sie \
                     nicht sichtbar.\n",
                    n + 1
                )
            );
            n += 2;
        } else {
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
    }
    if p.glass() > 0.0 {
        let gt = p.glass();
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
            format!("  {n}. Join the back panel pieces with their dovetails.\n"),
            format!("  {n}. Rückwandteile über die Schwalbenschwänze verbinden.\n")
        );
        n += 1;
    }
    let nf = n_fasteners;
    match p.back_fix {
        BackFix::TurnButtons | BackFix::RecessedButtons => {
            let lay = if p.back_fix == BackFix::TurnButtons {
                tr!(
                    l,
                    "Lay the back panel on the picture (flush with the back of the frame).",
                    "Rückwand auf das Bild legen (bündig mit der Rahmenrückseite)."
                )
            } else {
                tr!(
                    l,
                    "Lay the back panel on the picture (level with the floor of the button pockets).",
                    "Rückwand auf das Bild legen (auf Höhe des Bodens der Riegeltaschen)."
                )
            };
            s += &format!("  {n}. {lay}\n");
            n += 1;
            s += &tr!(
                l,
                format!(
                    "  {n}. Press the {nf} turn buttons onto the slotted pegs until they snap in,\n\
                     \x20    then turn them over the back panel. Turn them back to open.\n"
                ),
                format!(
                    "  {n}. Die {nf} Drehriegel mit dem Loch auf die geschlitzten Zapfen drücken, bis sie\n\
                     \x20    einrasten, und über die Rückwand drehen. Zum Öffnen einfach zurückdrehen.\n"
                )
            );
            if p.back_fix == BackFix::RecessedButtons {
                s += tr!(
                    l,
                    "     The buttons lie in pockets – nothing protrudes from the back.\n",
                    "     Die Riegel liegen in Taschen – auf der Rückseite steht nichts vor.\n"
                );
            }
        }
        BackFix::SnapTabs => {
            s += &tr!(
                l,
                format!(
                    "  {n}. Press the back panel (slots facing you) into the rebate until all {nf} snap\n\
                     \x20    tabs click into their pockets. The back stays completely flat.\n\
                     \x20    To open: push a tab inwards through its slot (fingernail) and lift that\n\
                     \x20    side of the panel, then release the remaining tabs the same way.\n"
                ),
                format!(
                    "  {n}. Rückwand (Schlitze zu dir) in den Falz drücken, bis alle {nf} Rastlaschen\n\
                     \x20    in ihren Taschen einrasten. Die Rückseite bleibt komplett flach.\n\
                     \x20    Zum Öffnen: eine Lasche mit dem Fingernagel durch den Schlitz nach innen\n\
                     \x20    drücken und die Rückwand an dieser Seite anheben, dann die übrigen Laschen\n\
                     \x20    ebenso lösen.\n"
                )
            );
        }
    }
    n += 1;
    if !hangers.is_empty() {
        let txt = match hangers[0].shape {
            HangerShape::Keyhole { .. } => tr!(
                l,
                "Leave a nail or screw head (max. 7.5 mm head, max. 3.2 mm shank) \
                 protruding about 4 mm from the wall, insert it into the round opening \
                 and pull the frame down.",
                "Nagel- oder Schraubenkopf (max. 7.5 mm Kopf, max. 3.2 mm Schaft) \
                 ca. 4 mm aus der Wand stehen lassen, in die runde Öffnung stecken \
                 und den Rahmen nach unten ziehen."
            ),
            HangerShape::Sawtooth { .. } => tr!(
                l,
                "Leave a nail protruding about 4–5 mm from the wall, guide the opening \
                 over it and let it rest in one of the teeth (pick a tooth to level the frame).",
                "Nagel ca. 4–5 mm aus der Wand stehen lassen, den Rahmen mit der Öffnung \
                 darüberführen und in einer Zacke einrasten lassen (über die Zackenwahl \
                 lässt sich der Rahmen ausrichten)."
            ),
        };
        s += &tr!(
            l,
            format!("  {n}. Hanging: {txt}\n"),
            format!("  {n}. Aufhängen: {txt}\n")
        );
        let top_is_long = p.picture_width > p.picture_height;
        for k in [1usize, 0] {
            let cnt = hangers.iter().filter(|h| h.k == k).count();
            if cnt == 0 {
                continue;
            }
            let long = (k == 1) == top_is_long;
            let (side, orient) = if long {
                (
                    tr!(l, "long side", "Längsseite"),
                    tr!(l, "landscape", "Querformat"),
                )
            } else {
                (
                    tr!(l, "short side", "Querseite"),
                    tr!(l, "portrait", "Hochformat"),
                )
            };
            let rail = if k == 1 {
                tr!(l, "top rail", "oberen Leiste").to_string()
            } else {
                tr!(
                    l,
                    "left rail (seen from the front) – turn the frame 90° clockwise so that \
                     this rail is at the top",
                    "linken Leiste (von vorne gesehen) – den Rahmen um 90° im Uhrzeigersinn \
                     drehen, sodass diese Leiste oben ist"
                )
                .to_string()
            };
            let xs: Vec<f64> = hangers
                .iter()
                .filter(|h| h.k == k)
                .map(|h| h.local_center()[0])
                .collect();
            let dist = xs.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b))
                - xs.iter().fold(f64::INFINITY, |a, &b| a.min(b));
            let points = if cnt > 1 {
                tr!(
                    l,
                    format!("two hanging points, {dist:.0} mm apart"),
                    format!("zwei Aufhängepunkte im Abstand von {dist:.0} mm")
                )
            } else {
                tr!(l, "one hanging point", "ein Aufhängepunkt").to_string()
            };
            s += &tr!(
                l,
                format!("       {side} ({orient}): {points} in the {rail}.\n"),
                format!("       {side} ({orient}): {points} in der {rail}.\n")
            );
        }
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
    if legs > 0 {
        let tilt = p.tilt.clamp(5.0, 35.0);
        s += &tr!(
            l,
            format!(
                "  {n}. Standing: insert the hook of each of the {legs} stand legs into the slot on \
                 the back of the left and right rail\n\
                 \x20    (foot pointing down) and push the leg towards the bottom of the frame until \
                 it locks. The frame then\n\
                 \x20    stands tilted back by {tilt:.0}°. To remove: push the leg up and pull it out. \
                 For hanging on the wall,\n\
                 \x20    simply take the legs off – the back stays flat.\n"
            ),
            format!(
                "  {n}. Aufstellen: Den Haken der {legs} Stützbeine in die Schlitze auf der Rückseite \
                 der linken und rechten\n\
                 \x20    Leiste stecken (Fuss zeigt nach unten) und das Bein Richtung Rahmenunterkante \
                 schieben, bis es einrastet.\n\
                 \x20    Der Rahmen steht dann um {tilt:.0}° nach hinten geneigt. Abnehmen: Bein nach oben \
                 schieben und herausziehen.\n\
                 \x20    Zum Aufhängen die Beine einfach abnehmen – die Rückseite bleibt flach.\n"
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

    fn frame_pieces(d: &Design) -> usize {
        d.parts.iter().filter(|x| x.file.starts_with("frame")).count()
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
        // the clip-on feet are part of the assembly view (snap tabs: no other hardware)
        let feet = d.assembly.iter().filter(|(_, c)| *c == HARDWARE).count();
        assert_eq!(feet, 2);
    }

    #[test]
    fn all_variants() {
        for shape in FrameShape::ALL {
            for profile in Profile::ALL {
                for hanger in Hanger::ALL {
                    for stand in Stand::ALL {
                        for back_fix in BackFix::ALL {
                            let p = Params {
                                shape,
                                profile,
                                hanger,
                                stand,
                                back_fix,
                                ..Params::default()
                            };
                            let d = check(&p);
                            // only recessed buttons on ovals may run out of space
                            let tolerated = shape == FrameShape::Oval
                                && back_fix == BackFix::RecessedButtons;
                            assert!(tolerated || d.warnings.is_empty(), "{p:?}: {:?}", d.warnings);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hanger_sides_and_count() {
        let n_hangers = |d: &Design| -> usize {
            d.info
                .iter()
                .filter_map(|s| s.strip_prefix("Hanger: "))
                .map(|s| s.split(' ').next().unwrap().parse::<usize>().unwrap())
                .sum()
        };
        for (w, h) in [(100.0, 150.0), (150.0, 100.0), (130.0, 130.0)] {
            for shape in FrameShape::ALL {
                for hanger in [Hanger::Keyhole, Hanger::Sawtooth] {
                    for sides in HangerSides::ALL {
                        for count in [1, 2] {
                            for back_fix in BackFix::ALL {
                                let p = Params {
                                    picture_width: w,
                                    picture_height: h,
                                    shape,
                                    hanger,
                                    hanger_sides: sides,
                                    hanger_count: count,
                                    back_fix,
                                    ..Params::default()
                                };
                                let d = check(&p);
                                let tolerated = shape == FrameShape::Oval
                                    && back_fix == BackFix::RecessedButtons;
                                assert!(
                                    tolerated || d.warnings.is_empty(),
                                    "{p:?}: {:?}",
                                    d.warnings
                                );
                                let rails = if sides == HangerSides::Both { 2 } else { 1 };
                                let n = n_hangers(&d);
                                if shape == FrameShape::Oval {
                                    // curved rails may only have room for one
                                    assert!(n >= rails && n <= rails * count as usize, "{p:?}");
                                } else {
                                    assert_eq!(n, rails * count as usize, "{p:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
        // a rail split in the middle gets two hangers, also on the long side
        for joint in Joint::ALL {
            let p = Params {
                joint,
                always_split: true,
                hanger_sides: HangerSides::Both,
                ..Params::default()
            };
            let d = check(&p);
            assert!(d.warnings.is_empty(), "{joint:?}: {:?}", d.warnings);
            assert!(n_hangers(&d) >= 2, "{joint:?}");
            assert!(d.instructions.contains("long side (landscape)"));
            assert!(d.instructions.contains("short side (portrait)"));
        }
    }

    #[test]
    fn large_split() {
        for (w, h) in [(210.0, 150.0), (150.0, 210.0), (210.0, 297.0), (300.0, 200.0)] {
            for shape in FrameShape::ALL {
                for joint in Joint::ALL {
                    let p = Params {
                        picture_width: w,
                        picture_height: h,
                        shape,
                        joint,
                        stand: Stand::ClipOnFeet,
                        ..Params::default()
                    };
                    let d = check(&p);
                    assert!(frame_pieces(&d) > 1);
                }
            }
        }
    }

    #[test]
    fn mitred_joints() {
        for (joint, file) in [(Joint::HiddenKey, "hidden_keys.stl"), (Joint::Dowel, "dowel_pins.stl")] {
            for shape in FrameShape::ALL {
                for profile in Profile::ALL {
                    for hanger in Hanger::ALL {
                        let p = Params {
                            shape,
                            profile,
                            hanger,
                            joint,
                            always_split: true,
                            ..Params::default()
                        };
                        let d = check(&p);
                        assert!(frame_pieces(&d) >= 2, "{shape:?}");
                        assert!(d.parts.iter().any(|x| x.file == file), "{joint:?} {shape:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn front_textures() {
        // a small grey scale test image (radial gradient)
        let img_path = std::env::temp_dir().join(format!("pfg_tex_{}.png", std::process::id()));
        let img = image::GrayImage::from_fn(32, 24, |x, y| {
            let d = ((x as f64 - 16.0).hypot(y as f64 - 12.0) * 10.0).min(255.0);
            image::Luma([d as u8])
        });
        img.save(&img_path).unwrap();
        for texture in Texture::ALL.into_iter().filter(|t| *t != Texture::None) {
            for (joint, shape) in [
                (Joint::Dovetail, FrameShape::Rectangle),
                (Joint::HiddenKey, FrameShape::Oval),
                (Joint::Dowel, FrameShape::Rounded),
            ] {
                let p = Params {
                    texture,
                    texture_image: img_path.to_string_lossy().into_owned(),
                    texture_resolution: 0.8,
                    joint,
                    shape,
                    always_split: true,
                    ..Params::default()
                };
                let d = check(&p);
                assert!(d.warnings.is_empty(), "{texture:?} {joint:?}: {:?}", d.warnings);
                for part in d.parts.iter().filter(|x| x.file.starts_with("frame")) {
                    // re-meshed front: many more points, still lying on the bed,
                    // pressed in by at most the texture depth
                    assert!(part.mesh.vertices.len() > 2000, "{texture:?}: front not re-meshed");
                    let pressed = part
                        .mesh
                        .vertices
                        .iter()
                        .filter(|v| v[2] > 1e-6 && v[2] < p.texture_depth + 1e-9)
                        .count();
                    assert!(pressed > 100, "{texture:?} {joint:?}: texture missing");
                }
            }
        }
        std::fs::remove_file(&img_path).unwrap();
        // missing image: texture is omitted with a warning, the frame is still built
        let d = generate(&Params {
            texture: Texture::Image,
            texture_image: "/nonexistent/image.png".into(),
            ..Params::default()
        })
        .unwrap();
        assert!(!d.warnings.is_empty());
    }

    #[test]
    fn stand_legs() {
        for (w, h) in [(100.0, 150.0), (150.0, 100.0), (210.0, 297.0), (60.0, 80.0)] {
            for joint in Joint::ALL {
                for shape in FrameShape::ALL {
                    for always_split in [false, true] {
                        let p = Params {
                            picture_width: w,
                            picture_height: h,
                            stand: Stand::BackLegs,
                            joint,
                            shape,
                            always_split,
                            ..Params::default()
                        };
                        let d = check(&p);
                        let legs = d.parts.iter().any(|x| x.file.starts_with("stand_leg"));
                        // a short, curved and split side rail may have no room left: then
                        // the stand is omitted with a warning
                        if !legs && shape == FrameShape::Oval && always_split {
                            assert!(d.warnings.iter().any(|w| w.contains("stand legs")));
                            continue;
                        }
                        assert!(legs, "{w}x{h} {joint:?} {shape:?} split={always_split}: {:?}", d.warnings);
                        assert!(d.instructions.contains("stand legs"));
                        // two legs in the assembly view (plus no other hardware with snap tabs)
                        let n = d.assembly.iter().filter(|(_, c)| *c == HARDWARE).count();
                        assert_eq!(n, 2);
                    }
                }
            }
        }
    }

    #[test]
    fn glass_option() {
        let without = check(&Params::default());
        assert!(!without.instructions.contains("glass/acrylic ("));
        for joint in Joint::ALL {
            for back_fix in BackFix::ALL {
                let p = Params {
                    with_glass: true,
                    joint,
                    back_fix,
                    always_split: true,
                    ..Params::default()
                };
                let d = check(&p);
                assert!(d.warnings.is_empty(), "{joint:?} {back_fix:?}: {:?}", d.warnings);
                assert!(d.instructions.contains("glass/acrylic ("));
            }
        }
        // the glass makes the frame deeper
        let with = check(&Params { with_glass: true, ..Params::default() });
        assert!(with.info[0] != without.info[0]);
    }

    #[test]
    fn back_fixings() {
        for (w, h) in [(100.0, 150.0), (60.0, 80.0), (210.0, 297.0)] {
            for shape in FrameShape::ALL {
                for joint in Joint::ALL {
                    for back_fix in BackFix::ALL {
                        let p = Params {
                            picture_width: w,
                            picture_height: h,
                            shape,
                            joint,
                            back_fix,
                            always_split: true,
                            ..Params::default()
                        };
                        let d = check(&p);
                        let buttons = d.parts.iter().any(|x| x.file == "turn_buttons.stl");
                        assert!(!buttons || back_fix != BackFix::SnapTabs);
                        if w >= 100.0 && shape != FrameShape::Oval {
                            assert!(
                                d.warnings.is_empty(),
                                "{w}x{h} {shape:?} {joint:?} {back_fix:?}: {:?}",
                                d.warnings
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mitred_large_needs_more_pieces() {
        for joint in [Joint::HiddenKey, Joint::Dowel] {
            let p = Params {
                picture_width: 297.0,
                picture_height: 420.0,
                joint,
                ..Params::default()
            };
            let d = check(&p);
            assert!(frame_pieces(&d) >= 6);
        }
    }
}
