//! A ball of wool and a bowl of food: how they move, how they look, and what the cats do about them.
use crate::brain::{beside, roll, Brain, Ledge, Step, World};
use crate::math::*;
use crate::sound::Sound;

/// A small picture, premultiplied BGRA.
#[derive(Default)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Ask for the colour of every place, a few times in each pixel. Colours are 0–255, the last number covers.
fn paint(w: usize, h: usize, f: impl Fn(f32, f32) -> Option<[f32; 4]>) -> Picture {
    const N: usize = 3;
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for i in 0..N * N {
                let at = |p: usize, k: usize| p as f32 + (k as f32 + 0.5) / N as f32;
                if let Some([r, g, b, a]) = f(at(x, i % N), at(y, i / N)) {
                    sum = [sum[0] + b * a, sum[1] + g * a, sum[2] + r * a, sum[3] + 255.0 * a];
                }
            }
            px.extend(sum.map(|s| (s / (N * N) as f32).round().clamp(0.0, 255.0) as u8));
        }
    }
    Picture { w, h, px }
}

/// How long the cats care for a ball the user has touched, and for one they have found themselves.
const FUN: (f32, f32) = (55.0, 24.0);
const HEAVY: f32 = 1500.0;
const FAST: f32 = 1300.0;

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    /// Radians it has rolled.
    pub spin: f32,
    pub held: bool,
    pub alpha: f32,
    /// How high it is over the ground, for the shadow.
    pub high: f32,
    fun: f32,
}

impl Ball {
    /// Something moves, and wants to be drawn often.
    pub fn moving(&self) -> bool {
        self.held || self.vx != 0.0 || self.high > 0.5 || self.alpha < 1.0
    }
    fn step(&mut self, w: &World, dt: f32) {
        let over = self.fun <= 0.0 || w.ledges.is_empty();
        self.fun = if self.held { FUN.0 } else { self.fun - dt };
        self.alpha = (self.alpha + if over && self.fun < -3.0 { -dt / 0.7 } else { dt / 0.15 }).clamp(0.0, 1.0);
        if self.held {
            self.high = 99.0;
            return;
        }
        let Some(l) = under(w, self.x) else { return };
        let off = if self.x < l.l { l.l - self.x } else { (l.r - self.x).min(0.0) };
        // Between two islands it dips a little, and rolls on to the nearer one. It flies over them.
        if off.abs() > 2.0 && self.high < self.r {
            self.vx += off.signum() * 900.0 * dt;
        }
        self.vy += HEAVY * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.x < self.r || self.x > w.w - self.r {
            self.x = self.x.clamp(self.r, (w.w - self.r).max(self.r));
            self.vx *= -0.6;
        }
        let floor = l.y - self.r + (off.abs() * 0.3).min(self.r * 0.5);
        if self.y >= floor {
            self.y = floor;
            if self.vy > 150.0 {
                self.vy *= -0.52;
                self.vx *= 0.93;
            } else {
                self.vy = 0.0;
                self.vx *= (-0.85 * dt).exp();
                if self.vx.abs() < 7.0 && off.abs() <= 2.0 {
                    self.vx = 0.0;
                }
            }
        }
        self.high = (floor - self.y).max(0.0);
        self.spin += self.vx * dt / self.r;
    }

    /// `r` in pixels. The middle of the ball is in the middle of the picture.
    pub fn picture(&self, r: f32) -> Picture {
        let n = (r * 2.0).ceil() as usize + 8;
        let c = n as f32 / 2.0;
        let (s, k) = self.spin.sin_cos();
        let light = v3(-0.45, 0.70, 0.55).unit();
        let near = (1.0 - self.high / (r * 3.0)).clamp(0.0, 1.0);
        // Strands lie across each other, a bundle for every direction.
        let bundles = [v3(0.9, 0.3, 0.3), v3(-0.35, 0.85, 0.4), v3(0.2, -0.5, 0.85), v3(-0.7, -0.5, 0.5)].map(V3::unit);
        paint(n, n, |x, y| {
            let (x, y) = ((x - c) / r, (c - y) / r);
            let d = x * x + y * y;
            if d > 1.0 {
                let (sx, sy) = (x / 0.95, (y + 1.0) / 0.16);
                let q = 1.0 - sx * sx - sy * sy;
                return (q > 0.0 && near > 0.0).then_some([0.0, 0.0, 0.0, q * 0.6 * near]);
            }
            let p = v3(x, y, (1.0 - d).sqrt());
            // It rolls to the right with the clock.
            let q = v3(p.x * k - p.y * s, p.x * s + p.y * k, p.z);
            let of = bundles.iter().max_by(|a, b| a.dot(q).abs().total_cmp(&b.dot(q).abs())).unwrap();
            let side = of.cross(v3(0.31, 0.62, 0.72)).unit();
            let strand = (q.dot(side) * 17.0).sin() * 0.5 + 0.5;
            let l = (0.52 + 0.62 * p.dot(light).max(0.0)) * (0.66 + 0.40 * strand);
            Some([250.0 * l, 104.0 * l + 18.0, 158.0 * l + 14.0, 1.0].map(|c: f32| c.min(255.0)))
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bowl {
    pub x: f32,
    pub y: f32,
    /// How wide.
    pub size: f32,
    /// 0–1.
    pub food: f32,
    pub alpha: f32,
    age: f32,
    /// Seconds since everybody had enough.
    done: f32,
    /// The first keeps the second away from it for a while.
    greedy: bool,
}
impl Bowl {
    /// `w` in pixels. It stands on the bottom edge of the picture, less a sixth of its width.
    /// `front`: only the wall and the lip on the near side, which hide the chin of whoever eats from it. The whole
    /// bowl goes behind the cats.
    pub fn picture(&self, w: f32, front: bool) -> Picture {
        let (pw, ph) = (w.ceil() as usize + 4, (w * 0.62).ceil() as usize + 2);
        let (cx, foot) = (pw as f32 / 2.0, ph as f32 - w * Self::UNDER);
        let half = w / 2.0;
        let food = self.food;
        paint(pw, ph, |x, y| {
            let (u, v) = ((x - cx) / half, (foot - y) / half);
            const RIM: f32 = 0.56;
            let inside = |ru: f32, rv: f32, at: f32| (u / ru).powi(2) + ((v - at) / rv).powi(2) < 1.0;
            // A heap of biscuits.
            let heap = food > 0.0 && v > RIM - 0.08 && inside(0.78, 0.12 + 0.30 * food, RIM - 0.06);
            if front && (v > RIM || inside(0.84, 0.13, RIM)) {
                return None;
            }
            if heap {
                let (a, b) = ((u * 7.0 + (v * 5.0).floor()).fract().abs() - 0.5, (v * 9.0).fract() - 0.5);
                let l = 1.12 - (a * a + b * b) * 1.5;
                return Some([176.0 * l, 104.0 * l, 48.0 * l, 1.0]);
            }
            if inside(1.0, 0.20, RIM) {
                return Some(if inside(0.84, 0.13, RIM) { [40.0, 92.0, 116.0, 1.0] } else { [150.0, 222.0, 240.0, 1.0] });
            }
            let wide = 0.76 + 0.24 * (v / RIM);
            let bottom = -0.10 * (1.0 - (u / wide).powi(2)).max(0.0).sqrt();
            if v < RIM && v > bottom && u.abs() < wide {
                // A paw on the front.
                let dot = |a: f32, b: f32, r: f32| (u - a).hypot(v - b) < r;
                if dot(0.0, 0.12, 0.105) || dot(-0.13, 0.25, 0.05) || dot(0.0, 0.29, 0.055) || dot(0.13, 0.25, 0.05) {
                    return Some([250.0, 252.0, 255.0, 1.0]);
                }
                let l = 1.05 - 0.42 * (u + 0.35).powi(2);
                return Some([78.0 * l, 180.0 * l, 212.0 * l, 1.0]);
            }
            let q = 1.0 - (u / 1.08).powi(2) - ((v + 0.05) / 0.24).powi(2);
            (q > 0.0 && !front).then_some([0.0, 0.0, 0.0, q * 0.6])
        })
    }
    /// What of its width is below its foot in the picture.
    pub const UNDER: f32 = 0.16;
}

/// The letter that rises from one that sleeps, `n` pixels high.
pub fn zed(n: f32) -> Picture {
    let side = (n * 1.3).ceil() as usize + 2;
    let line = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
    };
    let m = side as f32 / 2.0;
    paint(side, side, |x, y| {
        let p = ((x - m) / n, (y - m) / n);
        let (a, b, c, d) = ((-0.27, -0.33), (0.27, -0.33), (-0.27, 0.33), (0.27, 0.33));
        let far = line(p, a, b).min(line(p, b, c)).min(line(p, c, d));
        // White, with a dark edge for bright windows behind it.
        (far < 0.19).then_some(if far < 0.095 { [255.0, 255.0, 255.0, 1.0] } else { [36.0, 44.0, 74.0, 0.85] })
    })
}

/// The red dot of a laser pointer.
#[derive(Clone, Copy, Debug)]
pub struct Laser {
    pub x: f32,
    pub y: f32,
    /// It is on this screen.
    pub seen: bool,
    left: f32,
    still: f32,
}
impl Laser {
    /// How long it stays on, and how long without a move.
    const LASTS: (f32, f32) = (90.0, 12.0);
    /// `r` in pixels: how far its light reaches.
    pub fn picture(r: f32) -> Picture {
        let n = (r * 2.0).ceil() as usize + 2;
        let c = n as f32 / 2.0;
        paint(n, n, |x, y| {
            let d = (x - c).hypot(y - c) / r;
            let glow = (1.0 - d).max(0.0).powi(2) * 0.75;
            let white = (1.0 - d / 0.30).clamp(0.0, 1.0);
            (d < 1.0).then_some([255.0, 24.0 + 215.0 * white, 40.0 + 200.0 * white, if d < 0.36 { 1.0 } else { glow }])
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    None,
    Ball {
        hit: bool,
    },
    Laser,
    Eat,
    /// Offended, with its back to the bowl.
    Sulk,
}

/// They hit the ball to one another.
#[derive(Clone, Copy, Debug)]
struct Rally {
    /// Who has the ball, or is about to get it.
    turn: usize,
    left: usize,
    /// Where the other one waits for the first pass.
    spot: (Ledge, f32),
    passes: u32,
    /// Seconds since the last one.
    since: f32,
}

/// Something worth saying a word about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Full(usize),
    Sulks(usize),
}

pub struct Toys {
    pub ball: Option<Ball>,
    pub bowl: Option<Bowl>,
    pub laser: Option<Laser>,
    task: [Task; 2],
    /// What each has had of this bowl, 0–1.
    got: [f32; 2],
    pause: [f32; 2],
    /// The user has just called them to it, which is worth getting up for.
    called: [bool; 2],
    dice: u64,
    own: f32,
    rally: Option<Rally>,
    /// Seconds until they think of passing it.
    alone: f32,
    /// Seconds since the last meal.
    pub hunger: f32,
    news: Vec<News>,
}

fn under(w: &World, x: f32) -> Option<Ledge> {
    let far = |l: &Ledge| (l.l - x).max(x - l.r).max(0.0);
    w.ledges.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied()
}

/// The island a bowl at `x` is on.
fn stands(w: &World, x: f32) -> Option<Ledge> {
    under(w, x).filter(|l| x > l.l - 4.0 && x < l.r + 4.0)
}

impl Toys {
    pub fn new(seed: u64) -> Toys {
        Toys {
            ball: None,
            bowl: None,
            laser: None,
            task: [Task::None; 2],
            got: [0.0; 2],
            pause: [0.0; 2],
            called: [false; 2],
            dice: seed | 1,
            own: 240.0,
            rally: None,
            alone: 6.0,
            hunger: 0.0,
            news: vec![],
        }
    }
    pub fn busy(&self) -> bool {
        self.ball.is_some() || self.bowl.is_some() || self.laser.is_some()
    }
    /// They pass the ball to one another.
    pub fn rallying(&self) -> bool {
        self.rally.is_some()
    }
    pub fn news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Switch the laser on. It takes the place of the ball.
    pub fn shine(&mut self, x: f32, y: f32) {
        self.ball = None;
        self.laser = Some(Laser { x, y, seen: true, left: Laser::LASTS.0, still: 0.0 });
        self.called = [true; 2];
        self.pause = [0.2, 0.5];
    }
    /// Put everything away: there is something more important.
    pub fn clear(&mut self, cats: &mut [&mut Brain]) {
        (self.ball, self.bowl, self.laser) = (None, None, None);
        for (t, c) in self.task.iter_mut().zip(cats).filter(|(t, _)| **t != Task::None) {
            c.script([]);
            c.in_scene = false;
            *t = Task::None;
        }
    }
    /// What there is to look at.
    pub fn seen(&self) -> Option<(f32, f32)> {
        self.laser.filter(|l| l.seen).map(|l| (l.x, l.y)).or(self.ball.map(|b| (b.x, b.y)))
    }

    /// Throw a ball in from here.
    pub fn throw(&mut self, x: f32, y: f32, size: f32) {
        self.laser = None;
        let side = if roll(&mut self.dice) < 0.5 { -1.0 } else { 1.0 };
        let vx = side * (180.0 + 260.0 * roll(&mut self.dice));
        self.ball = Some(Ball { x, y: y - size * 1.5, vx, vy: -260.0, r: size * 0.17, spin: 0.0, held: false, alpha: 0.0, high: size, fun: FUN.0 });
        self.called = [true; 2];
        self.pause = [0.35, 0.6];
        (self.rally, self.alone) = (None, 5.0 + 6.0 * roll(&mut self.dice));
    }
    pub fn hold(&mut self, x: f32, y: f32) {
        if let Some(b) = &mut self.ball {
            (b.held, b.x, b.y, b.vx, b.vy) = (true, x, y, 0.0, 0.0);
        }
    }
    /// Let go of it at this speed.
    pub fn release(&mut self, vx: f32, vy: f32) {
        if let Some(b) = &mut self.ball {
            (b.held, b.fun) = (false, FUN.0);
            (b.vx, b.vy) = (vx.clamp(-FAST, FAST), vy.clamp(-FAST, FAST));
            self.called = [true; 2];
        }
    }
    /// Put a full bowl down near `x`, with room for a cat on both sides if there is any. One that is there already is
    /// filled again where it stands: somebody may have its head in it.
    pub fn feed(&mut self, w: &World, x: f32, size: f32, cats: usize) -> bool {
        self.laser = None;
        if let Some(b) = self.bowl.as_mut().filter(|b| stands(w, b.x).is_some()) {
            (b.food, b.age, b.done, b.greedy) = (1.0, 0.0, 0.0, false);
            (self.got, self.called) = ([0.0; 2], [true; 2]);
            return true;
        }
        let gap = |l: &Ledge| (l.l - x).max(x - l.r).max(0.0);
        let wide = |l: &&Ledge| l.r - l.l > size * 2.5;
        let Some(l) = w.ledges.iter().filter(wide).min_by(|a, b| gap(a).total_cmp(&gap(b))).copied().or_else(|| under(w, x)) else { return false };
        let room = (size * 1.2).min((l.r - l.l) / 2.0);
        let greedy = cats > 1 && roll(&mut self.dice) < 0.3;
        self.bowl = Some(Bowl { x: x.clamp(l.l + room, l.r - room), y: l.y, size: size * 0.56, food: 1.0, alpha: 0.0, age: 0.0, done: 0.0, greedy });
        (self.got, self.called, self.pause) = ([0.0; 2], [true; 2], [0.2, 0.5]);
        true
    }

    /// Call after the cats have moved. `alone`: nothing else keeps them together. `often`: 0 for no ball of their own.
    pub fn step(&mut self, cats: &mut [&mut Brain], w: &World, alone: bool, often: f32, dt: f32) {
        self.hunger += dt;
        self.pause.iter_mut().for_each(|p| *p -= dt);
        for (i, _) in cats.iter().enumerate().take(2).filter(|(_, c)| !c.in_scene) {
            // Finished, or something else has hold of it.
            match self.task[i] {
                Task::Ball { .. } => self.pause[i] = 0.3 + 1.2 * roll(&mut self.dice),
                Task::Laser => self.pause[i] = 0.1 + 0.4 * roll(&mut self.dice),
                _ => {}
            }
            self.task[i] = Task::None;
        }
        self.follow(w, dt);
        if let Some(mut b) = self.ball {
            b.step(w, dt);
            self.ball = (b.alpha > 0.0 || b.fun > 0.0).then_some(b);
        } else if self.bowl.is_none() && self.laser.is_none() && alone && w.idle < 60.0 {
            self.own -= dt * often;
            if self.own <= 0.0 && often > 0.0 && cats.iter().any(|c| c.free()) {
                self.own = 420.0 + 480.0 * roll(&mut self.dice);
                let c = cats.iter().find(|c| c.free()).unwrap();
                let (x, y, s) = (c.x, c.y, c.habits.size);
                self.throw(x, y, s);
                self.called = [false; 2];
                self.ball.as_mut().unwrap().fun = FUN.1;
            }
        }
        self.serve(cats, w, dt);
        // With something to do here they do not think of anything else.
        let game = self.bowl.is_none() && self.ball.is_some_and(|b| !b.held && b.fun > 0.0);
        let light = self.laser.filter(|l| l.seen && self.bowl.is_none());
        let game = game || light.is_some();
        let place = self.bowl.filter(|b| b.done <= 3.5).map(|b| b.x).or(light.map(|l| l.x)).or(self.ball.map(|b| b.x)).and_then(|x| under(w, x));
        for (i, c) in cats.iter_mut().enumerate().take(2) {
            let can = c.habits.may_jump || place.is_some_and(|l| c.on() == Some(l.id));
            c.hurry = if light.is_some() { 1.8 } else { 1.0 };
            c.wanted = can && (game || self.bowl.is_some_and(|b| b.done <= 0.0) && self.got[i] < 1.0);
        }
        // Nobody eats from a bowl that is gone, or somewhere else.
        let bowl = self.bowl.filter(|b| b.done <= 3.5 && stands(w, b.x).is_some());
        for (t, c) in self.task.iter_mut().zip(cats.iter_mut()).filter(|(t, _)| matches!(t, Task::Eat | Task::Sulk)) {
            let far = |b: Bowl| c.eating() && (c.x - b.x).abs() > c.habits.size * 1.2;
            if bowl.is_none_or(far) {
                c.script([]);
                c.in_scene = false;
                *t = Task::None;
            }
        }
        self.hunt(cats, w);
        if self.bowl.is_none() && self.ball.is_some_and(|b| !b.held && b.fun > 0.0) {
            self.alone -= dt;
            if !self.passes(cats, w, dt) {
                self.play(cats, w);
            }
        } else {
            self.rally = None;
            // There is nothing to run after any more.
            for (t, c) in self.task.iter_mut().zip(cats.iter_mut()).filter(|(t, _)| matches!(t, Task::Ball { .. })) {
                c.script([]);
                c.in_scene = false;
                *t = Task::None;
            }
        }
    }

    /// The dot is where the pointer is, until it is put away or forgotten.
    fn follow(&mut self, w: &World, dt: f32) {
        let Some(mut l) = self.laser else { return };
        let to = w.cursor;
        l.still = if to.is_none_or(|c| (c.0 - l.x).hypot(c.1 - l.y) < 1.0) { l.still + dt } else { 0.0 };
        l.left -= dt;
        l.seen = to.is_some();
        (l.x, l.y) = to.unwrap_or((l.x, l.y));
        self.laser = Some(l).filter(|l| l.left > 0.0 && l.still < Laser::LASTS.1);
    }
    fn hunt(&mut self, cats: &mut [&mut Brain], w: &World) {
        let light = self.laser.filter(|l| l.seen && self.bowl.is_none());
        let Some((d, l)) = light.and_then(|d| Some((d, under(w, d.x)?))) else {
            for (t, c) in self.task.iter_mut().zip(cats.iter_mut()).filter(|(t, _)| **t == Task::Laser) {
                // Where did it go?
                c.script([Step::Do("LookAround", false)]);
                c.in_scene = false;
                *t = Task::None;
            }
            return;
        };
        let n = cats.len().min(2);
        // Each has a side of its own, so they do not stand in one another.
        let left = if n > 1 && cats[0].x > cats[1].x { 1 } else { 0 };
        for i in 0..n {
            let c = &mut *cats[i];
            let s = c.habits.size;
            let side = match n {
                1 => (c.x - d.x).signum(),
                _ if i == left => -1.0,
                _ => 1.0,
            };
            let mid = if n > 1 { beside(&[l], d.x, s, s * 0.6) } else { d.x };
            let x = l.keep(mid + side * s * 0.6, s);
            let here = c.on() == Some(l.id);
            match self.task[i] {
                Task::Laser if c.waits() => {
                    let to = if c.x < d.x { 1.0 } else { -1.0 };
                    if !here {
                        c.script([]);
                        c.in_scene = false;
                    } else if (c.x - x).abs() > s * 0.35 {
                        c.script([Step::Go(x, true, "Run"), Step::Wait]);
                    } else if l.y - d.y < s * 1.25 {
                        // Got it! Or not.
                        let clip = if roll(&mut self.dice) < 0.7 { "PawSwipe" } else { "Play" };
                        c.script([Step::Turn(to), Step::Do(clip, false), Step::Wait]);
                        c.say(Sound::Chirp, false);
                    } else {
                        // Too high for a paw. Jump for it, and look at it for a while in between.
                        let high = (l.y - d.y) / s;
                        if roll(&mut self.dice) < if high < 7.0 { 0.72 } else { 0.4 } {
                            let up = (high - 0.9).clamp(0.6, 2.0) * (0.75 + 0.3 * roll(&mut self.dice));
                            c.script([Step::Turn(to), Step::Hop(up * s), Step::Wait]);
                            c.say(Sound::Chirp, false);
                        } else {
                            let secs = 0.4 + 0.7 * roll(&mut self.dice);
                            c.script([Step::Turn(to), Step::Keep("TailWag", true, secs), Step::Wait]);
                        }
                    }
                }
                Task::Laser if here => c.aim(x),
                Task::None if self.pause[i] <= 0.0 && (here || c.habits.may_jump) && (c.free() || self.called[i] && c.can_come()) => {
                    self.called[i] = false;
                    self.task[i] = Task::Laser;
                    c.script([]);
                    c.run_to(w, l, x);
                    c.then([Step::Wait]);
                }
                _ => {}
            }
        }
    }

    fn serve(&mut self, cats: &mut [&mut Brain], w: &World, dt: f32) {
        let Some(mut b) = self.bowl else { return };
        let n = cats.len().min(2);
        let ledge = stands(w, b.x);
        b.age += dt;
        let full = self.got[..n].iter().all(|g| *g >= 1.0);
        b.done += if full || b.age > 150.0 || ledge.is_none() { dt } else { 0.0 };
        b.alpha = (b.alpha + if b.done > 3.5 { -dt / 0.6 } else { dt / 0.25 }).clamp(0.0, 1.0);
        let Some(l) = ledge.filter(|_| b.done <= 3.5) else {
            self.bowl = (b.alpha > 0.0).then_some(b);
            return;
        };
        b.y = ease(b.y, l.y, 18.0, dt);
        // Without room on both sides they eat one after the other.
        let tight = n > 1 && l.r - l.l < cats[0].habits.size * 2.3;
        let left_first = n < 2 || cats[0].x <= cats[1].x;
        for i in 0..n {
            let c = &mut *cats[i];
            let s = c.habits.size;
            if self.task[i] == Task::Eat && c.eating() {
                self.got[i] = (self.got[i] + dt / 7.5).min(1.0);
                self.hunger = 0.0;
                if self.got[i] >= 1.0 {
                    c.script([Step::Do("LickPaw", true), Step::Do("HappyReaction", false), Step::Keep("TailWag", false, 1.5)]);
                    c.say(Sound::Happy, true);
                    self.task[i] = Task::None;
                    self.news.push(News::Full(i));
                }
                continue;
            }
            let can = c.on() == Some(l.id) || c.habits.may_jump;
            if self.task[i] != Task::None || self.got[i] >= 1.0 || self.pause[i] > 0.0 || !can || !(self.called[i] && c.can_come() || c.ready() && !c.asleep()) {
                continue;
            }
            let side = if n > 1 && (i == 0) == left_first || n == 1 && c.x <= b.x { -1.0 } else { 1.0 };
            let waits = i == 1 && self.got[0] < 0.96 && (b.greedy || tight);
            self.called[i] = false;
            c.script([]);
            if waits {
                let from = l.keep(b.x + side * s * 1.75, s);
                c.run_to(w, l, from);
                c.then([Step::Turn(-side), Step::Do("CuriousReaction", false), Step::Turn(side), Step::Keep("Idle", true, 3.5)]);
                self.task[i] = Task::Sulk;
                if b.greedy {
                    b.greedy = false;
                    // The rest of the wait is spent on the paws.
                    c.then([Step::Do("Groom", true)]);
                    self.news.push(News::Sulks(i));
                }
            } else {
                c.run_to(w, l, b.x + side * s * REACH);
                c.then([Step::Turn(-side), Step::Eat(30.0)]);
                self.task[i] = Task::Eat;
            }
        }
        b.food = 1.0 - self.got[..n].iter().sum::<f32>() / n.max(1) as f32;
        self.bowl = Some(b);
    }

    /// Now and then they hit it to one another instead of both running after it. `false`: they do not.
    fn passes(&mut self, cats: &mut [&mut Brain], w: &World, dt: f32) -> bool {
        let Some(mut b) = self.ball.filter(|_| cats.len() > 1) else { return false };
        let both = self.task[..2].iter().all(|t| matches!(t, Task::Ball { .. }));
        if self.rally.is_none() {
            // It has to lie still, and both have to be on their feet.
            if self.alone > 0.0 || !both || b.fun < 6.0 || b.vx.abs() > 60.0 || b.high > 1.0 || !cats[..2].iter().all(|c| c.can_come()) {
                return false;
            }
            self.alone = 2.0;
            let Some(l) = under(w, b.x) else { return false };
            let turn = if (cats[1].x - b.x).abs() < (cats[0].x - b.x).abs() { 1 } else { 0 };
            let other = 1 - turn;
            let s = cats[0].habits.size.max(cats[1].habits.size);
            let far = s * (2.3 + 1.2 * roll(&mut self.dice));
            // Where the other one is already, or else where there is room.
            let first = if cats[other].x < b.x { -1.0 } else { 1.0 };
            let spot = [first, -first].into_iter().find_map(|d| {
                let to = under(w, b.x + d * far)?;
                let x = to.keep(b.x + d * far, s);
                let own = l.keep(b.x - d * s * 0.62, s);
                let ok = (x - b.x) * d > s * 1.5 && (to.y - l.y).abs() < 4.0 && (b.x - own) * d > s * 0.35;
                let can = |c: &Brain, id| c.habits.may_jump || c.on() == Some(id);
                (ok && can(cats[other], to.id) && can(cats[turn], l.id)).then_some((to, x))
            });
            let Some(spot) = spot else { return false };
            let left = if spot.1 < b.x { other } else { turn };
            self.rally = Some(Rally { turn, left, spot, passes: 4 + (roll(&mut self.dice) * 5.0) as u32, since: 0.0 });
            let own = b.x - (spot.1 - b.x).signum() * s * 0.62;
            for (i, to, x) in [(turn, l, own), (other, spot.0, spot.1)] {
                self.task[i] = Task::Ball { hit: false };
                cats[i].script([]);
                cats[i].run_to(w, to, x);
                cats[i].then([Step::Wait]);
            }
        }
        let Some(mut r) = self.rally else { return false };
        r.since += dt;
        // One was taken away, or the ball went where nobody gets it.
        if !both || r.since > 9.0 {
            (self.rally, self.alone) = (None, 8.0 + 8.0 * roll(&mut self.dice));
            return false;
        }
        let other = 1 - r.turn;
        let s = cats[r.turn].habits.size;
        // To where it is going to be hit.
        let to = if r.turn == r.left { 1.0 } else { -1.0 };
        let gap = (b.x - cats[r.turn].x) * to;
        let there = (cats[other].x - r.spot.1).abs() < s * 0.35 && cats[other].waits();
        // It has come: a paw stops it.
        let has = gap > -s * 0.1 && gap < s * 0.95 && b.high < s * 0.9;
        if has && b.vx * to < 0.0 {
            b.vx *= (-16.0 * dt).exp();
        }
        let c = &mut *cats[r.turn];
        if let Some(part) = c.swipe() {
            if part > 0.4 && self.task[r.turn] == (Task::Ball { hit: false }) {
                self.task[r.turn] = Task::Ball { hit: true };
                if has {
                    // High or low, and now and then too far.
                    let up = s * (0.15 + 0.95 * roll(&mut self.dice));
                    let time = 2.0 * (2.0 * up / HEAVY).sqrt();
                    let wild = roll(&mut self.dice) < 0.09;
                    let far = (r.spot.1 - to * s * 0.5 - b.x) * if wild { 2.2 } else { 1.0 };
                    (b.vx, b.vy) = ((far / time).clamp(-FAST, FAST), -(2.0 * up * HEAVY).sqrt());
                    c.say(Sound::Chirp, false);
                    r.passes -= 1;
                    if r.passes == 0 || wild {
                        (self.rally, self.alone) = (None, 10.0 + 10.0 * roll(&mut self.dice));
                        self.ball = Some(b);
                        if !wild {
                            for c in cats.iter_mut().take(2) {
                                c.script([Step::Do("HappyReaction", false)]);
                            }
                        }
                        return true;
                    }
                    let l = under(w, c.x).unwrap_or(r.spot.0);
                    r = Rally { turn: other, spot: (l, c.x), since: 0.0, ..r };
                }
            }
        } else if c.waits() {
            let comes = b.vx * to < -40.0 && gap > 0.0;
            if has && there && b.vx.abs() < 160.0 {
                self.task[r.turn] = Task::Ball { hit: false };
                c.script([Step::Do("PawSwipe", false), Step::Wait]);
            } else if !has && !comes && b.vx.abs() < 60.0 {
                if let Some(l) = under(w, b.x).filter(|l| c.habits.may_jump || c.on() == Some(l.id)) {
                    c.script([]);
                    c.run_to(w, l, b.x - to * s * 0.62);
                    c.then([Step::Turn(to), Step::Wait]);
                }
            } else if c.facing() != to {
                c.script([Step::Turn(to), Step::Wait]);
            }
        }
        // The other one looks at it, and is ready.
        let c = &mut *cats[1 - r.turn];
        if c.waits() {
            let to = if b.x < c.x { -1.0 } else { 1.0 };
            if (c.x - r.spot.1).abs() > s * 0.3 {
                r.spot.1 = c.x;
            }
            if c.facing() != to {
                c.script([Step::Turn(to), Step::Wait]);
            }
        }
        self.rally = Some(r);
        self.ball = Some(b);
        true
    }

    fn play(&mut self, cats: &mut [&mut Brain], w: &World) {
        let Some(mut b) = self.ball.filter(|b| !b.held && b.fun > 0.0) else { return };
        let Some(l) = under(w, b.x) else { return };
        let n = cats.len().min(2);
        let gap = |c: &Brain| (c.x - b.x).abs();
        let first = if n > 1 && gap(cats[1]) < gap(cats[0]) { 1 } else { 0 };
        let same_side = n > 1 && (cats[0].x < b.x) == (cats[1].x < b.x);
        for i in 0..n {
            let c = &mut *cats[i];
            let s = c.habits.size;
            let side = if c.x < b.x { -1.0 } else { 1.0 };
            // Only one at a time on a side; the other one stays a cat's length behind it.
            let second = same_side && i != first;
            let x = b.x + side * s * if second { 1.9 } else { 0.62 };
            let here = c.on() == Some(l.id);
            match self.task[i] {
                Task::Ball { hit } => {
                    if let Some(part) = c.swipe() {
                        if !hit && part > 0.4 {
                            self.task[i] = Task::Ball { hit: true };
                            if here && (c.x - b.x).abs() < s * 1.1 && b.high < s * 0.6 {
                                b.vx = -side * (170.0 + 300.0 * roll(&mut self.dice));
                                b.vy = -(60.0 + 260.0 * roll(&mut self.dice));
                                c.say(Sound::Chirp, false);
                            }
                        }
                    } else if c.waits() {
                        if second || !here {
                            c.script([Step::Turn(-side), Step::Keep("Idle", false, 0.8)]);
                        } else if (c.x - b.x).abs() < s * 1.0 && b.vx.abs() < 160.0 {
                            c.script([Step::Turn(-side), Step::Do("PawSwipe", false)]);
                        } else {
                            c.script([Step::Go(x, true, "Run"), Step::Wait]);
                        }
                    } else if here {
                        c.aim(x);
                    }
                }
                Task::None if self.pause[i] <= 0.0 && (here || c.habits.may_jump) && (c.free() || self.called[i] && c.can_come()) => {
                    self.called[i] = false;
                    self.task[i] = Task::Ball { hit: false };
                    c.script([]);
                    // Whoever is to hit it has to be on the same island.
                    let to = under(w, x).filter(|_| c.habits.may_jump && second).unwrap_or(l);
                    c.run_to(w, to, x);
                    c.then([Step::Wait]);
                }
                _ => {}
            }
        }
        self.ball = Some(b);
    }
}
/// How far from the middle of the bowl one stands to eat, in heights of a cat.
const REACH: f32 = 0.60;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::Habits;
    use crate::duet::Duet;
    use crate::model::Model;

    fn row() -> World {
        let l = |id, l, r| Ledge { id, l, r, y: 1000.0 };
        World { ledges: vec![l(1, 200.0, 310.0), l(2, 325.0, 480.0), l(3, 490.0, 730.0), l(4, 745.0, 1130.0), l(5, 1140.0, 1500.0)], w: 1920.0, hour: 13.0, ..World::default() }
    }
    fn two(m: &Model) -> (Brain, Brain) {
        (Brain::new(m, Habits::default(), 5), Brain::new(m, Habits { size: 65.0, temper: 0.65, ..Habits::default() }, 6))
    }
    const DT: f32 = 1.0 / 30.0;
    fn pass(m: &Model, t: &mut Toys, a: &mut Brain, b: &mut Brain, w: &World) {
        a.step(m, w, DT);
        b.step(m, w, DT);
        t.step(&mut [a, b], w, true, 0.0, DT);
    }

    #[test]
    fn a_thrown_ball_comes_to_rest_on_an_island() {
        let w = row();
        for (x, vx, vy) in [(600.0, 0.0, 0.0), (250.0, -1300.0, -900.0), (1400.0, 1300.0, -1300.0), (5.0, 0.0, 0.0), (900.0, 700.0, 300.0)] {
            let mut t = Toys::new(3);
            t.throw(x, 800.0, 72.0);
            t.hold(x, 700.0);
            t.release(vx, vy);
            for _ in 0..30 * 20 {
                t.step(&mut [], &w, true, 0.0, DT);
                let b = t.ball.unwrap();
                assert!((0.0..=w.w).contains(&b.x) && b.y < 1001.0, "{b:?}");
            }
            let b = t.ball.unwrap();
            assert!(!b.moving() && w.ledges.iter().any(|l| b.x > l.l - 3.0 && b.x < l.r + 3.0), "{b:?}");
            for _ in 0..30 * 60 {
                t.step(&mut [], &w, true, 0.0, DT);
            }
            assert!(t.ball.is_none(), "it stays for ever");
        }
    }

    #[test]
    fn cats_play_with_the_ball_until_it_is_gone() {
        let (m, w) = (Model::read(crate::GLB).unwrap(), row());
        for seed in 1..6 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.throw(600.0, 1000.0, 72.0);
            let (mut hits, mut was) = (0, false);
            for _ in 0..30 * 70 {
                pass(&m, &mut t, &mut a, &mut b, &w);
                let hit = t.task.contains(&Task::Ball { hit: true });
                hits += (hit && !was) as u32;
                was = hit;
            }
            assert!(hits >= 4, "only {hits} hits");
            assert!(t.ball.is_none());
            assert!(!a.in_scene && !b.in_scene, "they still wait for it");
        }
    }

    #[test]
    fn now_and_then_they_pass_it_to_one_another() {
        let (m, w) = (Model::read(crate::GLB).unwrap(), row());
        let mut seen = vec![];
        for seed in 1..9 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.throw(200.0 + 100.0 * seed as f32, 1000.0, 72.0);
            let (mut passes, mut was) = (0, None);
            for _ in 0..30 * 75 {
                pass(&m, &mut t, &mut a, &mut b, &w);
                let turn = t.rally.map(|r| r.turn);
                passes += (turn.is_some() && was.is_some() && turn != was) as u32;
                was = turn;
            }
            assert!(t.ball.is_none() && t.rally.is_none() && !a.in_scene && !b.in_scene);
            seen.push(passes);
        }
        assert!(seen.iter().filter(|n| **n >= 3).count() >= 6, "passes in a game: {seen:?}");
    }

    #[test]
    fn they_jump_for_a_laser_that_is_too_high() {
        let (m, mut w) = (Model::read(crate::GLB).unwrap(), row());
        for (seed, up) in [(1, 150.0), (2, 260.0), (3, 420.0)] {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.shine(900.0, 1000.0 - up);
            let (mut hops, mut was, mut top) = ([0; 2], [false; 2], 1000.0f32);
            for i in 0..30 * 25 {
                w.cursor = Some((900.0 + (i % 5) as f32, 1000.0 - up));
                w.toy = t.seen();
                pass(&m, &mut t, &mut a, &mut b, &w);
                for (n, c) in [&a, &b].into_iter().enumerate() {
                    hops[n] += (c.grabs() && !was[n]) as u32;
                    was[n] = c.grabs();
                    if c.grabs() {
                        top = top.min(c.y);
                        assert!((c.x - 900.0).abs() < 110.0 && c.y <= 1001.0);
                    }
                }
            }
            assert!(hops.iter().all(|n| *n >= 4) && top < 960.0, "{up}: {hops:?}, up to {top}");
            (w.cursor, w.toy) = (None, None);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            assert!(!a.in_scene && !b.in_scene && !a.grabs() && !b.grabs());
        }
    }

    #[test]
    fn they_run_after_the_laser_and_forget_it_when_it_is_off() {
        let (m, mut w) = (Model::read(crate::GLB).unwrap(), row());
        for seed in 1..6 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.shine(600.0, 900.0);
            let mut near = [0; 2];
            for i in 0..30 * 60 {
                // From end to end and back, staying for a while.
                let at = [400.0, 1300.0, 950.0, 260.0][i / 240 % 4];
                w.cursor = Some((at + (i % 7) as f32, 940.0));
                w.toy = t.seen();
                pass(&m, &mut t, &mut a, &mut b, &w);
                for (n, c) in near.iter_mut().zip([&a, &b]) {
                    *n += ((c.x - at).abs() < 110.0) as u32;
                }
            }
            assert!(near.iter().all(|n| *n > 500), "{seed}: only near it for {near:?} pictures");
            // The hand rests, and it goes out.
            for _ in 0..30 * 16 {
                w.toy = t.seen();
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            assert!(t.laser.is_none() && !t.task.contains(&Task::Laser) && !a.in_scene && !b.in_scene);
            w.cursor = None;
            w.toy = None;
        }
    }

    #[test]
    fn two_sit_side_by_side_even_at_the_edge() {
        let w = row();
        let on = |x: f32| w.ledges.iter().position(|l| x >= l.l && x <= l.r);
        for x in [-50.0, 0.0, 210.0, 317.0, 485.0, 900.0, 1500.0, 1900.0] {
            let at = beside(&w.ledges, x, 72.0, 47.0);
            assert!(on(at - 47.0).is_some() && on(at - 47.0) == on(at + 47.0), "{x}: {at}");
        }
        assert_eq!(beside(&w.ledges, 900.0, 72.0, 47.0), 900.0);
        assert_eq!(beside(&[], 9.0, 72.0, 47.0), 9.0);
    }

    #[test]
    fn both_wave_when_they_are_told_to() {
        let (m, mut w) = (Model::read(crate::GLB).unwrap(), row());
        w.cursor = Some((900.0, 960.0));
        w.cpu = 1.0;
        for _ in 0..3 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(2);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            // In the middle of a game.
            t.throw(500.0, 1000.0, 72.0);
            for _ in 0..60 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.clear(&mut [&mut a, &mut b]);
            a.beckon(&w, 850.0);
            b.beckon(&w, 950.0);
            for i in 0.. {
                pass(&m, &mut t, &mut a, &mut b, &w);
                if a.arrived() && b.arrived() {
                    break;
                }
                assert!(i < 30 * 14, "they are not there yet");
                assert!(a.waving() && b.waving(), "something else came between");
            }
            assert!((a.x - 850.0).abs() < 5.0 && (b.x - 950.0).abs() < 5.0);
            // They begin and end together.
            a.call_out();
            b.call_out();
            for i in 0..30 * 30 {
                pass(&m, &mut t, &mut a, &mut b, &w);
                assert!(a.waving() == b.waving() && (a.waving() || i > 30 * 20));
            }
            assert!(!a.waving() && !b.waving());
        }
    }

    #[test]
    fn both_get_their_food_wherever_it_stands() {
        let (m, mut w) = (Model::read(crate::GLB).unwrap(), row());
        for seed in 1..12 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            if seed == 11 {
                w.ledges.truncate(2);
            }
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.hunger = 9999.0;
            assert!(t.feed(&w, 150.0 * seed as f32, 72.0, 2));
            let mut news = vec![];
            for _ in 0..30 * 100 {
                pass(&m, &mut t, &mut a, &mut b, &w);
                news.extend(t.news());
            }
            assert!(news.contains(&News::Full(0)) && news.contains(&News::Full(1)), "{seed}: {news:?}");
            assert!(t.bowl.is_none() && t.hunger < 100.0);
        }
    }

    #[test]
    fn more_food_goes_into_the_same_bowl_and_nobody_eats_from_none() {
        let m = Model::read(crate::GLB).unwrap();
        for seed in 1..8 {
            let mut w = row();
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            t.feed(&w, 600.0, 72.0, 2);
            let x = t.bowl.unwrap().x;
            let mut run = |t: &mut Toys, w: &World, secs: u32, until: bool| {
                for _ in 0..30 * secs {
                    pass(&m, t, &mut a, &mut b, w);
                    for c in [&a, &b].into_iter().filter(|c| c.eating()) {
                        let near = t.bowl.is_some_and(|b| (b.x - c.x).abs() < 90.0);
                        assert!(near, "{seed}: it eats at {} from {:?}", c.x, t.bowl);
                    }
                    if until && (a.eating() || b.eating()) {
                        return true;
                    }
                }
                false
            };
            assert!(run(&mut t, &w, 40, true));
            run(&mut t, &w, 3, false);
            t.feed(&w, 1400.0, 72.0, 2);
            assert!(t.bowl.unwrap().x == x && t.bowl.unwrap().food == 1.0);
            run(&mut t, &w, 90, false);
            assert!(t.news().iter().filter(|n| matches!(n, News::Full(_))).count() >= 2 && t.bowl.is_none());
            // The island goes away in the middle of a meal.
            t.feed(&w, 600.0, 72.0, 2);
            assert!(run(&mut t, &w, 40, true));
            w.ledges.remove(2);
            run(&mut t, &w, 20, false);
            // And the food is switched off in another.
            t.feed(&w, 1300.0, 72.0, 2);
            assert!(run(&mut t, &w, 60, true));
            t.bowl = None;
            pass(&m, &mut t, &mut a, &mut b, &w);
            assert!(!a.eating() && !b.eating());
        }
    }

    #[test]
    fn a_hand_that_passes_by_does_not_keep_them_from_their_food() {
        let m = Model::read(crate::GLB).unwrap();
        let mut late = vec![];
        for seed in 1..25 {
            let mut w = row();
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..30 * (3 + seed as usize) {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            // Whatever they are at, they come.
            a.greet(&w, 1300.0);
            t.feed(&w, 600.0, 72.0, 2);
            let x = t.bowl.unwrap().x;
            let mut full = 0;
            let took = (0..30 * 120).find(|i| {
                w.cursor = Some((x + 60.0 * (*i as f32 * 0.21).sin(), 960.0));
                pass(&m, &mut t, &mut a, &mut b, &w);
                full += t.news().iter().filter(|n| matches!(n, News::Full(_))).count();
                full == 2
            });
            late.push(took.map_or(999, |i| i / 30));
        }
        assert!(late.iter().all(|s| *s < 45), "seconds until both are full: {late:?}");
    }

    #[test]
    fn one_on_a_journey_turns_round_for_food() {
        let (m, w) = (Model::read(crate::GLB).unwrap(), row());
        for seed in 1..10 {
            let (mut a, mut b) = two(&m);
            let mut t = Toys::new(seed);
            for _ in 0..90 {
                pass(&m, &mut t, &mut a, &mut b, &w);
            }
            // Off to the other end of the bar.
            a.script([]);
            a.go_to(&w, w.ledges[4], 1400.0);
            a.go_to(&w, w.ledges[0], 250.0);
            a.in_scene = false;
            t.feed(&w, a.x, 72.0, 1);
            let took = (0..30 * 200).position(|_| {
                pass(&m, &mut t, &mut a, &mut b, &w);
                a.eating()
            });
            assert!(took.is_some_and(|i| i < 30 * 20), "{seed}: {:?} s", took.map(|i| i / 30));
        }
    }

    #[test]
    fn being_called_ends_a_scene_and_wakes_a_sleeper() {
        let (m, mut w) = (Model::read(crate::GLB).unwrap(), row());
        let (mut a, mut b) = two(&m);
        let (mut t, mut d) = (Toys::new(1), Duet::new(4));
        for _ in 0..30 * 300 {
            pass(&m, &mut t, &mut a, &mut b, &w);
            d.step(&mut a, &mut b, &w, 3.0, DT);
            if d.scene().is_some() {
                break;
            }
        }
        assert!(d.scene().is_some());
        d.interrupt(&mut a, &mut b);
        assert!(!a.in_scene && !b.in_scene);
        w.idle = 500.0;
        assert!((0..30 * 60).any(|_| {
            pass(&m, &mut t, &mut a, &mut b, &w);
            a.asleep() && b.asleep()
        }));
        w.idle = 0.0;
        t.feed(&w, 600.0, 72.0, 2);
        assert!((0..30 * 60).any(|_| {
            pass(&m, &mut t, &mut a, &mut b, &w);
            a.eating() || b.eating()
        }));
    }
}
