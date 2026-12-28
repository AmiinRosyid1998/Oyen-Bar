//! A contact sheet of every clip: `cargo run --release -p smooth-pet --example sheet out.png [unit]`
use smooth_pet::draw::{Canvas, View};
use smooth_pet::model::Model;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let unit: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(39.0);
    let t = std::time::Instant::now();
    let m = Model::read(smooth_pet::GLB).expect("the model");
    println!("read in {:?}: {} points, {} triangles, {} clips", t.elapsed(), m.mesh.verts.len(), m.mesh.tris.len(), m.clips.len());
    let (w, h) = ((unit * 3.4) as usize, (unit * 2.7) as usize);
    let (cols, rows) = (10, m.clips.len().div_ceil(5));
    let mut out = vec![[70u8, 84, 96]; w * h * cols * rows];
    let mut c = Canvas::default();
    let t = std::time::Instant::now();
    for (i, clip) in m.clips.iter().enumerate() {
        for (j, part) in [0.5, 0.95].into_iter().enumerate() {
            let v = View { unit, w, h, foot: (w as f32 / 2.0, h as f32 - unit * 0.35), yaw: 55.0, roll: 0.0, shadow: Some(0.0), fine: 2, settle: true, closed: 0.0 };
            c.draw(&m, &m.mesh, &clip.pose(part), &v);
            put(&mut out, w * cols, (i % 5 * 2 + j) * w, i / 5 * h, &c);
        }
        print!("{} ", clip.name);
        if i % 5 == 4 {
            println!();
        }
    }
    println!("\n{:?} a picture", t.elapsed() / (m.clips.len() * 2) as u32);
    std::fs::write(&a[1], png(w * cols, h * rows, &out)).unwrap();
}

pub fn put(out: &mut [[u8; 3]], stride: usize, x0: usize, y0: usize, c: &Canvas) {
    for y in 0..c.h {
        for x in 0..c.w {
            let p = &c.px[(y * c.w + x) * 4..][..4];
            let o = &mut out[(y0 + y) * stride + x0 + x];
            let over = |b: u8, u: u8| (b as u32 + u as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
            *o = [over(p[2], o[0]), over(p[1], o[1]), over(p[0], o[2])];
        }
    }
}

/// Without compression, so nothing else is needed.
pub fn png(w: usize, h: usize, px: &[[u8; 3]]) -> Vec<u8> {
    let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }));
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let body = [kind, d].concat();
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    };
    chunk(b"IHDR", &[&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes()[..], &[8, 2, 0, 0, 0]].concat());
    let mut raw = vec![];
    for r in px.chunks(w) {
        raw.push(0);
        raw.extend(r.iter().flatten());
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    z.extend((b << 16 | a).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
