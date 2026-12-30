//! What Oyen and Mochi do with each other, one row for each scene: `--example together out.png`
#[path = "sheet.rs"]
#[allow(dead_code)]
mod sheet;
use smooth_pet::brain::{Brain, Friend, Habits, Ledge, World, TALL};
use smooth_pet::draw::{Canvas, View};
use smooth_pet::duet::{Duet, Scene};
use smooth_pet::model::Model;

const W: usize = 420;
const H: usize = 105;

fn main() {
    let m = Model::read(smooth_pet::GLB).expect("the model");
    let coat = smooth_pet::mochi::mesh(&m, &m.mesh);
    let scenes = [Scene::Greet, Scene::Wash, Scene::Sit, Scene::Nap, Scene::Chase, Scene::Tiff];
    let mut out = vec![[70u8, 84, 96]; W * 4 * H * scenes.len()];
    let ledge = |id, l, r| Ledge { id, l, r, y: 90.0 };
    let mut w = World { ledges: vec![ledge(1, 10.0, 260.0), ledge(2, 270.0, 410.0)], w: W as f32, hour: 13.0, ..World::default() };
    let mut cats = [Brain::new(&m, Habits::default(), 5), Brain::new(&m, Habits { size: 65.0, temper: 0.65, ..Habits::default() }, 6)];
    let mut duet = Duet::new(11);
    let (mut c, mut shown, mut secs) = (Canvas::default(), [0usize; 6], 0.0f32);
    let mut was = None;
    let dt = 1.0 / 30.0;
    for _ in 0..30 * 7200 {
        for i in 0..2 {
            let o = &cats[1 - i];
            w.friend = Some(Friend { x: o.x, on: o.on(), asleep: o.asleep() });
            cats[i].step(&m, &w, dt);
        }
        let [a, b] = &mut cats;
        duet.step(a, b, &w, 2.0, dt);
        secs = if duet.scene() == was { secs + dt } else { 0.0 };
        was = duet.scene();
        let Some(row) = was.and_then(|s| scenes.iter().position(|x| *x == s)) else { continue };
        let k = shown[row];
        if k < 4 && secs > [5.0, 7.0, 9.0, 11.5][k] {
            shown[row] += 1;
            for i in [1, 0] {
                let look = cats[i].look(&m, &w);
                let unit = cats[i].habits.size / TALL;
                let (cw, ch) = ((unit * 3.5) as usize, (unit * 2.75) as usize);
                let foot = (cw as f32 / 2.0, ch as f32 - unit * 0.34);
                let v = View { unit, w: cw, h: ch, foot, yaw: look.yaw, roll: look.roll, shadow: look.high, fine: 2, settle: look.settle, closed: look.closed };
                c.draw(&m, if i == 1 { &coat } else { &m.mesh }, &look.pose, &v);
                let (x0, y0) = (look.x - foot.0, look.y - foot.1);
                for y in 0..ch {
                    for x in 0..cw {
                        let (px, py) = (x as f32 + x0, y as f32 + y0);
                        if px < 0.0 || py < 0.0 || px as usize >= W || py as usize >= H {
                            continue;
                        }
                        let p = &c.px[(y * cw + x) * 4..][..4];
                        let o = &mut out[(row * H + py as usize) * W * 4 + k * W + px as usize];
                        let over = |b: u8, u: u8| (b as u32 + u as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
                        *o = [over(p[2], o[0]), over(p[1], o[1]), over(p[0], o[2])];
                    }
                }
            }
        }
    }
    println!("{shown:?} of {scenes:?}");
    std::fs::write(std::env::args().nth(1).unwrap(), sheet::png(W * 4, H * scenes.len(), &out)).unwrap();
}
