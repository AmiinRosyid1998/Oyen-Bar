//! A meal and a game, some moments of each: `--example toys out.png`
#[path = "sheet.rs"]
#[allow(dead_code)]
mod sheet;
use smooth_pet::brain::{Brain, Friend, Habits, Ledge, World, TALL};
use smooth_pet::draw::{Canvas, View};
use smooth_pet::model::Model;
use smooth_pet::toys::{zed, Bowl, Picture, Toys};

const W: usize = 420;
const H: usize = 115;

fn main() {
    let m = Model::read(smooth_pet::GLB).expect("the model");
    let coat = smooth_pet::mochi::mesh(&m, &m.mesh);
    let mut out = vec![[70u8, 84, 96]; W * 4 * H * 6];
    let y = 95.0;
    let mut w = World { ledges: vec![Ledge { id: 1, l: 10.0, r: 270.0, y }, Ledge { id: 2, l: 282.0, r: 410.0, y }], w: W as f32, hour: 13.0, ..World::default() };
    let mut cats = [Brain::new(&m, Habits::default(), 5), Brain::new(&m, Habits { size: 65.0, temper: 0.65, ..Habits::default() }, 6)];
    let mut toys = Toys::new(std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(4));
    let mut c = Canvas::default();
    let dt = 1.0 / 30.0;
    for i in 0..30 * 120 {
        let t = i as f32 * dt;
        if i == 90 {
            toys.feed(&w, 140.0, 72.0, 2);
        }
        if i == 30 * 55 {
            toys.throw(140.0, y, 72.0);
        }
        for i in 0..2 {
            let o = &cats[1 - i];
            w.friend = Some(Friend { x: o.x, on: o.on(), asleep: o.asleep() });
            w.toy = toys.ball.map(|b| (b.x, b.y));
            cats[i].step(&m, &w, dt);
        }
        let [a, b] = &mut cats;
        toys.step(&mut [a, b], &w, true, 0.0, dt);
        let k = (0..24).find(|k| i == if *k < 12 { 90 + 30 + k * 75 } else { 30 * 55 + 20 + (k - 12) * 42 });
        let Some(k) = k else { continue };
        let (x0, y0) = (k % 4 * W, k / 4 * H);
        let mut put = |p: &[u8], pw: usize, ph: usize, x: f32, y: f32, alpha: f32| {
            for v in 0..ph {
                for u in 0..pw {
                    let (px, py) = (u as f32 + x, v as f32 + y);
                    if px < 0.0 || py < 0.0 || px as usize >= W || py as usize >= H {
                        continue;
                    }
                    let p = &p[(v * pw + u) * 4..][..4];
                    let o = &mut out[(y0 + py as usize) * W * 4 + x0 + px as usize];
                    let over = |b: u8, u: u8| (b as f32 * alpha + u as f32 * (1.0 - p[3] as f32 / 255.0 * alpha)).min(255.0) as u8;
                    *o = [over(p[2], o[0]), over(p[1], o[1]), over(p[0], o[2])];
                }
            }
        };
        if let Some(b) = &toys.bowl {
            let Picture { w, h, px } = b.picture(b.size, false);
            put(&px, w, h, b.x - w as f32 / 2.0, b.y + b.size * Bowl::UNDER - h as f32, b.alpha);
        }
        for i in [1, 0] {
            let look = cats[i].look(&m, &w);
            let unit = cats[i].habits.size / TALL;
            let (cw, ch) = ((unit * 3.5) as usize, (unit * 2.75) as usize);
            let foot = (cw as f32 / 2.0, ch as f32 - unit * 0.34);
            let v = View { unit, w: cw, h: ch, foot, yaw: look.yaw, roll: look.roll, shadow: look.high, fine: 2, settle: look.settle, closed: look.closed };
            c.draw(&m, if i == 1 { &coat } else { &m.mesh }, &look.pose, &v);
            put(&c.px, cw, ch, look.x - foot.0, look.y - foot.1, look.alpha);
        }
        if let Some(b) = &toys.bowl {
            let Picture { w, h, px } = b.picture(b.size, true);
            put(&px, w, h, b.x - w as f32 / 2.0, b.y + b.size * Bowl::UNDER - h as f32, b.alpha);
        }
        if let Some(b) = &toys.ball {
            let Picture { w, h, px } = b.picture(b.r);
            put(&px, w, h, b.x - w as f32 / 2.0, b.y - h as f32 / 2.0, b.alpha);
        }
        if k == 0 {
            for (n, s) in [9.0f32, 12.0, 15.0].into_iter().enumerate() {
                let p = zed(s);
                put(&p.px, p.w, p.h, 300.0 + n as f32 * 14.0, 40.0 - n as f32 * 13.0, 1.0);
            }
        }
        println!("{k} {t:.1}: {} {}", cats[0].doing(&m), cats[1].doing(&m));
    }
    std::fs::write(std::env::args().nth(1).unwrap(), sheet::png(W * 4, H * 6, &out)).unwrap();
}
