//! Mochi: the body of Oyen in a calico coat, with green eyes and a pink bow. The skeleton and the clips
//! are shared, so a second cat costs little more than its points.
use crate::math::*;
use crate::model::{Mesh, Model, Vert};

const WHITE: V3 = v3(0.90, 0.83, 0.73);
const ORANGE: V3 = v3(0.84, 0.27, 0.05);
const DARK: V3 = v3(0.050, 0.028, 0.022);
const EYE: V3 = v3(0.13, 0.44, 0.22);
const PINK: V3 = v3(0.90, 0.13, 0.32);

/// Patches: where, how big, and which colour. Later ones lie over earlier ones.
const PATCHES: [(V3, f32, V3); 9] = [
    (v3(0.42, 1.52, 0.58), 0.40, ORANGE),
    (v3(-0.42, 1.52, 0.58), 0.40, DARK),
    (v3(0.34, 0.92, -0.42), 0.40, ORANGE),
    (v3(-0.36, 0.88, -0.05), 0.33, ORANGE),
    (v3(0.36, 0.84, 0.12), 0.27, DARK),
    (v3(-0.30, 0.94, -0.58), 0.34, DARK),
    (v3(0.0, 0.85, -0.92), 0.30, ORANGE),
    (v3(-0.42, 0.45, -0.62), 0.22, ORANGE),
    (v3(0.2, 1.45, -1.38), 0.36, DARK),
];

fn coat(p: V3) -> V3 {
    // Uneven edges, as if they had grown.
    let wave = ((p.x * 11.0).sin() + (p.y * 13.0 + 1.0).sin() + (p.z * 9.0 + 2.0).sin()) * 0.022;
    PATCHES.iter().fold(WHITE, |c, (at, r, color)| c.lerp(*color, smooth(((r + wave) - (p - *at).len()) / 0.05 + 0.5)))
}

/// `body`: that of the model, or a finer one.
pub fn mesh(m: &Model, body: &Mesh) -> Mesh {
    let verts = body
        .verts
        .iter()
        .map(|v| {
            // The iris is the only part of an eye that is neither nearly black nor nearly white.
            let iris = v.eye && (0.1..0.8).contains(&v.color.x);
            let color = if v.coat {
                coat(v.p)
            } else if iris {
                EYE
            } else if v.color.x > 0.9 && (0.4..0.6).contains(&v.color.z) {
                v3(0.95, 0.86, 0.76)
            } else {
                v.color
            };
            Vert { color, ..*v }
        })
        .collect();
    let mut out = Mesh { verts, tris: body.tris.clone() };
    let head = m.joint("Head") as u8;
    // On top of the head beside an ear, where it can be seen from both sides.
    let at = v3(0.13, 1.73, 0.74);
    ball(&mut out, head, at + v3(0.155, 0.045, 0.0), v3(0.155, 0.115, 0.075), 22.0);
    ball(&mut out, head, at + v3(-0.155, 0.045, 0.0), v3(0.155, 0.115, 0.075), -22.0);
    ball(&mut out, head, at + v3(0.0, 0.0, 0.03), v3(0.062, 0.062, 0.075), 0.0);
    out
}

fn ball(to: &mut Mesh, joint: u8, at: V3, size: V3, lean: f32) {
    const ROUND: u32 = 14;
    const HIGH: u32 = 8;
    let r = Quat::around(v3(0.0, 0.0, 1.0), lean);
    let first = to.verts.len() as u32;
    for j in 0..=HIGH {
        let (s, c) = (std::f32::consts::PI * j as f32 / HIGH as f32).sin_cos();
        for i in 0..ROUND {
            let (a, b) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
            let n = v3(s * b, c, s * a);
            to.verts.push(Vert {
                p: at + r.turn(n.times(size)),
                n: r.turn(v3(n.x / size.x, n.y / size.y, n.z / size.z).unit()),
                color: PINK,
                shine: 0.3,
                eye: false,
                coat: false,
                joints: [joint, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
            });
        }
    }
    for j in 0..HIGH {
        for i in 0..ROUND {
            let (a, b) = (first + j * ROUND + i, first + j * ROUND + (i + 1) % ROUND);
            to.tris.extend([[a, b, a + ROUND], [b, b + ROUND, a + ROUND]]);
        }
    }
}
