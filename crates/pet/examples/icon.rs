//! Oyen's face for the icon, as raw BGRA with premultiplied colours: `--example icon out.bgra [size]`
use smooth_pet::draw::{Canvas, View};
use smooth_pet::model::Model;
use smooth_pet::rig::{Rig, Want};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1024);
    let m = Model::read(smooth_pet::GLB).expect("the model");
    let want = Want { sit: true, ..Want::default() };
    let mut r = Rig::new(&m);
    for _ in 0..60 {
        r.step(&m, &want, 1.0 / 30.0, &mut || 0.5);
    }
    let s = size as f32;
    let v = View { unit: s * 0.36, w: size, h: size, foot: (s * 0.5, s * 0.95), yaw: 14.0, roll: 0.0, shadow: None, fine: 3, settle: true, closed: 0.0 };
    let mut c = Canvas::default();
    c.draw(&m, &m.mesh, &r.pose(&m, &want), &v);
    std::fs::write(&a[1], &c.px[..size * size * 4]).unwrap();
}
