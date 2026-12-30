//! How long one picture of the cat takes: `cargo run --release -p smooth-pet --example speed [size]`
use smooth_pet::draw::{Canvas, View};
use smooth_pet::model::Model;
use smooth_pet::rig::{Rig, Want};
use std::time::Instant;

fn main() {
    let size: f32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(72.0);
    let mut m = Model::read(smooth_pet::GLB).expect("the model");
    if size > 200.0 {
        m.mesh = Model::fine(smooth_pet::GLB).expect("the model");
    }
    let want = Want { sit: true, ..Want::default() };
    let mut r = Rig::new(&m);
    let unit = size / 1.9;
    let (w, h) = ((unit * 3.5).ceil(), (unit * 2.75).ceil());
    let mut c = Canvas::default();
    let mesh = if std::env::args().nth(2).is_some() { m.mesh.fit(1e4) } else { m.mesh.fit(unit) };
    println!("{} points, {} triangles, {w}x{h}", mesh.verts.len(), mesh.tris.len());
    for fine in [1, 2, 3] {
        let v = View { unit, w: w as usize, h: h as usize, foot: (w / 2.0, h - unit * 0.34), yaw: 60.0, roll: 0.0, shadow: Some(0.0), fine, settle: true, closed: 0.0 };
        // The best of many: the others were interrupted.
        let (mut pose, mut draw) = (f64::MAX, f64::MAX);
        for _ in 0..1000 {
            let t = Instant::now();
            r.step(&m, &want, 1.0 / 30.0, &mut || 0.5);
            let p = r.pose(&m, &want);
            pose = pose.min(t.elapsed().as_secs_f64());
            let t = Instant::now();
            c.draw(&m, &mesh, &p, &v);
            draw = draw.min(t.elapsed().as_secs_f64());
        }
        println!("fine {fine}: pose {:.3} ms, draw {:.3} ms", pose * 1000.0, draw * 1000.0);
    }
}
