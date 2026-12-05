//! Konstruktion aller Bauteile des Bilderrahmens.
//!
//! Koordinaten: x nach rechts (Rückansicht), y nach oben, z = Druckrichtung.
//! Der Rahmen wird mit der Sichtseite nach unten gedruckt (z = 0 ist die
//! Vorderseite), die Rückwand liegt bündig in der Falz und wird mit
//! Drehriegeln gehalten, die auf geschlitzte Schnapp-Zapfen gedrückt werden.

use crate::extrude::{build_mesh, Layer, P2};
use crate::mesh::Mesh;
use crate::params::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Feste Konstruktionsmasse
// ---------------------------------------------------------------------------

/// Schnapp-Zapfen für die Drehriegel
const ZAPFEN_R: f64 = 3.0;
const ZAPFEN_KOPF_R: f64 = 3.45;
const ZAPFEN_SPITZE_R: f64 = 2.6;
const ZAPFEN_SCHLITZ: f64 = 1.4;
const ZAPFEN_KOPF_H: f64 = 1.6;
/// Abstand Zapfenmitte von der Falzkante
const ZAPFEN_ABSTAND: f64 = 5.0;

/// Drehriegel
const RIEGEL_DICKE: f64 = 2.5;
const RIEGEL_R: f64 = 5.0;
const RIEGEL_LAENGE: f64 = 12.0;
const RIEGEL_LOCH_R: f64 = 3.2;

/// Schlüsselloch
const SL_KOPF_R: f64 = 4.0;
const SL_SCHAFT_R: f64 = 1.75;
const SL_WEG: f64 = 8.0;
const SL_LIPPE: f64 = 1.2;
const SL_TASCHE: f64 = 2.6;

/// Zackenaufhänger
const ZA_LIPPE: f64 = 1.6;
const ZA_TASCHE: f64 = 3.0;
const ZA_OEFFNUNG_H: f64 = 11.0;
const ZA_ZAHN_H: f64 = 2.0;
const ZA_KOPFRAUM: f64 = 3.5;

const WAND: f64 = 1.2;
const BETT_RAND: f64 = 4.0;

// ---------------------------------------------------------------------------
// Ergebnis
// ---------------------------------------------------------------------------

pub struct Part {
    pub name: String,
    pub datei: String,
    pub mesh: Mesh,
}

pub struct Design {
    pub parts: Vec<Part>,
    pub warnungen: Vec<String>,
    pub info: Vec<String>,
    pub anleitung: String,
}

// ---------------------------------------------------------------------------
// 2D-Umrisse
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Umriss {
    Rechteck,
    Rund(f64),
    Achteck(f64),
    Ellipse,
}

/// Viertelkontur von (a+off, 0) bis (0, b+off), im Gegenuhrzeigersinn.
/// Die Punktzahl hängt nicht von `off` ab (wichtig für Schrägen).
fn viertel(u: Umriss, a: f64, b: f64, off: f64) -> Vec<P2> {
    match u {
        Umriss::Rechteck => vec![[a + off, 0.0], [a + off, b + off], [0.0, b + off]],
        Umriss::Rund(r) => {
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
        Umriss::Achteck(c) => {
            let k = off * (2f64.sqrt() - 1.0);
            vec![
                [a + off, 0.0],
                [a + off, b - c + k],
                [a - c + k, b + off],
                [0.0, b + off],
            ]
        }
        Umriss::Ellipse => {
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

/// Viertel k (0: +x→+y, 1: +y→−x, 2: −x→−y, 3: −y→+x)
fn viertel_k(q: &[P2], k: usize) -> Vec<P2> {
    match k % 4 {
        0 => q.to_vec(),
        1 => q.iter().rev().map(|p| [-p[0], p[1]]).collect(),
        2 => q.iter().map(|p| [-p[0], -p[1]]).collect(),
        _ => q.iter().rev().map(|p| [p[0], -p[1]]).collect(),
    }
}

fn kette(q: &[P2], k0: usize, k1: usize) -> Vec<P2> {
    let mut v: Vec<P2> = Vec::new();
    for k in k0..k1 {
        let part = viertel_k(q, k);
        let skip = if v.is_empty() { 0 } else { 1 };
        v.extend_from_slice(&part[skip..]);
    }
    v
}

fn voller_ring(q: &[P2]) -> Vec<P2> {
    let mut v = kette(q, 0, 4);
    v.pop(); // Endpunkt = Startpunkt
    v
}

fn y_bei_x(q: &[P2], x: f64) -> f64 {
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

fn kreis(c: P2, r: f64, n: usize) -> Vec<P2> {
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
// Schwalbenschwanz-Verbindungen und Teilung
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Schwalbe {
    s_c: f64,
    hals: f64,
    kopf: f64,
    laenge: f64,
    spiel: f64,
}

fn achse(k: usize) -> (P2, P2) {
    match k % 4 {
        0 => ([1.0, 0.0], [0.0, 1.0]),
        1 => ([0.0, 1.0], [-1.0, 0.0]),
        2 => ([-1.0, 0.0], [0.0, -1.0]),
        _ => ([0.0, -1.0], [1.0, 0.0]),
    }
}

fn schwalbe_punkte(k: usize, d: &Schwalbe, zapfen: bool) -> Vec<P2> {
    let (u, t) = achse(k);
    let p = |s: f64, q: f64| [s * u[0] + q * t[0], s * u[1] + q * t[1]];
    if zapfen {
        // von aussen nach innen
        vec![
            p(d.s_c + d.hals / 2.0, 0.0),
            p(d.s_c + d.kopf / 2.0, d.laenge),
            p(d.s_c - d.kopf / 2.0, d.laenge),
            p(d.s_c - d.hals / 2.0, 0.0),
        ]
    } else {
        // Aussparung, von innen nach aussen
        let c = d.spiel;
        vec![
            p(d.s_c - d.hals / 2.0 - c, 0.0),
            p(d.s_c - d.kopf / 2.0 - c, d.laenge + c),
            p(d.s_c + d.kopf / 2.0 + c, d.laenge + c),
            p(d.s_c + d.hals / 2.0 + c, 0.0),
        ]
    }
}

/// Konturen eines Teils, das die Viertel k0..k1 umfasst.
fn teil_ringe(
    aussen: &[P2],
    innen: Option<&[P2]>,
    k0: usize,
    k1: usize,
    schwalben: &[Schwalbe; 4],
) -> Vec<Vec<P2>> {
    if k1 - k0 == 4 {
        let mut rs = vec![voller_ring(aussen)];
        if let Some(i) = innen {
            rs.push(rev(voller_ring(i)));
        }
        return rs;
    }
    let mut ring = kette(aussen, k0, k1);
    ring.extend(schwalbe_punkte(k1, &schwalben[k1 % 4], true));
    match innen {
        Some(i) => ring.extend(rev(kette(i, k0, k1))),
        None => ring.push([0.0, 0.0]),
    }
    ring.extend(schwalbe_punkte(k0, &schwalben[k0 % 4], false));
    vec![ring]
}

fn teil_enthaelt(k0: usize, k1: usize, p: P2) -> bool {
    let mut a = p[1].atan2(p[0]);
    if a < 0.0 {
        a += TAU;
    }
    let q = ((a / FRAC_PI_2).floor() as usize).min(3);
    (q + 4 - k0 % 4) % 4 < k1 - k0
}

fn teil_name(k0: usize, k1: usize) -> &'static str {
    // x ist in Rückansicht rechts => von vorne gesehen links
    match (k0 % 4, k1 - k0) {
        (_, 4) => "",
        (3, 2) => "links (von vorne)",
        (1, 2) => "rechts (von vorne)",
        (0, 2) => "oben",
        (2, 2) => "unten",
        (0, 1) => "oben links (von vorne)",
        (1, 1) => "oben rechts (von vorne)",
        (2, 1) => "unten rechts (von vorne)",
        _ => "unten links (von vorne)",
    }
}

const TEILUNGEN: [&[(usize, usize)]; 4] = [
    &[(0, 4)],
    &[(3, 5), (1, 3)],
    &[(0, 2), (2, 4)],
    &[(0, 1), (1, 2), (2, 3), (3, 4)],
];

fn schnitt_achsen(teile: &[(usize, usize)]) -> [bool; 4] {
    let mut s = [false; 4];
    if teile.len() > 1 {
        for &(k0, _) in teile {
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

fn passt(p: &Params, w: f64, h: f64) -> bool {
    let (bx, by) = (p.druckbett_x - BETT_RAND, p.druckbett_y - BETT_RAND);
    (w <= bx && h <= by) || (w <= by && h <= bx)
}

// ---------------------------------------------------------------------------
// Aufhängung
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Haenger {
    Schluessel { cx: f64, yb: f64, yt: f64 },
    Zacken { cx: f64, y0: f64, y1: f64, len: f64 },
}

impl Haenger {
    fn mitte(&self) -> P2 {
        match *self {
            Haenger::Schluessel { cx, yb, yt } => [cx, (yb + yt) / 2.0],
            Haenger::Zacken { cx, y0, y1, .. } => [cx, (y0 + y1) / 2.0],
        }
    }
    fn halbe_breite(&self) -> f64 {
        match *self {
            Haenger::Schluessel { .. } => SL_KOPF_R,
            Haenger::Zacken { len, .. } => len / 2.0 + 2.5,
        }
    }
    fn tiefe(&self) -> f64 {
        match self {
            Haenger::Schluessel { .. } => SL_LIPPE + (SL_KOPF_R - SL_SCHAFT_R) + SL_TASCHE,
            Haenger::Zacken { .. } => ZA_LIPPE + ZA_TASCHE,
        }
    }
    fn z_ebenen(&self, d: f64) -> Vec<f64> {
        match self {
            Haenger::Schluessel { .. } => {
                let fase = SL_KOPF_R - SL_SCHAFT_R;
                let zp1 = d - SL_LIPPE - fase;
                let mut v = vec![d - self.tiefe(), d - SL_LIPPE];
                for i in 0..3 {
                    v.push(zp1 + fase * i as f64 / 3.0);
                }
                v
            }
            Haenger::Zacken { .. } => vec![d - self.tiefe(), d - ZA_LIPPE],
        }
    }
    /// Lochkontur (CCW) bei Höhe z innerhalb der Schicht mit Mitte zm.
    fn ring(&self, d: f64, z: f64, zm: f64) -> Option<Vec<P2>> {
        if zm < d - self.tiefe() {
            return None;
        }
        match *self {
            Haenger::Schluessel { cx, yb, yt } => {
                let fase = SL_KOPF_R - SL_SCHAFT_R;
                let zp1 = d - SL_LIPPE - fase;
                let r = if zm < zp1 {
                    SL_KOPF_R
                } else if zm < d - SL_LIPPE {
                    (SL_KOPF_R - (z - zp1)).clamp(SL_SCHAFT_R, SL_KOPF_R)
                } else {
                    SL_SCHAFT_R
                };
                Some(schluesselloch(cx, yb, yt, r))
            }
            Haenger::Zacken { cx, y0, y1, len } => {
                if zm < d - ZA_LIPPE {
                    let hw = len / 2.0 + 2.5;
                    let yt = y1 + ZA_KOPFRAUM;
                    Some(vec![[cx - hw, y0], [cx + hw, y0], [cx + hw, yt], [cx - hw, yt]])
                } else {
                    let (x0, x1) = (cx - len / 2.0, cx + len / 2.0);
                    let n = ((len / 5.0).floor() as usize).max(2);
                    let pitch = len / n as f64;
                    let mut v = vec![[x0, y0], [x1, y0], [x1, y1 - ZA_ZAHN_H]];
                    for i in 0..n {
                        v.push([x1 - (i as f64 + 0.5) * pitch, y1]);
                        if i + 1 < n {
                            v.push([x1 - (i + 1) as f64 * pitch, y1 - ZA_ZAHN_H]);
                        }
                    }
                    v.push([x0, y1 - ZA_ZAHN_H]);
                    Some(v)
                }
            }
        }
    }
}

/// Schlüssellochkontur: Eintrittskreis (Radius SL_KOPF_R) unten, Schlitz mit
/// Radius r nach oben. Für r = SL_KOPF_R ergibt sich die Tasche (Langloch).
fn schluesselloch(cx: f64, yb: f64, yt: f64, r: f64) -> Vec<P2> {
    let big = SL_KOPF_R;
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
// Einzelteile
// ---------------------------------------------------------------------------

fn d_form(c: P2, r: f64, n: usize) -> Vec<Vec<P2>> {
    let a = (ZAPFEN_SCHLITZ / 2.0 / r).acos();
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

fn zapfen_layers(c: P2, d: f64) -> Vec<Layer> {
    let h1 = RIEGEL_DICKE + 0.3;
    vec![
        Layer::prism(d, d + h1, d_form(c, ZAPFEN_R, 8)),
        Layer {
            z0: d + h1,
            z1: d + h1 + ZAPFEN_KOPF_H,
            rings0: d_form(c, ZAPFEN_KOPF_R, 8),
            rings1: d_form(c, ZAPFEN_SPITZE_R, 8),
        },
    ]
}

fn drehriegel_mesh() -> Mesh {
    let n = 16;
    let mut aussen = Vec::new();
    for i in 0..=n {
        let t = -FRAC_PI_2 + PI * i as f64 / n as f64;
        aussen.push([RIEGEL_LAENGE + RIEGEL_R * t.cos(), RIEGEL_R * t.sin()]);
    }
    for i in 0..=n {
        let t = FRAC_PI_2 + PI * i as f64 / n as f64;
        aussen.push([RIEGEL_R * t.cos(), RIEGEL_R * t.sin()]);
    }
    let fase = 0.4; // gegen "Elefantenfuss" in der Bohrung
    let loch = |r: f64| rev(kreis([0.0, 0.0], r, 24));
    build_mesh(&[
        Layer {
            z0: 0.0,
            z1: fase,
            rings0: vec![aussen.clone(), loch(RIEGEL_LOCH_R + fase)],
            rings1: vec![aussen.clone(), loch(RIEGEL_LOCH_R)],
        },
        Layer::prism(fase, RIEGEL_DICKE, vec![aussen, loch(RIEGEL_LOCH_R)]),
    ])
}

/// Seitenprofil eines Steckfusses (u = nach hinten, v = nach oben).
fn fuss_profil(rahmen_tiefe: f64, neigung_grad: f64, rahmen_hoehe: f64) -> Vec<Vec<P2>> {
    use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
    let th = neigung_grad.to_radians();
    let hw = rahmen_tiefe / 2.0 + 0.2;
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
    let u_back = (rahmen_hoehe / 2.0 * th.sin() + 18.0).max(35.0);
    let base = axis_rect(u_front, u_back, 0.0, hb);
    let halter = rect(-2.0 * hb - 4.0, ds, -hw - wt, hw + wt);
    let schlitz = rect(0.0, ds + 30.0, -hw, hw);
    let koerper = MultiPolygon::new(vec![base]).union(&MultiPolygon::new(vec![halter]));
    let koerper = koerper.intersection(&MultiPolygon::new(vec![axis_rect(
        -1000.0, 1000.0, 0.0, 1000.0,
    )]));
    let koerper = koerper.difference(&MultiPolygon::new(vec![schlitz]));
    let mut rings = Vec::new();
    for poly in koerper.0 {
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
// Hauptfunktion
// ---------------------------------------------------------------------------

/// Abgeleitete Masse.
struct Mass {
    ar: f64,
    br: f64,
    aw: f64,
    bw: f64,
    ao: f64,
    bo: f64,
    vorne: f64,
    tiefe: f64,
    innenfase: f64,
    aussen: Umriss,
    innen: Umriss,
    profil: Vec<(f64, f64)>, // (z, Einzug)
}

impl Mass {
    fn einzug(&self, z: f64) -> f64 {
        let p = &self.profil;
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
    let mut warnungen = Vec::new();
    let mut info = Vec::new();

    if p.bild_breite < 30.0 || p.bild_hoehe < 30.0 {
        return Err("Das Bild muss mindestens 30 x 30 mm gross sein.".into());
    }
    if p.ueberdeckung < 1.5 {
        return Err("Die Bildüberdeckung muss mindestens 1.5 mm betragen.".into());
    }
    if p.ueberdeckung > p.bild_breite.min(p.bild_hoehe) / 4.0 {
        return Err("Die Bildüberdeckung ist zu gross für dieses Bildformat.".into());
    }
    let falz_breite = p.rahmen_breite - p.ueberdeckung - p.bild_spiel;
    if falz_breite < 13.0 {
        return Err(format!(
            "Rahmen zu schmal: Die Rahmenbreite muss mindestens {:.1} mm betragen \
             (Platz für Drehriegel-Zapfen hinter dem Bild).",
            13.0 + p.ueberdeckung + p.bild_spiel
        ));
    }
    if p.vorderwand < 1.2 || p.rueckwand_dicke < 1.2 {
        return Err("Vorderwand und Rückwand müssen mindestens 1.2 mm dick sein.".into());
    }
    if p.toleranz < 0.0 || p.toleranz > 1.0 {
        return Err("Die Toleranz muss zwischen 0 und 1 mm liegen.".into());
    }

    let ar = p.bild_breite / 2.0 + p.bild_spiel;
    let br = p.bild_hoehe / 2.0 + p.bild_spiel;
    let aw = p.bild_breite / 2.0 - p.ueberdeckung;
    let bw = p.bild_hoehe / 2.0 - p.ueberdeckung;
    let ao = aw + p.rahmen_breite;
    let bo = bw + p.rahmen_breite;

    let aussen = match p.form {
        Rahmenform::Rechteck => Umriss::Rechteck,
        Rahmenform::Abgerundet => {
            Umriss::Rund(p.eckradius.clamp(1.0, (ao.min(bo) - 1.0).min(falz_breite + p.ueberdeckung)))
        }
        Rahmenform::Achteck => {
            let max_c = 2.0 * falz_breite - 4.5;
            Umriss::Achteck(p.rahmen_breite.min(max_c))
        }
        Rahmenform::Oval => Umriss::Ellipse,
    };
    let innen = if p.form == Rahmenform::Oval {
        Umriss::Ellipse
    } else {
        Umriss::Rechteck
    };
    if p.form == Rahmenform::Oval {
        info.push("Ovaler Rahmen: Bild (und Glas) oval zuschneiden.".into());
    }

    let mut vorne = p.vorderwand;
    let falz_tiefe = p.glas_dicke.max(0.0) + p.bild_dicke.max(0.0) + p.rueckwand_dicke + 0.2;

    // Aufhängung: Mindesttiefe
    let haenger_tiefe = match p.aufhaengung {
        Aufhaengung::Keine => 0.0,
        Aufhaengung::Schluesselloch => SL_LIPPE + (SL_KOPF_R - SL_SCHAFT_R) + SL_TASCHE + 1.2,
        Aufhaengung::Zackenleiste => ZA_LIPPE + ZA_TASCHE + 1.2,
    };
    if vorne + falz_tiefe < haenger_tiefe {
        let neu = haenger_tiefe - falz_tiefe;
        info.push(format!(
            "Vorderwand auf {neu:.1} mm verstärkt, damit die Aufhängung Platz hat."
        ));
        vorne = neu;
    }
    let tiefe = vorne + falz_tiefe;

    // Profil
    let max_profil = (falz_breite - 4.0).min(tiefe - 1.0).max(0.0);
    let ps = p.profil_groesse.clamp(0.0, max_profil);
    if p.profil != Profil::Flach && ps + 1e-9 < p.profil_groesse {
        warnungen.push(format!("Profilgrösse auf {ps:.1} mm begrenzt."));
    }
    let profil: Vec<(f64, f64)> = match p.profil {
        Profil::Flach => vec![],
        _ if ps < 0.2 => vec![],
        Profil::Fase => vec![(0.0, ps), (ps, 0.0)],
        Profil::Rund => {
            // Viertelkreis, unterer Teil als 45°-Fase (überhangfrei druckbar)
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
    let innenfase = p.innenfase.clamp(0.0, (vorne - 0.6).min(p.ueberdeckung - 0.5)).max(0.0);

    let m = Mass {
        ar,
        br,
        aw,
        bw,
        ao,
        bo,
        vorne,
        tiefe,
        innenfase,
        aussen,
        innen,
        profil,
    };
    let einzug0 = m.einzug(0.0);

    // ---------------- Teilung des Rahmens ----------------
    let schwalbe_rahmen = |k: usize| -> Schwalbe {
        let s_in = if k % 2 == 0 { ar } else { br };
        let s_out = if k % 2 == 0 { ao } else { bo } - einzug0;
        let usable = s_out - s_in - 3.0;
        let kopf = (usable - 2.0 * p.toleranz).max(4.0);
        Schwalbe {
            s_c: (s_in + s_out) / 2.0,
            hals: kopf * 0.6,
            kopf,
            laenge: (kopf * 0.8).clamp(4.0, 10.0),
            spiel: p.toleranz,
        }
    };
    let schwalben_r: [Schwalbe; 4] = std::array::from_fn(schwalbe_rahmen);

    let aussen_q_max = viertel(aussen, ao, bo, 0.0);
    let falz_q = viertel(innen, ar, br, 0.0);
    let mut teilung = None;
    for t in TEILUNGEN {
        let ok = t.iter().all(|&(k0, k1)| {
            let (w, h) = bbox2(&teil_ringe(&aussen_q_max, Some(&falz_q), k0, k1, &schwalben_r));
            passt(p, w, h)
        });
        if ok {
            teilung = Some(t);
            break;
        }
    }
    let Some(teilung) = teilung else {
        return Err(format!(
            "Der Rahmen ({:.0} x {:.0} mm) ist auch in 4 Teilen zu gross für das Druckbett.",
            2.0 * ao,
            2.0 * bo
        ));
    };
    let schnitte = schnitt_achsen(teilung);
    if teilung.len() > 1 {
        info.push(format!(
            "Rahmen wird in {} Teile mit Schwalbenschwanz-Verbindungen geteilt.",
            teilung.len()
        ));
    }

    // ---------------- Standfüsse (Position) ----------------
    let fuss_breite;
    let mut fuss_x: Vec<f64> = Vec::new();
    if p.standfuss == Standfuss::Steckfuesse {
        let ecke = match aussen {
            Umriss::Rechteck | Umriss::Ellipse => 0.0,
            Umriss::Rund(r) => r,
            Umriss::Achteck(c) => c,
        };
        let fb = 20.0;
        let fx = ao - ecke - fb / 2.0 - 4.0;
        if matches!(aussen, Umriss::Ellipse) || fx < fb / 2.0 + 15.0 {
            fuss_breite = 30.0;
            fuss_x.push(0.0);
        } else {
            fuss_breite = fb;
            fuss_x.push(-fx);
            fuss_x.push(fx);
        }
    } else {
        fuss_breite = 0.0;
    }

    // ---------------- Aufhängung (Position) ----------------
    let mut haenger: Vec<Haenger> = Vec::new();
    if p.aufhaengung != Aufhaengung::Keine {
        let aq = &aussen_q_max;
        let iq = &falz_q;
        let zwei = schnitte[1] || 2.0 * ao > 300.0;
        let xs: Vec<f64> = if zwei { vec![-ar / 2.0, ar / 2.0] } else { vec![0.0] };
        let mut ok = true;
        let mut neue = Vec::new();
        for &cx in &xs {
            let (hw, hoehe) = match p.aufhaengung {
                Aufhaengung::Schluesselloch => (SL_KOPF_R, SL_WEG + 2.0 * SL_KOPF_R),
                _ => {
                    let len = if zwei { (ar * 0.3).min(30.0) } else { (ar * 0.6).min(50.0) };
                    (len / 2.0 + 2.5, ZA_OEFFNUNG_H + ZA_KOPFRAUM)
                }
            };
            let samples: Vec<f64> = (0..=8).map(|i| cx - hw - WAND + (2.0 * (hw + WAND)) * i as f64 / 8.0).collect();
            let y_in = samples.iter().map(|&x| y_bei_x(iq, x)).fold(f64::NEG_INFINITY, f64::max);
            let y_out = samples.iter().map(|&x| y_bei_x(aq, x)).fold(f64::INFINITY, f64::min);
            if y_out - y_in < hoehe + 2.0 * WAND {
                ok = false;
                break;
            }
            let yc = (y_in + y_out) / 2.0;
            neue.push(match p.aufhaengung {
                Aufhaengung::Schluesselloch => Haenger::Schluessel {
                    cx,
                    yb: yc - SL_WEG / 2.0,
                    yt: yc + SL_WEG / 2.0,
                },
                _ => {
                    let len = 2.0 * (hw - 2.5);
                    let y0 = yc - hoehe / 2.0;
                    Haenger::Zacken {
                        cx,
                        y0,
                        y1: y0 + ZA_OEFFNUNG_H,
                        len,
                    }
                }
            });
        }
        if ok {
            haenger = neue;
            info.push(format!(
                "Aufhängung: {} x {} an der oberen Leiste.",
                haenger.len(),
                p.aufhaengung.name()
            ));
        } else {
            warnungen.push(
                "Die obere Rahmenleiste ist zu schmal für die gewählte Aufhängung – \
                 bitte Rahmen breiter wählen. Aufhängung wurde weggelassen."
                    .into(),
            );
        }
    }

    // ---------------- Zapfen für Drehriegel ----------------
    let zapfen = zapfen_positionen(&m, &schnitte, &schwalben_r, &haenger, &fuss_x, fuss_breite, &mut warnungen);

    // ---------------- Rahmenteile ----------------
    let mut parts = Vec::new();
    for (ti, &(k0, k1)) in teilung.iter().enumerate() {
        let meine_haenger: Vec<Haenger> = haenger
            .iter()
            .copied()
            .filter(|h| teil_enthaelt(k0, k1, h.mitte()))
            .collect();
        let mut zs = vec![0.0, m.tiefe, m.vorne];
        if m.innenfase > 0.0 {
            zs.push(m.innenfase);
        }
        zs.extend(m.profil.iter().map(|x| x.0));
        for h in &meine_haenger {
            zs.extend(h.z_ebenen(m.tiefe));
        }
        zs.retain(|&z| z >= 0.0 && z <= m.tiefe);
        zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

        let ringe = |z: f64, zm: f64| -> Vec<Vec<P2>> {
            let oq = viertel(m.aussen, m.ao, m.bo, -m.einzug(z));
            let iq = if zm < m.vorne {
                viertel(m.innen, m.aw, m.bw, (m.innenfase - z).max(0.0))
            } else {
                viertel(m.innen, m.ar, m.br, 0.0)
            };
            let mut rs = teil_ringe(&oq, Some(&iq), k0, k1, &schwalben_r);
            for h in &meine_haenger {
                if let Some(r) = h.ring(m.tiefe, z, zm) {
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
                rings0: ringe(z0, zm),
                rings1: ringe(z1, zm),
            });
        }
        for z in zapfen.iter().filter(|z| teil_enthaelt(k0, k1, **z)) {
            layers.extend(zapfen_layers(*z, m.tiefe));
        }
        let mut mesh = build_mesh(&layers);
        mesh.center_on_bed();
        auf_bett_drehen(p, &mut mesh);
        let name = if teilung.len() == 1 {
            "Rahmen".to_string()
        } else {
            format!("Rahmen Teil {} – {}", ti + 1, teil_name(k0, k1))
        };
        parts.push(Part {
            datei: if teilung.len() == 1 {
                "rahmen.stl".into()
            } else {
                format!("rahmen_teil_{}.stl", ti + 1)
            },
            name,
            mesh,
        });
    }

    // ---------------- Rückwand ----------------
    let ap = ar - 0.3;
    let bp = br - 0.3;
    let rw_q = viertel(innen, ap, bp, 0.0);
    let schwalben_rw: [Schwalbe; 4] = std::array::from_fn(|k| {
        let s_out = if k % 2 == 0 { ap } else { bp };
        let kopf = (s_out * 0.35).min(14.0);
        Schwalbe {
            s_c: s_out / 2.0,
            hals: kopf * 0.6,
            kopf,
            laenge: (kopf * 0.7).min(9.0),
            spiel: p.toleranz,
        }
    });
    let mut rw_teilung = None;
    for t in TEILUNGEN {
        if t.iter().all(|&(k0, k1)| {
            let (w, h) = bbox2(&teil_ringe(&rw_q, None, k0, k1, &schwalben_rw));
            passt(p, w, h)
        }) {
            rw_teilung = Some(t);
            break;
        }
    }
    let rw_teilung = rw_teilung.ok_or("Rückwand zu gross für das Druckbett.")?;
    for (ti, &(k0, k1)) in rw_teilung.iter().enumerate() {
        let rings = teil_ringe(&rw_q, None, k0, k1, &schwalben_rw);
        let mut mesh = build_mesh(&[Layer::prism(0.0, p.rueckwand_dicke, rings)]);
        mesh.center_on_bed();
        auf_bett_drehen(p, &mut mesh);
        let (name, datei) = if rw_teilung.len() == 1 {
            ("Rückwand".to_string(), "rueckwand.stl".to_string())
        } else {
            (
                format!("Rückwand Teil {} – {}", ti + 1, teil_name(k0, k1)),
                format!("rueckwand_teil_{}.stl", ti + 1),
            )
        };
        parts.push(Part {
            name,
            datei,
            mesh,
        });
    }

    // ---------------- Drehriegel ----------------
    let riegel = drehriegel_mesh();
    let mut riegel_platte = Mesh::default();
    let spalten = 4usize;
    for i in 0..zapfen.len() {
        let (r, c) = (i / spalten, i % spalten);
        riegel_platte.append(&riegel, [c as f64 * 22.0, r as f64 * 14.0, 0.0]);
    }
    riegel_platte.center_on_bed();
    parts.push(Part {
        name: format!("Drehriegel ({} Stück)", zapfen.len()),
        datei: "drehriegel.stl".into(),
        mesh: riegel_platte,
    });

    // ---------------- Standfüsse ----------------
    if !fuss_x.is_empty() {
        let rings = fuss_profil(m.tiefe, p.neigung.clamp(0.0, 35.0), 2.0 * m.bo);
        let fuss = build_mesh(&[Layer::prism(0.0, fuss_breite, rings)]);
        let (lo, hi) = fuss.bbox();
        let mut platte = Mesh::default();
        for i in 0..fuss_x.len() {
            platte.append(&fuss, [0.0, i as f64 * (hi[1] - lo[1] + 6.0), 0.0]);
        }
        platte.center_on_bed();
        parts.push(Part {
            name: format!("Standfuss ({} Stück)", fuss_x.len()),
            datei: "standfuesse.stl".into(),
            mesh: platte,
        });
    }

    // Selbstprüfung: alle Netze müssen geschlossen sein
    for part in &parts {
        let offen = part.mesh.open_edges();
        if offen > 0 || part.mesh.volume() <= 0.0 {
            warnungen.push(format!(
                "Interner Hinweis: {} hat {offen} offene Kanten – bitte im Slicer reparieren lassen.",
                part.name
            ));
        }
    }

    // ---------------- Info ----------------
    info.insert(
        0,
        format!(
            "Aussenmass {:.1} x {:.1} mm, Tiefe {:.1} mm (+{:.1} mm Riegel)",
            2.0 * ao,
            2.0 * bo,
            m.tiefe,
            RIEGEL_DICKE + 0.3 + ZAPFEN_KOPF_H
        ),
    );
    info.insert(
        1,
        format!(
            "Sichtausschnitt {:.1} x {:.1} mm, Falz {:.1} x {:.1} x {:.1} mm",
            2.0 * aw,
            2.0 * bw,
            2.0 * ar,
            2.0 * br,
            falz_tiefe
        ),
    );

    let anleitung = anleitung(p, &m, &parts, &zapfen, teilung.len(), rw_teilung.len(), &haenger, fuss_x.len());

    Ok(Design {
        parts,
        warnungen,
        info,
        anleitung,
    })
}

fn auf_bett_drehen(p: &Params, mesh: &mut Mesh) {
    let (lo, hi) = mesh.bbox();
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    if w > p.druckbett_x - BETT_RAND || h > p.druckbett_y - BETT_RAND {
        mesh.rotate_z90();
        mesh.center_on_bed();
    }
}

#[allow(clippy::too_many_arguments)]
fn zapfen_positionen(
    m: &Mass,
    schnitte: &[bool; 4],
    schwalben: &[Schwalbe; 4],
    haenger: &[Haenger],
    fuss_x: &[f64],
    fuss_breite: f64,
    warnungen: &mut Vec<String>,
) -> Vec<P2> {
    let oval = matches!(m.innen, Umriss::Ellipse);
    let d = ZAPFEN_ABSTAND;
    let mut res = Vec::new();
    // Seiten: (Achse, halbe Länge der Seite)
    for k in 0..4usize {
        let half = if k % 2 == 0 { m.br } else { m.ar };
        let nutzbar = if oval { half * 0.6 } else { half - 9.0 };
        let mut n = ((2.0 * half / 110.0).round() as usize).max(1);
        if schnitte[k] && n % 2 == 1 {
            n += 1;
        }
        // Sperrzonen entlang der Seite
        let mut sperr: Vec<(f64, f64)> = Vec::new();
        if schnitte[k] {
            let l = schwalben[k].laenge + 9.0;
            sperr.push((-l, l));
        }
        if k == 1 {
            for h in haenger {
                let c = h.mitte()[0];
                let w = h.halbe_breite() + RIEGEL_R + 3.0;
                sperr.push((c - w, c + w));
            }
        }
        if k == 3 {
            for &fx in fuss_x {
                let w = fuss_breite / 2.0 + RIEGEL_R + 4.0;
                sperr.push((fx - w, fx + w));
            }
        }
        let frei = |s: f64| s.abs() <= nutzbar && sperr.iter().all(|&(a, b)| s < a || s > b);
        for i in 0..n {
            let s0 = (i as f64 + 0.5) / n as f64 * 2.0 * half - half;
            let mut gefunden = None;
            for step in 0..200 {
                let delta = (step / 2) as f64 * 2.0 * if step % 2 == 0 { 1.0 } else { -1.0 };
                let s = s0 + delta;
                if frei(s) {
                    gefunden = Some(s);
                    break;
                }
            }
            let Some(s) = gefunden else {
                warnungen.push("Ein Drehriegel konnte nicht platziert werden.".into());
                continue;
            };
            // Koordinate entlang der Seite -> Punkt
            let (u, t) = achse(k);
            let pos = if oval {
                // Punkt auf Ellipse: Parameter entlang t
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
                [
                    u[0] * (base + d) + t[0] * s,
                    u[1] * (base + d) + t[1] * s,
                ]
            };
            res.push(pos);
        }
    }
    res
}

#[allow(clippy::too_many_arguments)]
fn anleitung(
    p: &Params,
    m: &Mass,
    parts: &[Part],
    zapfen: &[P2],
    rahmen_teile: usize,
    rw_teile: usize,
    haenger: &[Haenger],
    fuesse: usize,
) -> String {
    let mut s = String::new();
    s += "BILDERRAHMEN – DRUCK- UND MONTAGEANLEITUNG\n";
    s += "==========================================\n\n";
    s += &format!(
        "Bild: {:.0} x {:.0} mm   Form: {}   Profil: {}\n",
        p.bild_breite,
        p.bild_hoehe,
        p.form.name(),
        p.profil.name()
    );
    s += &format!(
        "Aussenmass: {:.1} x {:.1} mm, Rahmentiefe: {:.1} mm\n\n",
        2.0 * m.ao,
        2.0 * m.bo,
        m.tiefe
    );
    s += "DATEIEN\n";
    for part in parts {
        let (lo, hi) = part.mesh.bbox();
        s += &format!(
            "  {:<24} {}  ({:.0} x {:.0} x {:.1} mm)\n",
            part.datei,
            part.name,
            hi[0] - lo[0],
            hi[1] - lo[1],
            hi[2] - lo[2]
        );
    }
    s += "\nDRUCKEN\n";
    s += "  * Alle Teile sind bereits in Druckrichtung ausgerichtet – keine Stützen nötig.\n";
    s += "  * Rahmen liegt mit der Sichtseite auf dem Bett (glatte Front).\n";
    s += "  * Empfehlung: PLA/PETG, 0.2 mm Schichthöhe, 3 Perimeter, 15–20 % Infill.\n";
    s += "  * Drehriegel und Zapfen: mindestens 3 Perimeter bzw. 100 % Infill für die Zapfen.\n";
    if rahmen_teile > 1 || rw_teile > 1 {
        s += &format!(
            "  * Schwalbenschwanz-Passung mit {:.2} mm Spiel. Bei zu strammem Sitz \
             Toleranz erhöhen oder Elefantenfuss-Kompensation im Slicer aktivieren.\n",
            p.toleranz
        );
    }
    s += "\nZUSAMMENBAU (ohne Werkzeug, ohne Kleber)\n";
    let mut n = 1;
    if rahmen_teile > 1 {
        s += &format!(
            "  {n}. Rahmenteile mit der Sichtseite nach unten auf eine ebene Fläche legen und \
             die Schwalbenschwänze von oben senkrecht ineinanderschieben.\n"
        );
        n += 1;
    }
    if p.glas_dicke > 0.0 {
        s += &format!(
            "  {n}. Glas/Acrylglas ({:.0} x {:.0} mm, {:.1} mm) in die Falz legen.\n",
            p.bild_breite, p.bild_hoehe, p.glas_dicke
        );
        n += 1;
    }
    s += &format!("  {n}. Bild mit der Bildseite nach unten einlegen.\n");
    n += 1;
    if rw_teile > 1 {
        s += &format!(
            "  {n}. Rückwandteile über die Schwalbenschwänze verbinden und auf das Bild legen.\n"
        );
    } else {
        s += &format!("  {n}. Rückwand auf das Bild legen (bündig mit der Rahmenrückseite).\n");
    }
    n += 1;
    s += &format!(
        "  {n}. {} Drehriegel mit dem Loch auf die geschlitzten Zapfen drücken, bis sie einrasten,\n\
         \x20    und über die Rückwand drehen. Zum Öffnen einfach zurückdrehen.\n",
        zapfen.len()
    );
    n += 1;
    if !haenger.is_empty() {
        let txt = match haenger[0] {
            Haenger::Schluessel { .. } => {
                "Nagel- oder Schraubenkopf (max. 7.5 mm Ø, Schaft max. 3.2 mm Ø) \
                 ca. 4 mm aus der Wand stehen lassen, in die runde Öffnung stecken \
                 und den Rahmen nach unten ziehen."
            }
            Haenger::Zacken { .. } => {
                "Nagel ca. 4–5 mm aus der Wand stehen lassen, Rahmen mit der Öffnung \
                 darüberführen und in einer Zacke einrasten lassen (Feinjustierung der \
                 Neigung über die Zackenwahl)."
            }
        };
        let mehr = if haenger.len() > 1 {
            format!(" Zwei Aufhängepunkte im Abstand von {:.0} mm.", m.ar)
        } else {
            String::new()
        };
        s += &format!("  {n}. Aufhängen: {txt}{mehr}\n");
        n += 1;
    }
    if fuesse > 0 {
        s += &format!(
            "  {n}. Aufstellen: {} Standfuss/-füsse von unten auf die untere Rahmenleiste stecken \
             (Neigung {:.0}°).\n",
            fuesse, p.neigung
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(p: &Params) -> Design {
        let d = generate(p).expect("Design");
        for part in &d.parts {
            assert_eq!(part.mesh.open_edges(), 0, "{} nicht geschlossen", part.name);
            assert!(part.mesh.volume() > 0.0, "{} Volumen", part.name);
            let (lo, hi) = part.mesh.bbox();
            assert!(lo[2].abs() < 1e-9);
            let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
            assert!(
                w <= p.druckbett_x && h <= p.druckbett_y,
                "{} passt nicht aufs Bett: {w} x {h}",
                part.name
            );
        }
        d
    }

    #[test]
    fn standard() {
        let d = check(&Params::default());
        assert_eq!(d.parts[0].name, "Rahmen");
    }

    #[test]
    fn alle_varianten() {
        for form in Rahmenform::ALLE {
            for profil in Profil::ALLE {
                for auf in Aufhaengung::ALLE {
                    for fuss in Standfuss::ALLE {
                        let p = Params {
                            form,
                            profil,
                            aufhaengung: auf,
                            standfuss: fuss,
                            ..Params::default()
                        };
                        check(&p);
                    }
                }
            }
        }
    }

    #[test]
    fn gross_geteilt() {
        for (w, h) in [(210.0, 150.0), (150.0, 210.0), (210.0, 297.0), (300.0, 200.0)] {
            for form in Rahmenform::ALLE {
                let p = Params {
                    bild_breite: w,
                    bild_hoehe: h,
                    form,
                    standfuss: Standfuss::Steckfuesse,
                    ..Params::default()
                };
                let d = check(&p);
                assert!(d.parts.iter().filter(|x| x.datei.starts_with("rahmen")).count() > 1);
            }
        }
    }
}
