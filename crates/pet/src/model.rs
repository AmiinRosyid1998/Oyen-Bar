//! Reads the cat out of its GLB file: skeleton, skin, colours and animations.
use crate::math::*;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Trs {
    pub t: V3,
    pub r: Quat,
    pub s: V3,
}
impl Trs {
    pub fn lerp(&self, o: &Trs, k: f32) -> Trs {
        Trs { t: self.t.lerp(o.t, k), r: self.r.lerp(o.r, k), s: self.s.lerp(o.s, k) }
    }
}
/// One entry per joint, parents first.
pub type Pose = Vec<Trs>;

#[derive(Debug)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub unbind: Mat,
    /// Where it is, and how it is turned, in the rest pose.
    pub at: V3,
    pub turned: Quat,
}

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub p: V3,
    pub n: V3,
    /// Linear.
    pub color: V3,
    pub shine: f32,
    /// The part of an eye that a lid covers.
    pub eye: bool,
    /// Fur, which has another colour on another cat.
    pub coat: bool,
    pub joints: [u8; 4],
    pub weights: [f32; 4],
}

#[derive(Debug)]
pub struct Clip {
    pub name: String,
    pub secs: f32,
    /// At `RATE` pictures a second; the last one is the end.
    frames: Vec<Pose>,
}
const RATE: f32 = 24.0;
impl Clip {
    /// How one joint is turned at a part of the clip.
    pub fn turned(&self, part: f32, joint: usize) -> Quat {
        let x = part.clamp(0.0, 1.0) * (self.frames.len() - 1) as f32;
        let (a, k) = (x as usize, x.fract());
        self.frames[a][joint].r.lerp(self.frames[(a + 1).min(self.frames.len() - 1)][joint].r, k)
    }
    /// The pose at a part, 0–1, of the clip.
    pub fn pose(&self, part: f32) -> Pose {
        let x = part.clamp(0.0, 1.0) * (self.frames.len() - 1) as f32;
        let (a, k) = (x as usize, x.fract());
        let b = (a + 1).min(self.frames.len() - 1);
        self.frames[a].iter().zip(&self.frames[b]).map(|(a, b)| a.lerp(b, k)).collect()
    }
}

#[derive(Debug)]
pub struct Mesh {
    pub verts: Vec<Vert>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    /// The same for a picture with `unit` pixels for one unit of the model: points too close to be told apart in it are made one.
    /// The face keeps more of them than the fur. What differs in colour, or looks another way, stays apart.
    pub fn fit(&self, unit: f32) -> Mesh {
        let mut seen: HashMap<_, u32> = HashMap::new();
        let (mut verts, mut count): (Vec<Vert>, Vec<f32>) = (vec![], vec![]);
        let place = |v: V3, k: f32| [v.x, v.y, v.z].map(|x| (x * k).floor() as i32);
        let new: Vec<u32> = self
            .verts
            .iter()
            .map(|v| {
                let key = (place(v.p, unit / if v.coat { 2.6 } else { 1.2 }), place(v.color, 5.0), place(v.n, 1.0), v.joints[0], v.eye);
                let i = *seen.entry(key).or_insert_with(|| {
                    verts.push(Vert { p: v3(0.0, 0.0, 0.0), n: v3(0.0, 0.0, 0.0), color: v3(0.0, 0.0, 0.0), ..*v });
                    count.push(0.0);
                    (verts.len() - 1) as u32
                });
                let w = &mut verts[i as usize];
                (w.p, w.n, w.color) = (w.p + v.p, w.n + v.n, w.color + v.color);
                count[i as usize] += 1.0;
                i
            })
            .collect();
        for (v, n) in verts.iter_mut().zip(count) {
            (v.p, v.n, v.color) = (v.p * (1.0 / n), v.n.unit(), v.color * (1.0 / n));
        }
        let mut tris: Vec<[u32; 3]> = self.tris.iter().map(|t| t.map(|i| new[i as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
        // Several may have become the same.
        for t in &mut tris {
            let first = (0..3).min_by_key(|i| t[*i]).unwrap_or(0);
            t.rotate_left(first);
        }
        tris.sort_unstable();
        tris.dedup();
        Mesh { verts, tris }
    }
}

#[derive(Debug)]
pub struct Model {
    pub joints: Vec<Joint>,
    pub rest: Pose,
    /// Whatever the skeleton stands on in the file.
    pub base: Mat,
    pub clips: Vec<Clip>,
    pub mesh: Mesh,
}

fn num(v: &Value) -> usize {
    v.as_u64().unwrap_or(0) as usize
}
fn floats<const N: usize>(v: &Value, or: [f32; N]) -> [f32; N] {
    let mut out = or;
    if let Some(a) = v.as_array() {
        for (o, x) in out.iter_mut().zip(a) {
            *o = x.as_f64().unwrap_or(0.0) as f32;
        }
    }
    out
}

struct File<'a> {
    j: Value,
    bin: &'a [u8],
}
impl File<'_> {
    /// An accessor as rows of numbers.
    fn rows(&self, i: &Value) -> Option<Vec<[f32; 16]>> {
        let a = &self.j["accessors"][num(i)];
        let v = &self.j["bufferViews"][num(&a["bufferView"])];
        let n = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => return None,
        };
        let kind = num(&a["componentType"]);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let from = num(&v["byteOffset"]) + num(&a["byteOffset"]);
        let step = v["byteStride"].as_u64().map_or(n * size, |s| s as usize);
        let unit = |x: f32, max: f32| if a["normalized"].as_bool() == Some(true) { x / max } else { x };
        (0..num(&a["count"]))
            .map(|r| {
                let mut row = [0.0; 16];
                for (c, o) in row.iter_mut().enumerate().take(n) {
                    let at = from + r * step + c * size;
                    let b = self.bin.get(at..at + size)?;
                    *o = match kind {
                        5121 => unit(b[0] as f32, 255.0),
                        5123 => unit(u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
                        5125 => u32::from_le_bytes(b.try_into().ok()?) as f32,
                        5126 => f32::from_le_bytes(b.try_into().ok()?),
                        _ => return None,
                    };
                }
                Some(row)
            })
            .collect()
    }
}

fn node(v: &Value) -> Trs {
    let t = floats(&v["translation"], [0.0; 3]);
    let r = floats(&v["rotation"], [0.0, 0.0, 0.0, 1.0]);
    let s = floats(&v["scale"], [1.0; 3]);
    Trs { t: v3(t[0], t[1], t[2]), r: Quat { v: v3(r[0], r[1], r[2]), w: r[3] }, s: v3(s[0], s[1], s[2]) }
}

impl Model {
    pub fn read(b: &[u8]) -> Option<Model> {
        Self::read_as(b, 1.0)
    }
    /// The body with all its points, for when it is seen from near. It takes some hundredths of a second.
    pub fn fine(b: &[u8]) -> Option<Mesh> {
        Self::read_as(b, 0.4).map(|m| m.mesh)
    }
    /// `coarse`: how far points are from each other, against what a cat on a bar needs.
    fn read_as(b: &[u8], coarse: f32) -> Option<Model> {
        let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
        if b.get(..4)? != b"glTF" {
            return None;
        }
        let json = word(12)?;
        let bin = 20 + json;
        let f = File { j: serde_json::from_slice(b.get(20..bin)?).ok()?, bin: b.get(bin + 8..bin + 8 + word(bin)?)? };
        let nodes = f.j["nodes"].as_array()?;
        let mut parent = vec![None; nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            for c in n["children"].as_array().into_iter().flatten() {
                *parent.get_mut(num(c))? = Some(i);
            }
        }
        let skin = &f.j["skins"][0];
        let listed: Vec<usize> = skin["joints"].as_array()?.iter().map(num).collect();
        let depth = |mut n: usize| {
            let mut d = 0;
            while let Some(p) = parent[n] {
                (n, d) = (p, d + 1);
            }
            d
        };
        // Parents first.
        let mut order: Vec<usize> = (0..listed.len()).collect();
        order.sort_by_key(|i| depth(listed[*i]));
        let mut place = vec![0u8; listed.len()];
        for (new, old) in order.iter().enumerate() {
            place[*old] = new as u8;
        }
        let of_node: HashMap<usize, usize> = order.iter().enumerate().map(|(new, old)| (listed[*old], new)).collect();
        let mut base = Mat::trs(v3(0.0, 0.0, 0.0), Quat::NONE, V3::ONE);
        let mut up = parent[listed[order[0]]];
        while let Some(p) = up {
            let n = node(&nodes[p]);
            base = Mat::trs(n.t, n.r, n.s).then(&base);
            up = parent[p];
        }
        let rest: Pose = order.iter().map(|o| node(&nodes[listed[*o]])).collect();
        let binds = f.rows(&skin["inverseBindMatrices"])?;
        let mut joints: Vec<Joint> = vec![];
        for (new, old) in order.iter().enumerate() {
            let m = binds.get(*old)?;
            let col = |c: usize| v3(m[c * 4], m[c * 4 + 1], m[c * 4 + 2]);
            let parent = parent[listed[*old]].and_then(|p| of_node.get(&p).copied());
            let (at, turned) = match parent {
                Some(p) => (joints[p].at + joints[p].turned.turn(rest[new].t), joints[p].turned * rest[new].r),
                None => (rest[new].t, rest[new].r),
            };
            joints.push(Joint { name: nodes[listed[*old]]["name"].as_str()?.into(), parent, unbind: Mat { c: [col(0), col(1), col(2)], t: col(3) }, at, turned });
        }

        let mut clips = vec![];
        for a in f.j["animations"].as_array()? {
            let mut tracks = vec![];
            let mut secs = 0.0f32;
            for c in a["channels"].as_array()? {
                let s = &a["samplers"][num(&c["sampler"])];
                let times: Vec<f32> = f.rows(&s["input"])?.iter().map(|r| r[0]).collect();
                secs = secs.max(*times.last()?);
                let Some(joint) = of_node.get(&num(&c["target"]["node"])) else { continue };
                tracks.push((*joint, c["target"]["path"].as_str()?.to_string(), s["interpolation"] == "STEP", times, f.rows(&s["output"])?));
            }
            let n = ((secs * RATE).round() as usize).max(1);
            let mut frames = vec![rest.clone(); n + 1];
            for (joint, path, step, times, values) in &tracks {
                for (i, pose) in frames.iter_mut().enumerate() {
                    let t = secs * i as f32 / n as f32;
                    let b = times.partition_point(|x| *x <= t).min(times.len() - 1);
                    let a = b.saturating_sub(1);
                    let k = if b == a || *step { 0.0 } else { ((t - times[a]) / (times[b] - times[a])).clamp(0.0, 1.0) };
                    let (x, y) = (values.get(a)?, values.get(b)?);
                    let (vx, vy) = (v3(x[0], x[1], x[2]), v3(y[0], y[1], y[2]));
                    match path.as_str() {
                        "translation" => pose[*joint].t = vx.lerp(vy, k),
                        "scale" => pose[*joint].s = vx.lerp(vy, k),
                        _ => pose[*joint].r = Quat { v: vx, w: x[3] }.lerp(Quat { v: vy, w: y[3] }, k),
                    }
                }
            }
            clips.push(Clip { name: a["name"].as_str()?.into(), secs, frames });
        }

        let ears = ["Ear.L", "Ear.R"].map(|n| joints.iter().position(|j| j.name == n));
        let mut mesh = Mesh { verts: vec![], tris: vec![] };
        for p in f.j["meshes"][0]["primitives"].as_array()? {
            let a = &p["attributes"];
            let (pos, nor) = (f.rows(&a["POSITION"])?, f.rows(&a["NORMAL"])?);
            let (js, ws) = (f.rows(&a["JOINTS_0"])?, f.rows(&a["WEIGHTS_0"])?);
            let m = &f.j["materials"][num(&p["material"])]["pbrMetallicRoughness"];
            let k = floats(&m["baseColorFactor"], [1.0; 4]);
            let rough = m["roughnessFactor"].as_f64().unwrap_or(1.0) as f32;
            // Only the coat is painted; the others carry the colour of their material.
            let painted = if m["baseColorFactor"].is_null() { f.rows(&a["COLOR_0"]) } else { None };
            let mut verts = vec![];
            for i in 0..pos.len() {
                let c = painted.as_ref().map_or([1.0; 3], |c| [c[i][0], c[i][1], c[i][2]]);
                let first = place.get(js[i][0] as usize).copied().unwrap_or(0) as usize;
                let (mut p, mut n) = (v3(pos[i][0], pos[i][1], pos[i][2]), v3(nor[i][0], nor[i][1], nor[i][2]));
                if ears.contains(&Some(first)) {
                    let (to, looks) = rooted(p, n);
                    // The inside of an ear lies on it.
                    (p, n) = if painted.is_some() { (to, looks) } else { (to + n * 0.012, n) };
                }
                verts.push(Vert {
                    p,
                    n,
                    color: v3(c[0] * k[0], c[1] * k[1], c[2] * k[2]),
                    shine: (0.5 - rough).max(0.0) * 2.0,
                    eye: rough < 0.3,
                    coat: painted.is_some(),
                    joints: std::array::from_fn(|n| place.get(js[i][n] as usize).copied().unwrap_or(0)),
                    weights: std::array::from_fn(|n| ws[i][n]),
                });
            }
            let tris: Vec<u32> = f.rows(&p["indices"])?.iter().map(|r| r[0] as u32).collect();
            if tris.iter().any(|i| *i as usize >= verts.len()) {
                return None;
            }
            // At the size of a cat on a bar most of the points of a big part fall on the same pixel.
            thin(&mut mesh, &verts, &tris, coarse * if painted.is_some() || rough > 0.7 { 0.045 } else { 0.018 });
        }
        // The foot of an ear stays with the head, and more of it goes with the ear towards the tip. So it bends.
        let head = joints.iter().position(|j| j.name == "Head")? as u8;
        for v in mesh.verts.iter_mut().filter(|v| ears.contains(&Some(v.joints[0] as usize))) {
            let k = smooth((v.p.y - 1.47) / 0.30);
            (v.joints, v.weights) = ([v.joints[0], head, 0, 0], [k, 1.0 - k, 0.0, 0.0]);
        }
        Some(Model { joints, rest, base, clips, mesh })
    }
    pub fn joint(&self, name: &str) -> usize {
        self.joints.iter().position(|j| j.name == name).unwrap_or(0)
    }
    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }
    /// Where every joint is, given how each is turned in its parent.
    pub fn world(&self, pose: &Pose) -> Vec<(Mat, Quat)> {
        let mut out: Vec<(Mat, Quat)> = Vec::with_capacity(pose.len());
        for (j, p) in self.joints.iter().zip(pose) {
            let own = Mat::trs(p.t, p.r, p.s);
            out.push(match j.parent {
                Some(q) => (out[q].0.then(&own), out[q].1 * p.r),
                None => (self.base.then(&own), p.r),
            });
        }
        out
    }
}

/// The middle of the head, and how far it reaches.
const HEAD: (V3, V3) = (v3(0.0, 1.19, 0.70), v3(0.578, 0.49, 0.49));
/// How far from the middle of the head, where its surface is 1, and which way that surface looks there.
fn on_head(p: V3) -> (f32, V3) {
    let o = p - HEAD.0;
    let q = v3(o.x / HEAD.1.x, o.y / HEAD.1.y, o.z / HEAD.1.z);
    (q.len(), v3(q.x / HEAD.1.x, q.y / HEAD.1.y, q.z / HEAD.1.z).unit())
}
/// The ears of the model end flat above the head, and their outer corner in the air. Draw the foot of them down into it,
/// and let it grow wider there, so that ear and head are one round line and one light. The place, and where it looks.
fn rooted(p: V3, n: V3) -> (V3, V3) {
    const FOOT: (f32, f32) = (1.49, 0.24);
    let k = 1.0 - smooth((p.y - FOOT.0) / FOOT.1);
    let out = p - HEAD.0;
    let (x, z) = (out.x / HEAD.1.x, out.z / HEAD.1.z);
    let side = (0.955 / x.hypot(z)).min(1.0);
    let high = (1.0 - (x * x + z * z) * side * side).sqrt() * HEAD.1.y * 0.70;
    let p = p.lerp(HEAD.0 + v3(out.x * side, high.min(out.y), out.z * side), k);
    let near = 1.0 - smooth((on_head(p).0 - 1.0) / 0.30);
    // Wider to the front and to the back. The outer side is one bow, from the head to a tip that leans outwards.
    let wide = near * near;
    let up = ((p.y - 1.31) / 0.44).clamp(0.0, 1.0);
    let bow = 0.075 * ((p.y - 1.55) / 0.30).max(0.0).powi(2) - 0.032 * (up * std::f32::consts::PI).sin().powi(2) * smooth((p.x.abs() - 0.30) / 0.2);
    let p = p + v3(bow * p.x.signum(), 0.0, ((p.z - 0.65) / 0.1).clamp(-1.0, 1.0) * 0.05 * wide);
    // What is lowest ends below the fur of the head.
    let (far, looks) = on_head(p);
    let p = p.lerp(HEAD.0 + (p - HEAD.0) * (0.965 / far).min(1.0), smooth((k - 0.93) / 0.07));
    (p, n.lerp(looks, wide).unit())
}

/// Add a part to the mesh, with points that are closer than `cell` made one.
fn thin(to: &mut Mesh, verts: &[Vert], tris: &[u32], cell: f32) {
    let mut seen: HashMap<(i32, i32, i32, u8), u32> = HashMap::new();
    let mut count: Vec<f32> = vec![];
    let first = to.verts.len();
    let new: Vec<u32> = verts
        .iter()
        .map(|v| {
            let q = |x: f32| (x / cell).floor() as i32;
            let i = *seen.entry((q(v.p.x), q(v.p.y), q(v.p.z), v.joints[0])).or_insert_with(|| {
                to.verts.push(Vert { p: v3(0.0, 0.0, 0.0), n: v3(0.0, 0.0, 0.0), color: v3(0.0, 0.0, 0.0), ..*v });
                count.push(0.0);
                (to.verts.len() - 1) as u32
            });
            let w = &mut to.verts[i as usize];
            (w.p, w.n, w.color) = (w.p + v.p, w.n + v.n, w.color + v.color);
            count[i as usize - first] += 1.0;
            i
        })
        .collect();
    for (v, n) in to.verts[first..].iter_mut().zip(count) {
        (v.p, v.n, v.color) = (v.p * (1.0 / n), v.n.unit(), v.color * (1.0 / n));
    }
    to.tris.extend(tris.as_chunks::<3>().0.iter().map(|t| [new[t[0] as usize], new[t[1] as usize], new[t[2] as usize]]).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ears_grow_out_of_the_head() {
        let mut m = Model::read(crate::GLB).unwrap();
        let ears = ["Ear.L", "Ear.R"].map(|n| m.joint(n) as u8);
        let few = m.mesh.verts.len();
        for _ in 0..2 {
            let ear: Vec<V3> = m.mesh.verts.iter().filter(|v| ears.contains(&v.joints[0])).map(|v| v.p).collect();
            let far = |p: &V3| v3((p.x - HEAD.0.x) / HEAD.1.x, (p.y - HEAD.0.y) / HEAD.1.y, (p.z - HEAD.0.z) / HEAD.1.z).len();
            let low = ear.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            assert!(ear.iter().filter(|p| p.y < low + 0.03).all(|p| far(p) < 1.0), "a corner hangs in the air");
            assert!(ear.iter().any(|p| p.y > 1.8));
            m.mesh = Model::fine(crate::GLB).unwrap();
        }
        assert!(m.mesh.verts.len() > few * 3 / 2);
    }
    #[test]
    fn a_small_picture_needs_fewer_points() {
        let m = Model::read(crate::GLB).unwrap();
        for body in [&m.mesh, &crate::mochi::mesh(&m, &m.mesh)] {
            let (small, large) = (body.fit(27.0), body.fit(400.0));
            assert!(small.tris.len() * 3 < body.tris.len() * 2 && small.verts.len() < large.verts.len());
            for x in [&small, &large] {
                assert!(x.tris.iter().flatten().all(|i| (*i as usize) < x.verts.len()));
                assert!(x.verts.iter().all(|v| v.p.len().is_finite() && (v.n.len() - 1.0).abs() < 0.01));
            }
            // It is as big as before.
            let high = |x: &Mesh| x.verts.iter().map(|v| v.p.y).fold(f32::MIN, f32::max);
            assert!((high(&small) - high(body)).abs() < 0.06);
        }
    }
}
