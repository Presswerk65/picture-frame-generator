//! Triangle mesh, STL export and watertightness check.

use std::collections::HashMap;
use std::io::{self, Write};

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn append(&mut self, other: &Mesh, offset: [f64; 3]) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(
            other
                .vertices
                .iter()
                .map(|v| [v[0] + offset[0], v[1] + offset[1], v[2] + offset[2]]),
        );
        self.triangles
            .extend(other.triangles.iter().map(|t| [t[0] + base, t[1] + base, t[2] + base]));
    }

    pub fn bbox(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in &self.vertices {
            for i in 0..3 {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        if self.vertices.is_empty() {
            return ([0.0; 3], [0.0; 3]);
        }
        (lo, hi)
    }

    /// Moves the mesh so that it is centred and sits on z = 0.
    pub fn center_on_bed(&mut self) {
        let (lo, hi) = self.bbox();
        let off = [-(lo[0] + hi[0]) / 2.0, -(lo[1] + hi[1]) / 2.0, -lo[2]];
        for v in &mut self.vertices {
            for i in 0..3 {
                v[i] += off[i];
            }
        }
    }

    pub fn translate(&mut self, d: [f64; 3]) {
        for v in &mut self.vertices {
            for i in 0..3 {
                v[i] += d[i];
            }
        }
    }

    /// Rotates by 180° around the y axis, so the print bed side (front of the
    /// frame) faces up and x appears as seen from the front.
    pub fn flip_front_up(&mut self) {
        for v in &mut self.vertices {
            *v = [-v[0], v[1], -v[2]];
        }
    }

    /// Rotates the mesh around the z axis (degrees).
    pub fn rotate_z(&mut self, deg: f64) {
        if deg == 0.0 {
            return;
        }
        let (s, c) = deg.to_radians().sin_cos();
        for v in &mut self.vertices {
            *v = [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]];
        }
    }

    pub fn normal(&self, t: &[u32; 3]) -> [f64; 3] {
        let a = self.vertices[t[0] as usize];
        let b = self.vertices[t[1] as usize];
        let c = self.vertices[t[2] as usize];
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * w[2] - u[2] * w[1],
            u[2] * w[0] - u[0] * w[2],
            u[0] * w[1] - u[1] * w[0],
        ];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            [n[0] / l, n[1] / l, n[2] / l]
        } else {
            [0.0, 0.0, 0.0]
        }
    }

    /// Volume (positive if normals point outwards).
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for t in &self.triangles {
            let a = self.vertices[t[0] as usize];
            let b = self.vertices[t[1] as usize];
            let c = self.vertices[t[2] as usize];
            v += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
        v / 6.0
    }

    /// Checks that every edge is used exactly twice (in opposite directions).
    /// Returns the number of defective edges.
    pub fn open_edges(&self) -> usize {
        let mut count: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.triangles {
            for i in 0..3 {
                let a = t[i];
                let b = t[(i + 1) % 3];
                *count.entry((a, b)).or_insert(0) += 1;
            }
        }
        let mut bad = 0;
        for (&(a, b), &n) in &count {
            let back = count.get(&(b, a)).copied().unwrap_or(0);
            if n != 1 || back != 1 {
                bad += 1;
            }
        }
        bad
    }

    pub fn write_stl<W: Write>(&self, name: &str, w: &mut W) -> io::Result<()> {
        let mut header = [0u8; 80];
        let txt = format!("picture-frame-generator: {name}");
        let n = txt.len().min(80);
        header[..n].copy_from_slice(&txt.as_bytes()[..n]);
        w.write_all(&header)?;
        w.write_all(&(self.triangles.len() as u32).to_le_bytes())?;
        for t in &self.triangles {
            let n = self.normal(t);
            for c in n {
                w.write_all(&(c as f32).to_le_bytes())?;
            }
            for &i in t {
                for c in self.vertices[i as usize] {
                    w.write_all(&(c as f32).to_le_bytes())?;
                }
            }
            w.write_all(&[0u8, 0u8])?;
        }
        Ok(())
    }
}
