//! Draws the cat into a small transparent picture. A graphics device would cost tens of megabytes for
//! an animal of seventy pixels, and the interface paints in software anyway.
use crate::math::*;
use crate::model::{Mesh, Model, Pose};

/// How it is looked at.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Pixels for one unit of the model.
    pub unit: f32,
    /// The size of the picture, and where in it the cat stands.
    pub w: usize,
    pub h: usize,
    pub foot: (f32, f32),
    /// Degrees: 0 looks at the viewer, 90 to the right.
    pub yaw: f32,
    /// Degrees it leans to the side, when it hangs.
    pub roll: f32,
    /// How high the feet are above the ground, in units, for the shadow. `None`: nothing below.
    pub shadow: Option<f32>,
    /// Samples along each side of a pixel.
    pub fine: usize,
    /// Lift the cat so that its lowest part touches the ground, even if the pose is above it.
    pub settle: bool,
    /// 0–1: how far the eyes are closed.
    pub closed: f32,
}

/// Of the camera, down on the cat.
const PITCH: f32 = 9.0;

/// Linear light as it is written into a picture.
static TONES: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| (0..1024).map(|i| (i as f32 / 1023.0).powf(1.0 / 2.2) * 255.0).collect());

#[derive(Default)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Premultiplied BGRA.
    pub px: Vec<u8>,
    big: Vec<[u8; 4]>,
    z: Vec<f32>,
    at: Vec<[f32; 3]>,
    lit: Vec<[f32; 3]>,
    /// Faces away from the viewer.
    behind: Vec<bool>,
    body: Vec<V3>,
    norm: Vec<V3>,
}

impl Canvas {
    pub fn draw(&mut self, m: &Model, mesh: &Mesh, pose: &Pose, v: &View) {
        let (n, w, h) = (v.fine.clamp(1, 4), v.w, v.h);
        let (bw, bh) = (w * n, h * n);
        (self.w, self.h) = (w, h);
        self.big.clear();
        self.big.resize(bw * bh, [0; 4]);
        self.z.clear();
        self.z.resize(bw * bh, f32::MIN);
        self.skin(m, mesh, pose);

        let tail: Vec<bool> = m.joints.iter().map(|j| j.name.starts_with("Tail")).collect();
        let low = self.body.iter().zip(&mesh.verts).filter(|(_, v)| !tail[v.joints[0] as usize]).map(|(p, _)| p.y).fold(f32::MAX, f32::min);
        let lift = if v.settle || low < 0.0 { -low } else { 0.0 };
        let (sy, cy) = v.yaw.to_radians().sin_cos();
        let (sp, cp) = PITCH.to_radians().sin_cos();
        let (sr, cr) = v.roll.to_radians().sin_cos();
        let k = v.unit * n as f32;
        let (fx, fy) = (v.foot.0 * n as f32, v.foot.1 * n as f32);
        // It hangs by the neck.
        let pivot = 1.3;
        let turn = |p: V3| {
            let (x, y, z) = (p.x * cy + p.z * sy, p.y, p.z * cy - p.x * sy);
            v3(x * cr - y * sr, x * sr + y * cr, z)
        };
        let tones = &*TONES;
        let key = v3(-0.45, 0.75, 0.62).unit();
        let rim = v3(0.55, 0.45, -0.70).unit();
        let half = (key + v3(0.0, sp, cp)).unit();
        self.at.clear();
        self.lit.clear();
        self.behind.clear();
        let lid = smooth(v.closed * 1.4 - 0.4);
        for ((p, nn), vert) in self.body.iter().zip(&self.norm).zip(&mesh.verts) {
            let q = turn(v3(p.x, p.y + lift - pivot, p.z)) + v3(0.0, pivot, 0.0);
            self.at.push([fx + q.x * k, fy - (q.y * cp - q.z * sp) * k, q.z * cp + q.y * sp]);
            let s = turn(*nn);
            let wrap = (s.dot(key) * 0.5 + 0.5).powi(2);
            let sky = s.y * 0.5 + 0.5;
            // Less light gets to where the ground is near.
            let near = 0.80 + 0.20 * (q.y / 0.6).clamp(0.0, 1.0);
            let back = s.dot(rim).max(0.0).powi(2) * 0.22;
            let spec = if vert.shine > 0.0 { vert.shine * s.dot(half).max(0.0).powi(24) * 0.5 } else { 0.0 };
            let light = v3(0.34, 0.36, 0.42).lerp(v3(0.50, 0.52, 0.56), sky) + v3(0.80, 0.74, 0.66) * wrap + v3(1.0, 0.8, 0.6) * back;
            self.behind.push(s.z * cp + s.y * sp < -0.25);
            let color = if vert.eye { vert.color.lerp(v3(0.06, 0.028, 0.02), lid) } else { vert.color };
            let spec = if vert.eye { spec * (1.0 - lid) } else { spec };
            let c = color.times(light) * near;
            let tone = |x: f32| tones[((x + spec).clamp(0.0, 1.0) * 1023.0) as usize];
            self.lit.push([tone(c.z), tone(c.y), tone(c.x)]);
        }
        for t in &mesh.tris {
            if t.iter().all(|i| self.behind[*i as usize]) {
                continue;
            }
            triangle(&mut self.big, &mut self.z, (bw, bh), t.map(|i| self.at[i as usize]), t.map(|i| self.lit[i as usize]));
        }
        self.shrink(n);
        if let Some(high) = v.shadow {
            self.shadow(v, high);
        }
    }

    fn skin(&mut self, m: &Model, mesh: &Mesh, pose: &Pose) {
        let bones: Vec<Mat> = m.world(pose).iter().zip(&m.joints).map(|(w, j)| w.0.then(&j.unbind)).collect();
        self.body.clear();
        self.norm.clear();
        for v in &mesh.verts {
            let first = &bones[v.joints[0] as usize];
            let (mut p, mut n) = (first.at(v.p), first.dir(v.n));
            if v.weights[0] < 0.999 {
                (p, n) = (p * v.weights[0], n * v.weights[0]);
                for (j, w) in v.joints.iter().zip(v.weights).skip(1).filter(|x| x.1 > 0.0) {
                    let b = &bones[*j as usize];
                    (p, n) = (p + b.at(v.p) * w, n + b.dir(v.n) * w);
                }
            }
            self.body.push(p);
            self.norm.push(n.unit());
        }
    }

    fn shrink(&mut self, n: usize) {
        let all = (n * n) as u32;
        self.px.clear();
        self.px.reserve(self.w * self.h * 4);
        for y in 0..self.h {
            for x in 0..self.w {
                let mut sum = [0u32; 4];
                for r in 0..n {
                    let at = (y * n + r) * self.w * n + x * n;
                    for c in &self.big[at..at + n] {
                        for (s, c) in sum.iter_mut().zip(c) {
                            *s += *c as u32;
                        }
                    }
                }
                self.px.extend(sum.map(|s| ((s + all / 2) / all) as u8));
            }
        }
    }

    /// A soft patch where the cat touches the ground, wider and fainter the higher it is.
    fn shadow(&mut self, v: &View, high: f32) {
        let fade = 1.0 / (1.0 + high * 2.2);
        let side = v.yaw.to_radians().sin().abs();
        let (rx, ry) = (v.unit * (0.50 + 0.42 * side) * (1.0 + high * 0.25), v.unit * 0.22);
        let cy = v.foot.1 + v.unit * 0.04;
        for y in 0..self.h {
            let dy = (y as f32 + 0.5 - cy) / ry;
            if dy.abs() >= 1.0 {
                continue;
            }
            for x in 0..self.w {
                let dx = (x as f32 + 0.5 - v.foot.0) / rx;
                let d = 1.0 - dx * dx - dy * dy;
                if d <= 0.0 {
                    continue;
                }
                let p = &mut self.px[(y * self.w + x) * 4 + 3];
                let under = d.powf(1.4) * 0.72 * fade;
                *p = (*p as f32 + under * (255.0 - *p as f32)).round() as u8;
            }
        }
    }

    /// Which parts of the picture are the cat: boxes, `left, top, right, bottom`, one for every `step` rows.
    pub fn solid(&self, step: usize, until: usize) -> Vec<(i32, i32, i32, i32)> {
        let mut out = vec![];
        for y in (0..self.h.min(until)).step_by(step.max(1)) {
            let end = (y + step).min(self.h).min(until);
            let (mut l, mut r) = (self.w, 0);
            for row in y..end {
                for x in 0..self.w {
                    if self.px[(row * self.w + x) * 4 + 3] > 150 {
                        (l, r) = (l.min(x), r.max(x + 1));
                    }
                }
            }
            if l < r {
                out.push((l as i32, y as i32, r as i32, end as i32));
            }
        }
        out
    }
}

/// The first sample at or after a place; their middles are at halves. Rounding by hand, because `ceil` is a call into a library
/// on processors of every age, and this happens for each side of each triangle.
fn first(x: f32) -> usize {
    let x = x - 0.5;
    let i = x as i32;
    (i + (x > i as f32) as i32).max(0) as usize
}

fn triangle(big: &mut [[u8; 4]], z: &mut [f32], (w, h): (usize, usize), p: [[f32; 3]; 3], c: [[f32; 3]; 3]) {
    let [a, b, d] = p;
    let area = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
    // The body is closed, so what turns its back to the viewer is hidden by what does not.
    if area > -1e-6 || !area.is_finite() {
        return;
    }
    let lo = |i: usize| a[i].min(b[i]).min(d[i]);
    let hi = |i: usize| a[i].max(b[i]).max(d[i]);
    // Most are smaller than a sample and lie between them, so this comes first.
    let (y0, y1) = (first(lo(1)), first(hi(1)).min(h));
    if y0 >= y1 {
        return;
    }
    let (x0, x1) = (first(lo(0)), first(hi(0)).min(w));
    if x0 >= x1 {
        return;
    }
    let k = 1.0 / area;
    // How much the shares of the corners change from one sample to the next.
    let (du, dv) = ((b[1] - d[1]) * k, (d[1] - a[1]) * k);
    let px = x0 as f32 + 0.5;
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let u0 = ((b[0] - px) * (d[1] - py) - (d[0] - px) * (b[1] - py)) * k;
        let v0 = ((d[0] - px) * (a[1] - py) - (a[0] - px) * (d[1] - py)) * k;
        let row = y * w;
        for (n, (z, out)) in z[row + x0..row + x1].iter_mut().zip(&mut big[row + x0..row + x1]).enumerate() {
            let (u, v) = (u0 + du * n as f32, v0 + dv * n as f32);
            let t = 1.0 - u - v;
            if u < 0.0 || v < 0.0 || t < 0.0 {
                continue;
            }
            let deep = a[2] * u + b[2] * v + d[2] * t;
            if deep > *z {
                *z = deep;
                let m = |n: usize| (c[0][n] * u + c[1][n] * v + c[2][n] * t) as u8;
                *out = [m(0), m(1), m(2), 255];
            }
        }
    }
}
