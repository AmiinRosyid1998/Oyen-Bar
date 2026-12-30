//! Pictures of the postures the program makes itself: `--example moments out.png [unit]`
#[path = "sheet.rs"]
#[allow(dead_code)]
mod sheet;
use smooth_pet::draw::{Canvas, View};
use smooth_pet::model::Model;
use smooth_pet::rig::{Rig, Want};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let unit: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(80.0);
    let mut m = Model::read(smooth_pet::GLB).expect("the model");
    if unit > 150.0 {
        m.mesh = Model::fine(smooth_pet::GLB).expect("the model");
    }
    let mesh = if a.get(3).is_some() { smooth_pet::mochi::mesh(&m, &m.mesh) } else { smooth_pet::model::Mesh { verts: m.mesh.verts.clone(), tris: m.mesh.tris.clone() } }.fit(unit);
    let (w, h) = ((unit * 3.4) as usize, (unit * 2.7) as usize);
    let (cols, rows) = (6, 5);
    let mut out = vec![[70u8, 84, 96]; w * h * cols * rows];
    let mut c = Canvas::default();
    let mut dice = || 0.5;
    for i in 0..cols * rows {
        let mut r = Rig::new(&m);
        let (clip, want, yaw, t): (&str, Want, f32, u32) = match (i / cols, i % cols) {
            (0, k) => ("Walk", Want { walking: true, step: 0.04 + k as f32 * 0.0036, ..Want::default() }, 66.0, 30),
            (1, k) => ("Run", Want { walking: true, running: true, step: 0.08 + k as f32 * 0.0074, ..Want::default() }, 66.0, 30),
            (2, k) => (
                ["Idle", "LickPaw", "Groom", "ScratchEar", "Yawn", "Purr"][k],
                Want { sit: true, closed: if k == 5 { 0.8 } else { 0.0 }, ..Want::default() },
                [46.0, 46.0, 46.0, 46.0, 38.0, 20.0][k],
                [60, 48, 54, 50, 52, 60][k],
            ),
            (4, k) => ("Idle", Want { sit: true, wave: true, ..Want::default() }, [8.0, 8.0, 8.0, 8.0, -8.0, -8.0][k], 60 + 4 * k as u32),
            (_, k) => (
                "Sleep",
                Want { curl: k != 4, closed: if k == 4 { 0.0 } else { 1.0 }, look: if k == 4 { (40.0, -20.0) } else { (0.0, 0.0) }, ..Want::default() },
                [50.0, 66.0, 30.0, -50.0, 46.0, 50.0][k],
                [60, 60, 60, 60, 60, 15][k],
            ),
        };
        for n in 0..t {
            r.step(&m, &want, 1.0 / 30.0, &mut dice);
            if n == 0 || n == t.saturating_sub(18) && !matches!(clip, "Sleep") {
                r.play(&m, if clip == "Sleep" && !want.curl { "Idle" } else { clip }, matches!(clip, "Walk" | "Run" | "Sleep" | "Idle" | "Purr"), 1.0, 0.1);
            }
        }
        let v = View { unit, w, h, foot: (w as f32 / 2.0, h as f32 - unit * 0.35), yaw, roll: 0.0, shadow: Some(0.0), fine: 2, settle: true, closed: r.lids() };
        c.draw(&m, &mesh, &r.pose(&m, &want), &v);
        sheet::put(&mut out, w * cols, i % cols * w, i / cols * h, &c);
    }
    std::fs::write(&a[1], sheet::png(w * cols, h * rows, &out)).unwrap();
}
