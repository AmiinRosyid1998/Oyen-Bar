//! The little linear algebra a skeleton needs.
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}
impl V3 {
    pub const ONE: V3 = v3(1.0, 1.0, 1.0);
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V3 {
        self * (1.0 / self.len().max(1e-9))
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }
    pub fn times(self, o: V3) -> V3 {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        self * -1.0
    }
}

/// A rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub v: V3,
    pub w: f32,
}
impl Quat {
    pub const NONE: Quat = Quat { v: v3(0.0, 0.0, 0.0), w: 1.0 };
    pub fn around(axis: V3, degrees: f32) -> Quat {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        Quat { v: axis * s, w: c }
    }
    /// The shortest way from one direction to another.
    pub fn between(a: V3, b: V3) -> Quat {
        let (a, b) = (a.unit(), b.unit());
        let w = 1.0 + a.dot(b);
        if w < 1e-4 {
            return Quat::around(v3(1.0, 0.0, 0.0), 180.0);
        }
        Quat { v: a.cross(b), w }.unit()
    }
    pub fn unit(self) -> Quat {
        let k = 1.0 / (self.v.dot(self.v) + self.w * self.w).sqrt().max(1e-9);
        Quat { v: self.v * k, w: self.w * k }
    }
    pub fn back(self) -> Quat {
        Quat { v: -self.v, w: self.w }
    }
    pub fn turn(self, p: V3) -> V3 {
        let t = self.v.cross(p) * 2.0;
        p + t * self.w + self.v.cross(t)
    }
    /// Along the shorter way; close enough to a slerp for poses that are near each other.
    pub fn lerp(self, o: Quat, t: f32) -> Quat {
        let k = if self.v.dot(o.v) + self.w * o.w < 0.0 { -t } else { t };
        Quat { v: self.v * (1.0 - t) + o.v * k, w: self.w * (1.0 - t) + o.w * k }.unit()
    }
}
impl Mul for Quat {
    type Output = Quat;
    fn mul(self, o: Quat) -> Quat {
        Quat { v: o.v * self.w + self.v * o.w + self.v.cross(o.v), w: self.w * o.w - self.v.dot(o.v) }
    }
}

/// An affine map: three columns and an offset.
#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub c: [V3; 3],
    pub t: V3,
}
impl Mat {
    pub fn trs(t: V3, r: Quat, s: V3) -> Mat {
        Mat { c: [r.turn(v3(s.x, 0.0, 0.0)), r.turn(v3(0.0, s.y, 0.0)), r.turn(v3(0.0, 0.0, s.z))], t }
    }
    pub fn dir(&self, p: V3) -> V3 {
        self.c[0] * p.x + self.c[1] * p.y + self.c[2] * p.z
    }
    pub fn at(&self, p: V3) -> V3 {
        self.dir(p) + self.t
    }
    pub fn then(&self, o: &Mat) -> Mat {
        Mat { c: o.c.map(|c| self.dir(c)), t: self.at(o.t) }
    }
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Move `a` towards `b`, as fast for any length of step.
pub fn ease(a: f32, b: f32, rate: f32, dt: f32) -> f32 {
    b + (a - b) * (-rate * dt).exp()
}
