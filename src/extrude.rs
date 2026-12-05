//! Schicht-Extrusions-Engine.
//!
//! Ein Bauteil wird als Liste von [`Layer`]n beschrieben. Jede Schicht reicht
//! von `z0` bis `z1` und besteht aus geschlossenen Konturen (Ringe). Die Ringe
//! bei `z0` und `z1` haben gleich viele Punkte; korrespondierende Punkte werden
//! linear verbunden. Damit entstehen echte Schrägen (Fasen, Rundungen,
//! Konen) statt Treppenstufen.
//!
//! Aussenkonturen laufen im Gegenuhrzeigersinn, Löcher im Uhrzeigersinn (das
//! Material liegt immer links der Laufrichtung). Schichten, die sich im selben
//! z-Bereich befinden, dürfen sich nicht überlappen oder berühren.
//!
//! An jeder z-Ebene wird eine eingeschränkte Delaunay-Triangulierung aller
//! Konturen darunter und darüber erstellt; daraus ergeben sich die
//! horizontalen Flächen. Die Seitenwände werden exakt an den Punkten dieser
//! Triangulierung unterteilt, sodass ein wasserdichtes, mannigfaltiges Netz
//! ohne T-Stösse entsteht.

use crate::mesh::Mesh;
use spade::handles::FixedVertexHandle;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::HashMap;

pub type P2 = [f64; 2];

const SNAP: f64 = 1e4; // Raster 0.1 µm
const EPS: f64 = 1.5e-4;

#[derive(Clone, Debug)]
pub struct Layer {
    pub z0: f64,
    pub z1: f64,
    pub rings0: Vec<Vec<P2>>,
    pub rings1: Vec<Vec<P2>>,
}

impl Layer {
    /// Senkrechte Extrusion.
    pub fn prism(z0: f64, z1: f64, rings: Vec<Vec<P2>>) -> Layer {
        Layer {
            z0,
            z1,
            rings0: rings.clone(),
            rings1: rings,
        }
    }

}

fn snap(v: f64) -> f64 {
    (v * SNAP).round() / SNAP
}

fn key(p: P2) -> (i64, i64) {
    ((p[0] * SNAP).round() as i64, (p[1] * SNAP).round() as i64)
}

fn lerp_rings(a: &[Vec<P2>], b: &[Vec<P2>], t: f64) -> Vec<Vec<P2>> {
    a.iter()
        .zip(b)
        .map(|(ra, rb)| {
            ra.iter()
                .zip(rb)
                .map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t])
                .collect()
        })
        .collect()
}

/// Gerade-ungerade-Regel über alle Ringe.
pub fn point_in_rings(rings: &[&Vec<P2>], p: P2) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        let mut j = n - 1;
        for i in 0..n {
            let a = ring[i];
            let b = ring[j];
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
            j = i;
        }
    }
    inside
}

struct SubLayer {
    plane0: usize,
    plane1: usize,
    rings0: Vec<Vec<P2>>,
    rings1: Vec<Vec<P2>>,
}

/// Ergebnis der Triangulierung einer Ebene.
struct Plane {
    /// Punktketten je Segment (Schlüssel: gerichtetes Punktpaar).
    chains: HashMap<((i64, i64), (i64, i64)), Vec<FixedVertexHandle>>,
    positions: Vec<P2>,
}

fn seg_intersection(a: P2, b: P2, c: P2, d: P2) -> Option<P2> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let qp = [c[0] - a[0], c[1] - a[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / den;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / den;
    let lr = (r[0] * r[0] + r[1] * r[1]).sqrt();
    let ls = (s[0] * s[0] + s[1] * s[1]).sqrt();
    let et = EPS / lr;
    let eu = EPS / ls;
    if t > et && t < 1.0 - et && u > eu && u < 1.0 - eu {
        Some([a[0] + t * r[0], a[1] + t * r[1]])
    } else {
        None
    }
}

/// Parameter t, falls p (innerhalb EPS) auf dem Inneren der Strecke a-b liegt.
fn on_segment(a: P2, b: P2, p: P2) -> Option<f64> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    if l2 < 1e-16 {
        return None;
    }
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2;
    let l = l2.sqrt();
    if t <= EPS / l || t >= 1.0 - EPS / l {
        return None;
    }
    let q = [a[0] + t * d[0], a[1] + t * d[1]];
    let dist = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
    if dist < EPS {
        Some(t)
    } else {
        None
    }
}

/// Baut aus den Schichten ein wasserdichtes Dreiecksnetz.
pub fn build_mesh(layers: &[Layer]) -> Mesh {
    // 1. Alle z-Ebenen sammeln
    let mut zs: Vec<f64> = layers
        .iter()
        .flat_map(|l| [snap(l.z0), snap(l.z1)])
        .collect();
    zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let plane_of = |z: f64| -> usize {
        zs.iter()
            .position(|&p| (p - snap(z)).abs() < 1e-6)
            .expect("Ebene")
    };

    // 2. Schichten an Zwischenebenen aufteilen
    let mut subs: Vec<SubLayer> = Vec::new();
    for l in layers {
        let i0 = plane_of(l.z0);
        let i1 = plane_of(l.z1);
        assert!(i1 > i0, "Schicht ohne Höhe");
        let snap_rings = |rs: Vec<Vec<P2>>| -> Vec<Vec<P2>> {
            rs.into_iter()
                .map(|r| r.into_iter().map(|p| [snap(p[0]), snap(p[1])]).collect())
                .collect()
        };
        let mut prev = snap_rings(l.rings0.clone());
        for i in i0..i1 {
            let next = if i + 1 == i1 {
                snap_rings(l.rings1.clone())
            } else {
                let t = (zs[i + 1] - l.z0) / (l.z1 - l.z0);
                snap_rings(lerp_rings(&l.rings0, &l.rings1, t))
            };
            subs.push(SubLayer {
                plane0: i,
                plane1: i + 1,
                rings0: prev,
                rings1: next.clone(),
            });
            prev = next;
        }
    }

    let mut mesh = Mesh::default();
    let mut vmap: HashMap<(usize, usize), u32> = HashMap::new();
    let mut planes: Vec<Plane> = Vec::with_capacity(zs.len());

    // 3. Horizontale Flächen je Ebene
    for (pi, &z) in zs.iter().enumerate() {
        let below: Vec<&Vec<P2>> = subs
            .iter()
            .filter(|s| s.plane1 == pi)
            .flat_map(|s| s.rings1.iter())
            .collect();
        let above: Vec<&Vec<P2>> = subs
            .iter()
            .filter(|s| s.plane0 == pi)
            .flat_map(|s| s.rings0.iter())
            .collect();

        // Segmente (ungerichtet, dedupliziert)
        let mut segs: Vec<(P2, P2)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for ring in below.iter().chain(above.iter()) {
            let n = ring.len();
            for i in 0..n {
                let a = ring[i];
                let b = ring[(i + 1) % n];
                let (ka, kb) = (key(a), key(b));
                if ka == kb {
                    continue;
                }
                let k = if ka < kb { (ka, kb) } else { (kb, ka) };
                if seen.insert(k) {
                    segs.push((a, b));
                }
            }
        }

        // Punkte: Ecken + Schnittpunkte
        let mut pts: Vec<P2> = Vec::new();
        let mut pkeys: HashMap<(i64, i64), usize> = HashMap::new();
        let mut add_pt = |p: P2, pts: &mut Vec<P2>| {
            let p = [snap(p[0]), snap(p[1])];
            let k = key(p);
            if let std::collections::hash_map::Entry::Vacant(e) = pkeys.entry(k) {
                e.insert(pts.len());
                pts.push(p);
            }
        };
        for ring in below.iter().chain(above.iter()) {
            for &p in ring.iter() {
                add_pt(p, &mut pts);
            }
        }
        let bboxes: Vec<[f64; 4]> = segs
            .iter()
            .map(|(a, b)| {
                [
                    a[0].min(b[0]) - EPS,
                    a[1].min(b[1]) - EPS,
                    a[0].max(b[0]) + EPS,
                    a[1].max(b[1]) + EPS,
                ]
            })
            .collect();
        for i in 0..segs.len() {
            for j in (i + 1)..segs.len() {
                let (p, q) = (bboxes[i], bboxes[j]);
                if p[2] < q[0] || q[2] < p[0] || p[3] < q[1] || q[3] < p[1] {
                    continue;
                }
                if let Some(x) = seg_intersection(segs[i].0, segs[i].1, segs[j].0, segs[j].1) {
                    add_pt(x, &mut pts);
                }
            }
        }

        let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> =
            ConstrainedDelaunayTriangulation::new();
        let mut handles: HashMap<(i64, i64), FixedVertexHandle> = HashMap::new();
        for &p in &pts {
            let h = cdt.insert(Point2::new(p[0], p[1])).expect("CDT insert");
            handles.insert(key(p), h);
        }

        // Constraints einfügen, Ketten merken
        let mut chains = HashMap::new();
        for (si, &(a, b)) in segs.iter().enumerate() {
            let bb = bboxes[si];
            let mut on: Vec<(f64, P2)> = pts
                .iter()
                .filter(|p| p[0] >= bb[0] && p[0] <= bb[2] && p[1] >= bb[1] && p[1] <= bb[3])
                .filter_map(|&p| on_segment(a, b, p).map(|t| (t, p)))
                .collect();
            on.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
            let mut seq: Vec<P2> = vec![a];
            seq.extend(on.into_iter().map(|x| x.1));
            seq.push(b);
            let mut chain: Vec<FixedVertexHandle> = vec![handles[&key(a)]];
            for w in seq.windows(2) {
                let ha = handles[&key(w[0])];
                let hb = handles[&key(w[1])];
                let edges = cdt.add_constraint_and_split(ha, hb, |p| p);
                for e in edges {
                    let to = cdt.directed_edge(e).to().fix();
                    chain.push(to);
                }
                if *chain.last().unwrap() != hb {
                    chain.push(hb);
                }
            }
            chains.insert((key(a), key(b)), chain);
        }

        let positions: Vec<P2> = cdt
            .vertices()
            .map(|v| [v.position().x, v.position().y])
            .collect();

        // Ketten validieren (falls spätere Constraints sie geteilt haben)
        for ((ka, kb), chain) in chains.iter_mut() {
            let ok = chain
                .windows(2)
                .all(|w| cdt.get_edge_from_neighbors(w[0], w[1]).is_some());
            if !ok {
                let a = positions[handles[ka].index()];
                let b = positions[handles[kb].index()];
                let mut on: Vec<(f64, usize)> = positions
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &p)| on_segment(a, b, p).map(|t| (t, i)))
                    .collect();
                on.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
                let mut c = vec![handles[ka]];
                c.extend(on.into_iter().map(|x| FixedVertexHandle::from_index(x.1)));
                c.push(handles[kb]);
                *chain = c;
            }
        }

        // Dreiecke klassifizieren
        for face in cdt.inner_faces() {
            let vs = face.vertices();
            let p: Vec<P2> = vs
                .iter()
                .map(|v| [v.position().x, v.position().y])
                .collect();
            let c = [
                (p[0][0] + p[1][0] + p[2][0]) / 3.0,
                (p[0][1] + p[1][1] + p[2][1]) / 3.0,
            ];
            let area2 =
                (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if area2.abs() < 1e-12 {
                continue;
            }
            let ib = point_in_rings(&below, c);
            let ia = point_in_rings(&above, c);
            if ib == ia {
                continue;
            }
            let ids: Vec<u32> = vs
                .iter()
                .map(|v| {
                    let idx = v.fix().index();
                    *vmap.entry((pi, idx)).or_insert_with(|| {
                        let pos = v.position();
                        mesh.vertices.push([pos.x, pos.y, z]);
                        (mesh.vertices.len() - 1) as u32
                    })
                })
                .collect();
            // Deckfläche (ib && !ia) zeigt nach oben => CCW
            let want_ccw = ib && !ia;
            if (area2 > 0.0) == want_ccw {
                mesh.triangles.push([ids[0], ids[1], ids[2]]);
            } else {
                mesh.triangles.push([ids[0], ids[2], ids[1]]);
            }
        }

        planes.push(Plane { chains, positions });
    }

    // 4. Seitenwände
    let mut vid = |mesh: &mut Mesh, pi: usize, h: FixedVertexHandle| -> u32 {
        let idx = h.index();
        let pos = planes[pi].positions[idx];
        let z = zs[pi];
        *vmap.entry((pi, idx)).or_insert_with(|| {
            mesh.vertices.push([pos[0], pos[1], z]);
            (mesh.vertices.len() - 1) as u32
        })
    };

    let chain_of = |pi: usize, a: P2, b: P2| -> Vec<FixedVertexHandle> {
        let (ka, kb) = (key(a), key(b));
        if ka == kb {
            // entarteter Punkt: einzelner Vertex
            for ((x, y), c) in &planes[pi].chains {
                if *x == ka {
                    return vec![c[0]];
                }
                if *y == ka {
                    return vec![*c.last().unwrap()];
                }
            }
            panic!("Punkt nicht gefunden");
        }
        if let Some(c) = planes[pi].chains.get(&(ka, kb)) {
            c.clone()
        } else if let Some(c) = planes[pi].chains.get(&(kb, ka)) {
            c.iter().rev().copied().collect()
        } else {
            panic!("Segment nicht gefunden");
        }
    };

    for s in &subs {
        for (r0, r1) in s.rings0.iter().zip(&s.rings1) {
            let n = r0.len();
            for i in 0..n {
                let (a0, b0) = (r0[i], r0[(i + 1) % n]);
                let (a1, b1) = (r1[i], r1[(i + 1) % n]);
                let cb = chain_of(s.plane0, a0, b0);
                let ct = chain_of(s.plane1, a1, b1);
                let param = |pi: usize, c: &[FixedVertexHandle], a: P2, b: P2| -> Vec<f64> {
                    let d = [b[0] - a[0], b[1] - a[1]];
                    let l2 = d[0] * d[0] + d[1] * d[1];
                    c.iter()
                        .enumerate()
                        .map(|(k, h)| {
                            if l2 < 1e-16 {
                                return if c.len() == 1 { 0.5 } else { k as f64 / (c.len() - 1) as f64 };
                            }
                            let p = planes[pi].positions[h.index()];
                            ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2
                        })
                        .collect()
                };
                let tb = param(s.plane0, &cb, a0, b0);
                let tt = param(s.plane1, &ct, a1, b1);
                let bid: Vec<u32> = cb.iter().map(|&h| vid(&mut mesh, s.plane0, h)).collect();
                let tid: Vec<u32> = ct.iter().map(|&h| vid(&mut mesh, s.plane1, h)).collect();
                // Reissverschluss-Triangulierung
                let (mut i, mut j) = (0usize, 0usize);
                while i + 1 < bid.len() || j + 1 < tid.len() {
                    let adv_bottom = if i + 1 >= bid.len() {
                        false
                    } else if j + 1 >= tid.len() {
                        true
                    } else {
                        tb[i + 1] <= tt[j + 1]
                    };
                    if adv_bottom {
                        mesh.triangles.push([bid[i], bid[i + 1], tid[j]]);
                        i += 1;
                    } else {
                        mesh.triangles.push([bid[i], tid[j + 1], tid[j]]);
                        j += 1;
                    }
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: P2, h: f64) -> Vec<P2> {
        vec![
            [c[0] - h, c[1] - h],
            [c[0] + h, c[1] - h],
            [c[0] + h, c[1] + h],
            [c[0] - h, c[1] + h],
        ]
    }

    #[test]
    fn cube_is_closed() {
        let m = build_mesh(&[Layer::prism(0.0, 1.0, vec![square([0.0, 0.0], 1.0)])]);
        assert_eq!(m.open_edges(), 0);
        assert!((m.volume() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn stacked_with_holes_and_slopes() {
        let mut hole = square([0.0, 0.0], 3.0);
        hole.reverse();
        let mut hole2 = square([0.5, 0.0], 4.0);
        hole2.reverse();
        let layers = vec![
            Layer {
                z0: 0.0,
                z1: 2.0,
                rings0: vec![square([0.0, 0.0], 8.0), hole.clone()],
                rings1: vec![square([0.0, 0.0], 10.0), hole.clone()],
            },
            Layer::prism(2.0, 5.0, vec![square([0.0, 0.0], 10.0), hole2]),
            Layer {
                z0: 5.0,
                z1: 7.0,
                rings0: vec![square([7.0, 7.0], 1.5)],
                rings1: vec![square([7.0, 7.0], 0.5)],
            },
            Layer::prism(1.0, 3.0, vec![square([20.0, 0.0], 2.0)]),
        ];
        let m = build_mesh(&layers);
        assert_eq!(m.open_edges(), 0);
        assert!(m.volume() > 0.0);
    }
}
