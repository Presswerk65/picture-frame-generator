//! Surface textures for the front of the frame (displacement maps).
//!
//! The frame is printed face down, so the front lies on the print bed. A
//! texture can therefore only be pressed *into* the surface: the flat front
//! face is re-meshed with a fine grid and every grid point is moved inwards
//! (+z) by `depth * height(x, y) * mask`. The mask fades the texture out
//! towards the edges of the face so the boundary – shared with the side
//! walls – stays untouched and the mesh stays watertight.

use crate::mesh::Mesh;
use crate::params::{Params, Texture};
use spade::handles::FixedVertexHandle;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Grey scale image, values 0 (black) ..= 1 (white).
struct Gray {
    w: usize,
    h: usize,
    px: Vec<f32>,
}

impl Gray {
    fn load(path: &str) -> Result<Gray, String> {
        let img = image::open(path).map_err(|e| format!("{path}: {e}"))?.to_luma32f();
        let (w, h) = (img.width() as usize, img.height() as usize);
        if w < 2 || h < 2 {
            return Err(format!("{path}: image too small"));
        }
        Ok(Gray { w, h, px: img.into_raw() })
    }
    /// Bilinear, tiled; (s, t) in image widths.
    fn sample(&self, s: f64, t: f64) -> f64 {
        let x = s.rem_euclid(1.0) * self.w as f64 - 0.5;
        let y = t.rem_euclid(1.0) * self.h as f64 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |i: f64, j: f64| {
            let i = (i as isize).rem_euclid(self.w as isize) as usize;
            let j = (j as isize).rem_euclid(self.h as isize) as usize;
            self.px[j * self.w + i] as f64
        };
        let a = at(x0, y0) * (1.0 - fx) + at(x0 + 1.0, y0) * fx;
        let b = at(x0, y0 + 1.0) * (1.0 - fx) + at(x0 + 1.0, y0 + 1.0) * fx;
        a * (1.0 - fy) + b * fy
    }
}

/// A texture pattern: height 0 (surface) ..= 1 (deepest).
pub struct Pattern {
    kind: Texture,
    scale: f64,
    cos: f64,
    sin: f64,
    invert: bool,
    image: Option<Gray>,
}

fn hash(i: i64, j: i64) -> f64 {
    let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in [0, 1].
fn noise(x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (fx, fy) = (x - i, y - j);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (i, j) = (i as i64, j as i64);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * s(fx);
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * s(fx);
    a + (b - a) * s(fy)
}

/// Fractal noise in [0, 1].
fn fbm(x: f64, y: f64) -> f64 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..5 {
        sum += amp * noise(x * f + 17.0 * o as f64, y * f - 11.0 * o as f64);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / norm
}

/// Distance to the nearest integer (0 ..= 0.5).
fn dint(t: f64) -> f64 {
    (t - t.round()).abs()
}

/// V-groove of full width w (in pattern units) centred on distance d = 0.
fn groove(d: f64, w: f64) -> f64 {
    (1.0 - d / (w / 2.0)).clamp(0.0, 1.0)
}

impl Pattern {
    pub fn new(p: &Params) -> Result<Pattern, String> {
        let image = if p.texture == Texture::Image {
            if p.texture_image.trim().is_empty() {
                return Err("no image selected".into());
            }
            Some(Gray::load(p.texture_image.trim())?)
        } else {
            None
        };
        let r = p.texture_rotation.to_radians();
        Ok(Pattern {
            kind: p.texture,
            scale: p.texture_scale.max(0.5),
            cos: r.cos(),
            sin: r.sin(),
            invert: p.texture_invert,
            image,
        })
    }

    /// Height at (x, y) in mm: 0 = surface, 1 = deepest.
    pub fn height(&self, x: f64, y: f64) -> f64 {
        let u = (x * self.cos + y * self.sin) / self.scale;
        let v = (-x * self.sin + y * self.cos) / self.scale;
        let h = match self.kind {
            Texture::None => 0.0,
            Texture::Waves => 0.5 - 0.5 * (TAU * u).cos(),
            Texture::Grooves => groove(dint(u), 0.4),
            Texture::Knurl => groove(dint(u + v), 0.35).max(groove(dint(u - v), 0.35)),
            Texture::Weave => {
                // alternating warp and weft threads
                let (cu, cv) = ((2.0 * u).floor() as i64, (2.0 * v).floor() as i64);
                let warp_on_top = (cu + cv).rem_euclid(2) == 0;
                let (a, b) = if warp_on_top { (u, v) } else { (v, u) };
                let thread = (PI * 2.0 * a).sin().abs(); // 0 between threads
                let along = (PI * 2.0 * b).sin().abs();
                1.0 - thread.powf(0.5) * (0.6 + 0.4 * along)
            }
            Texture::Hexagons => {
                // honeycomb with V-grooves between the cells (centre spacing 1)
                let s3 = 3f64.sqrt();
                let b = (2.0 * v / s3).round();
                let a = (u - b / 2.0).round();
                let mut best = f64::INFINITY;
                for da in -1..=1 {
                    for db in -1..=1 {
                        let (ca, cb) = (a + da as f64, b + db as f64);
                        let c = [ca + cb / 2.0, cb * s3 / 2.0];
                        let q = [u - c[0], v - c[1]];
                        let hd = (0..3)
                            .map(|k| {
                                let t = PI / 3.0 * k as f64;
                                (q[0] * t.cos() + q[1] * t.sin()).abs()
                            })
                            .fold(0.0, f64::max);
                        best = best.min(hd);
                    }
                }
                groove(0.5 - best, 0.22)
            }
            Texture::Bricks => {
                let row = (2.0 * v).floor();
                let uu = u + if (row as i64).rem_euclid(2) == 1 { 0.5 } else { 0.0 };
                let d = dint(uu).min(dint(2.0 * v) / 2.0);
                groove(d, 0.18)
            }
            Texture::Dimples => {
                // hexagonally packed spherical dimples
                let s3 = 3f64.sqrt();
                let b = (2.0 * v / s3).round();
                let a = (u - b / 2.0).round();
                let mut best = f64::INFINITY;
                for da in -1..=1 {
                    for db in -1..=1 {
                        let (ca, cb) = (a + da as f64, b + db as f64);
                        let c = [ca + cb / 2.0, cb * s3 / 2.0];
                        best = best.min((u - c[0]).hypot(v - c[1]));
                    }
                }
                let r = 0.35;
                if best < r { (1.0 - (best / r).powi(2)).sqrt() } else { 0.0 }
            }
            Texture::Hammered => {
                // shallow round dents of random size (Voronoi)
                let (i, j) = (u.floor() as i64, v.floor() as i64);
                let mut h: f64 = 0.0;
                for di in -1..=1 {
                    for dj in -1..=1 {
                        let (ci, cj) = (i + di, j + dj);
                        let c = [ci as f64 + hash(ci, cj), cj as f64 + hash(cj, ci + 7)];
                        let r = 0.45 + 0.35 * hash(ci + 3, cj - 5);
                        let d = (u - c[0]).hypot(v - c[1]);
                        if d < r {
                            h = h.max((1.0 - (d / r).powi(2)) * (0.6 + 0.4 * hash(ci - 2, cj + 9)));
                        }
                    }
                }
                h
            }
            Texture::WoodGrain => {
                // thin grain lines along u, distorted by noise
                let w = v * 1.6 + 1.2 * fbm(u * 0.15, v * 0.35);
                let line = groove(dint(w), 0.35);
                line * (0.55 + 0.45 * noise(u * 0.5, v * 2.0))
            }
            Texture::Stucco => {
                let n = fbm(u * 1.5, v * 1.5);
                ((n - 0.35) / 0.4).clamp(0.0, 1.0)
            }
            Texture::Image => match &self.image {
                // dark = deep; the image is `scale` mm wide, aspect ratio kept
                Some(img) => {
                    let aspect = img.h as f64 / img.w as f64;
                    1.0 - img.sample(u, -v / aspect)
                }
                None => 0.0,
            },
        };
        let h = h.clamp(0.0, 1.0);
        if self.invert { 1.0 - h } else { h }
    }
}

/// Grey scale swatch (n x n pixels, 0 = deep) showing about 3 repeats.
pub fn swatch(p: &Params, n: usize) -> Option<Vec<u8>> {
    let pat = Pattern::new(p).ok()?;
    if p.texture == Texture::None {
        return None;
    }
    let size = if p.texture == Texture::Image { p.texture_scale } else { 3.0 * p.texture_scale };
    let mut v = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let x = (i as f64 + 0.5) / n as f64 * size;
            let y = (1.0 - (j as f64 + 0.5) / n as f64) * size;
            let h = pat.height(x, y);
            // light from the top left on the height field
            let e = size / n as f64;
            let dx = pat.height(x + e, y) - h;
            let dy = pat.height(x, y + e) - h;
            let shade = (0.75 - 0.6 * h + 2.0 * (dx - dy)).clamp(0.0, 1.0);
            v.push((40.0 + 200.0 * shade) as u8);
        }
    }
    Some(v)
}

type P2 = [f64; 2];

/// Angle of the texture mesh grid against the pattern (no multiple of 30°).
const GRID_ANGLE_DEG: f64 = 13.0;

fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn seg_dist(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Uniform grid of boundary segments for fast distance and inside tests.
struct SegGrid {
    segs: Vec<(P2, P2)>,
    lo: P2,
    cell: f64,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<u32>>,
}

impl SegGrid {
    fn new(segs: Vec<(P2, P2)>, cell: f64) -> SegGrid {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for (a, b) in &segs {
            for p in [a, b] {
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
        }
        let nx = (((hi[0] - lo[0]) / cell).ceil() as usize).max(1) + 1;
        let ny = (((hi[1] - lo[1]) / cell).ceil() as usize).max(1) + 1;
        let mut cells = vec![Vec::new(); nx * ny];
        for (k, (a, b)) in segs.iter().enumerate() {
            let i0 = ((a[0].min(b[0]) - lo[0]) / cell).floor() as usize;
            let i1 = ((a[0].max(b[0]) - lo[0]) / cell).floor() as usize;
            let j0 = ((a[1].min(b[1]) - lo[1]) / cell).floor() as usize;
            let j1 = ((a[1].max(b[1]) - lo[1]) / cell).floor() as usize;
            for j in j0..=j1.min(ny - 1) {
                for i in i0..=i1.min(nx - 1) {
                    cells[j * nx + i].push(k as u32);
                }
            }
        }
        SegGrid { segs, lo, cell, nx, ny, cells }
    }

    /// Distance to the boundary, capped at `max`.
    fn dist(&self, p: P2, max: f64) -> f64 {
        let r = (max / self.cell).ceil() as isize;
        let ci = ((p[0] - self.lo[0]) / self.cell).floor() as isize;
        let cj = ((p[1] - self.lo[1]) / self.cell).floor() as isize;
        let mut best = max;
        for j in (cj - r).max(0)..=(cj + r).min(self.ny as isize - 1) {
            for i in (ci - r).max(0)..=(ci + r).min(self.nx as isize - 1) {
                for &k in &self.cells[j as usize * self.nx + i as usize] {
                    let (a, b) = self.segs[k as usize];
                    best = best.min(seg_dist(p, a, b));
                }
            }
        }
        best
    }

    /// Even-odd inside test (ray towards +x).
    fn inside(&self, p: P2) -> bool {
        let cj = ((p[1] - self.lo[1]) / self.cell).floor();
        if cj < 0.0 || cj as usize >= self.ny {
            return false;
        }
        let cj = cj as usize;
        let ci = (((p[0] - self.lo[0]) / self.cell).floor().max(0.0) as usize).min(self.nx - 1);
        let mut inside = false;
        for i in ci..self.nx {
            for &k in &self.cells[cj * self.nx + i] {
                let (a, b) = self.segs[k as usize];
                if (a[1] > p[1]) != (b[1] > p[1]) {
                    let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    // count each crossing only in the cell that contains it
                    let cx = (((x - self.lo[0]) / self.cell).floor().max(0.0) as usize).min(self.nx - 1);
                    if x > p[0] && cx == i {
                        inside = !inside;
                    }
                }
            }
        }
        inside
    }
}

/// Re-meshes the front face (z = 0) of `mesh` with spacing `res` and presses
/// the pattern in by up to `depth`. Returns the number of displaced points.
pub fn apply_front(mesh: &mut Mesh, pat: &Pattern, depth: f64, border: f64, res: f64) -> Result<usize, String> {
    let on_front = |t: &[u32; 3]| t.iter().all(|&i| mesh.vertices[i as usize][2].abs() < 1e-9);
    let (front, rest): (Vec<[u32; 3]>, Vec<[u32; 3]>) = mesh.triangles.iter().partition(|t| on_front(t));
    if front.is_empty() {
        return Ok(0);
    }
    // boundary edges of the front face (used by exactly one front triangle)
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &front {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let edges: Vec<(u32, u32)> = count.into_iter().filter(|e| e.1 == 1).map(|e| e.0).collect();
    let pos = |i: u32| -> P2 {
        let v = mesh.vertices[i as usize];
        [v[0], v[1]]
    };
    let segs: Vec<(P2, P2)> = edges.iter().map(|&(a, b)| (pos(a), pos(b))).collect();
    let grid = SegGrid::new(segs, (border.max(res) * 2.0).max(1.0));

    // triangulation: boundary vertices (kept) + grid points (displaced)
    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> = ConstrainedDelaunayTriangulation::new();
    let mut to_mesh: HashMap<FixedVertexHandle, u32> = HashMap::new();
    let mut boundary: Vec<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
    boundary.sort_unstable();
    boundary.dedup();
    let mut handle_of: HashMap<u32, FixedVertexHandle> = HashMap::new();
    for &i in &boundary {
        let p = pos(i);
        let h = cdt.insert(Point2::new(p[0], p[1])).map_err(|e| format!("{e:?}"))?;
        if to_mesh.insert(h, i).is_some() {
            return Err("duplicate boundary vertex".into());
        }
        handle_of.insert(i, h);
    }
    for &(a, b) in &edges {
        let split = cdt.add_constraint_and_split(handle_of[&a], handle_of[&b], |p| p);
        if split.len() != 1 {
            return Err("front boundary could not be preserved".into());
        }
    }
    let (lo, hi) = mesh.bbox();
    let dy = res * 3f64.sqrt() / 2.0;
    let n_est = ((hi[0] - lo[0]) / res) * ((hi[1] - lo[1]) / dy);
    if n_est > 6.0e6 {
        return Err("texture resolution too fine for this frame size".into());
    }
    let mut displaced = 0;
    let base = mesh.vertices.len() as u32;
    let mut new_vertices: Vec<[f64; 3]> = Vec::new();
    // The grid is turned against the pattern so that no grid line runs along a
    // groove: straight grooves parallel to the grid (bricks, hexagons, grooves at
    // 0°/60°/120°) give slices that make PrusaSlicer's Arachne perimeter
    // generator fail ("Flow::spacing() produced negative spacing").
    let (gs, gc) = (pat.sin.atan2(pat.cos) + GRID_ANGLE_DEG.to_radians()).sin_cos();
    let to_grid = |x: f64, y: f64| [x * gc + y * gs, -x * gs + y * gc];
    let (mut g_lo, mut g_hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for (x, y) in [(lo[0], lo[1]), (hi[0], lo[1]), (lo[0], hi[1]), (hi[0], hi[1])] {
        let g = to_grid(x, y);
        for i in 0..2 {
            g_lo[i] = g_lo[i].min(g[i]);
            g_hi[i] = g_hi[i].max(g[i]);
        }
    }
    let mut row = 0;
    let mut t = g_lo[1] + dy / 2.0;
    while t < g_hi[1] {
        let mut s = g_lo[0] + if row % 2 == 0 { res / 2.0 } else { res };
        while s < g_hi[0] {
            let (x, y) = (s * gc - t * gs, s * gs + t * gc);
            s += res;
            if x <= lo[0] || x >= hi[0] || y <= lo[1] || y >= hi[1] {
                continue;
            }
            let p = [x, y];
            if grid.inside(p) {
                let d = grid.dist(p, border.max(res));
                if d > 0.35 * res {
                    let mask = if border > 0.0 { smoothstep(d / border) } else { 1.0 };
                    let z = depth * pat.height(x, y) * mask;
                    let h = cdt.insert(Point2::new(x, y)).map_err(|e| format!("{e:?}"))?;
                    to_mesh.insert(h, base + new_vertices.len() as u32);
                    new_vertices.push([x, y, z]);
                    if z > 1e-6 {
                        displaced += 1;
                    }
                }
            }
        }
        t += dy;
        row += 1;
    }
    let mut tris = rest;
    for face in cdt.inner_faces() {
        let vs = face.vertices();
        let p: Vec<P2> = vs.iter().map(|v| [v.position().x, v.position().y]).collect();
        let c = [(p[0][0] + p[1][0] + p[2][0]) / 3.0, (p[0][1] + p[1][1] + p[2][1]) / 3.0];
        let area2 = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area2.abs() < 1e-14 || !grid.inside(c) {
            continue;
        }
        let ids: Vec<u32> = vs.iter().map(|v| to_mesh[&v.fix()]).collect();
        // the front faces downwards (-z): clockwise seen from +z
        if area2 > 0.0 {
            tris.push([ids[0], ids[2], ids[1]]);
        } else {
            tris.push([ids[0], ids[1], ids[2]]);
        }
    }
    mesh.vertices.extend(new_vertices);
    mesh.triangles = tris;
    Ok(displaced)
}
