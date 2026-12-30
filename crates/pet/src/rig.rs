//! What the body does: clips of the model that fade into each other, and on top of them what the clips
//! cannot know – feet that stay where they were put down, a head that follows something, a real cat's way
//! of sitting and of sleeping.
use crate::math::*;
use crate::model::{Model, Pose};

const X: V3 = v3(1.0, 0.0, 0.0);
const Y: V3 = v3(0.0, 1.0, 0.0);
const Z: V3 = v3(0.0, 0.0, 1.0);

struct Leg {
    upper: usize,
    paw: usize,
    front: bool,
    /// When in a step it is put down, walking and running.
    walk: f32,
    run: f32,
}

/// The way a body goes in one step, in units of the model: how long a foot stays down, and for which part of the step.
const WALK: (f32, f32) = (0.40, 0.62);
const RUN: (f32, f32) = (0.56, 0.42);

/// The leg that waves.
const WAVES: usize = 1;

pub struct Rig {
    head: usize,
    eyes: [usize; 2],
    ears: [usize; 2],
    tail: Vec<usize>,
    root: usize,
    body: usize,
    legs: [Leg; 4],
    blink: Pose,
    ear: usize,
    flick: usize,

    clip: usize,
    part: f32,
    looped: bool,
    rate: f32,
    /// The pose before this clip, and how much of it is left.
    from: Pose,
    fade: f32,
    fade_secs: f32,
    /// 0–1, on their way to where they are wanted.
    pub sit: f32,
    pub curl: f32,
    pub closed: f32,
    pub gait: f32,
    pub run: f32,
    eat: f32,
    chew: f32,
    wave: f32,
    waved: f32,
    grab: f32,
    phase: f32,
    held: [f32; 4],
    look: (f32, f32),
    /// Small things that happen by themselves: how long until the next, and how far one has come.
    next: [f32; 3],
    going: [f32; 3],
    breath: f32,
    /// Degrees each ear is bent back, outwards and to the left, and how fast that changes.
    bent: [[(f32, f32); 3]; 2],
    /// How the head was turned in the clip.
    nod: Quat,
}

/// What is wanted of it in this moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Want {
    pub sit: bool,
    pub curl: bool,
    /// The head is in a bowl.
    pub eat: bool,
    /// A paw goes up and says hello.
    pub wave: bool,
    /// Both front paws reach for something above.
    pub grab: bool,
    /// Units of the model it moves forward now.
    pub step: f32,
    pub walking: bool,
    pub running: bool,
    /// Head: degrees to its left, and down.
    pub look: (f32, f32),
    pub closed: f32,
    /// Degrees the nose points up.
    pub climb: f32,
}

impl Rig {
    pub fn new(m: &Model) -> Rig {
        let j = |n: &str| m.joint(n);
        let leg = |n: &str, walk, run| Leg { upper: j(&format!("{n}.Upper")), paw: j(&format!("{n}.Paw")), front: n.starts_with('F'), walk, run };
        let idle = m.clip("Idle").unwrap_or(0);
        Rig {
            head: j("Head"),
            eyes: [j("Eye.L"), j("Eye.R")],
            ears: [j("Ear.L"), j("Ear.R")],
            tail: (0..5).map(|i| j(&format!("Tail.{i:02}"))).collect(),
            root: j("Root"),
            body: j("Body"),
            legs: [leg("Back.L", 0.0, 0.0), leg("Front.L", 0.25, 0.5), leg("Back.R", 0.5, 0.12), leg("Front.R", 0.75, 0.62)],
            blink: m.clip("Blink").map_or(m.rest.clone(), |c| m.clips[c].pose(0.5)),
            ear: m.clip("EarTwitch").unwrap_or(idle),
            flick: m.clip("TailFlick").unwrap_or(idle),
            clip: idle,
            part: 0.0,
            looped: true,
            rate: 1.0,
            from: m.rest.clone(),
            fade: 0.0,
            fade_secs: 0.2,
            sit: 0.0,
            curl: 0.0,
            closed: 0.0,
            gait: 0.0,
            run: 0.0,
            eat: 0.0,
            chew: 0.0,
            wave: 0.0,
            waved: 0.0,
            grab: 0.0,
            phase: 0.0,
            held: [0.0; 4],
            look: (0.0, 0.0),
            next: [2.0, 4.0, 6.0],
            going: [1.0; 3],
            breath: 0.0,
            bent: [[(0.0, 0.0); 3]; 2],
            nod: m.rest[j("Head")].r,
        }
    }

    /// Go over to a clip. The same one, if it goes round, just goes on.
    pub fn play(&mut self, m: &Model, name: &str, looped: bool, rate: f32, fade: f32) {
        let Some(c) = m.clip(name) else { return };
        if c == self.clip && looped && self.looped {
            self.rate = rate;
            return;
        }
        self.from = self.base(m);
        (self.fade, self.fade_secs) = (1.0, fade.max(0.01));
        (self.clip, self.part, self.looped, self.rate) = (c, 0.0, looped, rate);
    }
    pub fn playing<'m>(&self, m: &'m Model) -> &'m str {
        &m.clips[self.clip].name
    }
    pub fn part(&self) -> f32 {
        self.part
    }
    pub fn set_part(&mut self, p: f32) {
        self.part = p.clamp(0.0, 1.0);
    }
    /// It has come to its end.
    pub fn over(&self) -> bool {
        !self.looped && self.part >= 1.0
    }

    fn base(&self, m: &Model) -> Pose {
        let mut p = m.clips[self.clip].pose(self.part);
        if self.fade > 0.0 {
            let k = smooth(self.fade);
            p.iter_mut().zip(&self.from).for_each(|(p, f)| *p = p.lerp(f, k));
        }
        p
    }

    /// Turn a joint about an axis of the model, whatever its own axes are.
    fn turn(m: &Model, p: &mut Pose, j: usize, axis: V3, degrees: f32) {
        let r = m.joints[j].turned;
        p[j].r = p[j].r * (r.back() * Quat::around(axis, degrees) * r);
    }

    /// Bend a leg so that its foot is at a place.
    fn reach(&self, m: &Model, p: &mut Pose, n: usize, foot: V3, k: f32) {
        if k <= 0.001 {
            return;
        }
        let leg = &self.legs[n];
        let (hip0, knee0) = (m.joints[leg.upper].at, m.joints[leg.paw].at);
        let sole0 = v3(knee0.x, 0.0, knee0.z + 0.10);
        let (a, b) = ((knee0 - hip0).len(), (sole0 - knee0).len());
        let w = m.world(p);
        let hip = w[leg.upper].0.t;
        let to = foot - hip;
        let d = to.len().clamp((a - b).abs() + 0.02, a + b - 0.002);
        let dir = to.unit();
        let along = (a * a - b * b + d * d) / (2.0 * d);
        let out = (a * a - along * along).max(0.0).sqrt();
        // A cat's elbow points back, and its knee to the front.
        let bend = if leg.front { -Z } else { Z };
        let bend = (bend - dir * bend.dot(dir)).unit();
        let knee = hip + dir * along + bend * out;
        let end = hip + dir * d;
        let upper = Quat::between(knee0 - hip0, knee - hip) * m.joints[leg.upper].turned;
        let paw = Quat::between(sole0 - knee0, end - knee) * m.joints[leg.paw].turned;
        let above = m.joints[leg.upper].parent.map_or(Quat::NONE, |q| w[q].1);
        p[leg.upper].r = p[leg.upper].r.lerp(above.back() * upper, k);
        p[leg.paw].r = p[leg.paw].r.lerp(upper.back() * paw, k);
    }

    /// How far it gets with one round of steps, in units of the model.
    pub fn stride(run: f32) -> f32 {
        WALK.0 / WALK.1 * (1.0 - run) + RUN.0 / RUN.1 * run
    }
    /// Where a foot is, and how high, in a part of the step.
    pub fn foot(at: f32, run: f32) -> (f32, f32) {
        let (len, down) = (WALK.0 * (1.0 - run) + RUN.0 * run, WALK.1 * (1.0 - run) + RUN.1 * run);
        let at = at.rem_euclid(1.0);
        if at < down {
            (len * (0.5 - at / down), 0.0)
        } else {
            let q = (at - down) / (1.0 - down);
            (len * (smooth(q) - 0.5), (q * std::f32::consts::PI).sin() * (0.10 + 0.08 * run))
        }
    }

    /// Let time pass. `dice` gives numbers from 0 to 1.
    pub fn step(&mut self, m: &Model, w: &Want, dt: f32, dice: &mut impl FnMut() -> f32) {
        let secs = m.clips[self.clip].secs.max(0.05);
        self.part += dt * self.rate / secs;
        self.part = if self.looped { self.part.rem_euclid(1.0) } else { self.part.min(1.0) };
        self.fade = (self.fade - dt / self.fade_secs).max(0.0);
        let to = |v: &mut f32, on: bool, secs: f32| *v = (*v + if on { dt / secs } else { -dt / secs }).clamp(0.0, 1.0);
        to(&mut self.sit, w.sit, 0.55);
        to(&mut self.curl, w.curl, 1.0);
        to(&mut self.eat, w.eat, 0.45);
        self.chew = (self.chew + dt * 2.6).rem_euclid(1.0);
        to(&mut self.wave, w.wave, 0.4);
        to(&mut self.grab, w.grab, 0.16);
        self.waved = (self.waved + dt * 1.5).rem_euclid(1.0);
        to(&mut self.gait, w.walking, 0.18);
        to(&mut self.run, w.running, 0.25);
        self.closed = ease(self.closed, w.closed, 7.0, dt);
        self.look = (ease(self.look.0, w.look.0, 7.0, dt), ease(self.look.1, w.look.1, 7.0, dt));
        self.phase = (self.phase + w.step / Self::stride(smooth(self.run))).rem_euclid(1.0);
        self.breath = (self.breath + dt * if w.curl { 0.30 } else { 0.42 }).rem_euclid(1.0);
        // Paws that a clip has something else to do with.
        let name = self.playing(m);
        let busy = [name == "ScratchEar", matches!(name, "Groom" | "LickPaw" | "PawSwipe" | "Play"), false, false];
        for (h, b) in self.held.iter_mut().zip(busy) {
            to(h, !b, 0.15);
        }
        for i in 0..3 {
            if self.going[i] < 1.0 {
                self.going[i] += dt / [0.22, 0.7, 0.9][i];
                continue;
            }
            self.next[i] -= dt;
            if self.next[i] <= 0.0 {
                self.going[i] = 0.0;
                let d = dice();
                self.next[i] = [2.0, 3.0, 4.0][i] + d * [3.5, 6.0, 8.0][i];
                if i == 1 {
                    // One of them, as if there was a fly.
                    let ear = &mut self.bent[(d * 16.0) as usize % 2];
                    (ear[0].1, ear[1].1) = (ear[0].1 + 260.0, ear[1].1 + 340.0);
                }
            }
        }
        self.bend_ears(m, w, dt);
    }

    /// Ears say how a cat feels, and swing after the head because they are soft.
    fn bend_ears(&mut self, m: &Model, w: &Want, dt: f32) {
        let clip = &m.clips[self.clip];
        let now = clip.turned(self.part, self.head);
        let was = std::mem::replace(&mut self.nod, now);
        let d = was.back() * now;
        let went = m.joints[self.head].turned.turn(d.v * (2.0 * d.w.signum() / dt.max(0.005))) * (1.0 - self.fade);
        let looks = ((w.look.0 - self.look.0) * 0.12, (w.look.1 - self.look.1) * 0.12);
        let lag = |x: f32, more: f32| (x * 7.0 + more).clamp(-20.0, 20.0);

        let (gait, run, curl, wave) = (smooth(self.gait), smooth(self.run), smooth(self.curl), smooth(self.wave));
        let tau = std::f32::consts::TAU;
        let (step, breath, hand) = ((self.phase * tau * 2.0).sin(), (self.breath * tau).sin(), (self.waved * tau).sin());
        let glad = matches!(clip.name.as_str(), "PettingReaction" | "Purr" | "HappyReaction" | "Groom" | "LickPaw" | "Yawn" | "Stretch") as u8 as f32;
        let keen = matches!(clip.name.as_str(), "CuriousReaction" | "Sniff" | "HeadTilt" | "LookAround" | "Meow" | "PawSwipe" | "Play") as u8 as f32;
        let back = 2.0 * breath + gait * (3.0 * step + run * (15.0 + 5.0 * step)) + 9.0 * glad - 7.0 * keen + 10.0 * curl + 7.0 * smooth(self.eat) - wave * (3.0 + 5.0 * hand);
        let out = 5.0 + 1.5 * breath + 9.0 * glad - 3.0 * keen + 13.0 * curl + 6.0 * smooth(self.eat);
        for (n, ear) in self.bent.iter_mut().enumerate() {
            let side = if n == 0 { 1.0 } else { -1.0 };
            let to = [back + lag(went.x, looks.1), out + side * (lag(went.z, 0.0) + 8.0 * wave * hand), self.look.0 * 0.25 - lag(went.y, looks.0)];
            // No two ears are the same, so they do not swing as one.
            let hard = if n == 0 { 420.0 } else { 340.0 };
            let parts = (dt * 90.0).ceil().clamp(1.0, 30.0);
            let dt = (dt / parts).min(1.0 / 60.0);
            for _ in 0..parts as u32 {
                for ((at, speed), to) in ear.iter_mut().zip(to) {
                    *speed += ((to - *at) * hard - *speed * 13.0) * dt;
                    *at = (*at + *speed * dt).clamp(-32.0, 38.0);
                }
            }
        }
    }

    pub fn pose(&self, m: &Model, w: &Want) -> Pose {
        let mut p = self.base(m);
        let (sit, curl) = (smooth(self.sit) * (1.0 - smooth(self.curl)), smooth(self.curl));
        let (gait, run) = (smooth(self.gait), smooth(self.run));
        let eat = smooth(self.eat);
        let wave = smooth(self.wave);
        // Some clips crouch by themselves, which would come on top.
        let low = sit.max(curl);
        for j in [self.root, self.body] {
            p[j] = p[j].lerp(&m.rest[j], low);
        }
        let only = |p: &mut Pose, from: &Pose, joints: &[usize], k: f32| {
            for j in joints {
                p[*j] = p[*j].lerp(&from[*j], k);
            }
        };

        for ((j, ear), side) in self.ears.iter().zip(&self.bent).zip([1.0, -1.0]) {
            Self::turn(m, &mut p, *j, Y, ear[2].0);
            Self::turn(m, &mut p, *j, Z, -side * ear[1].0);
            Self::turn(m, &mut p, *j, X, -ear[0].0);
        }
        // An ear and the tail move by themselves now and then, even in its sleep.
        let bump = |x: f32| (x.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
        if self.going[1] < 1.0 {
            only(&mut p, &m.clips[self.ear].pose(self.going[1]), &self.ears, bump(self.going[1]).sqrt());
        }
        if self.going[2] < 1.0 && curl < 0.5 {
            only(&mut p, &m.clips[self.flick].pose(self.going[2]), &self.tail, bump(self.going[2]) * 0.8);
        }

        if gait > 0.0 {
            // Low enough for the legs to reach the end of a step.
            p[self.root].t.y -= gait * (0.075 + 0.03 * run);
            let sway = (self.phase * std::f32::consts::TAU).sin();
            Self::turn(m, &mut p, self.body, X, gait * run * 7.0 * sway);
            Self::turn(m, &mut p, self.body, Z, gait * (1.0 - run) * 2.2 * sway);
            Self::turn(m, &mut p, self.tail[0], X, gait * run * 30.0);
        }
        if sit > 0.0 {
            p[self.root].t.y -= sit * 0.24;
            Self::turn(m, &mut p, self.body, X, -27.0 * sit);
            Self::turn(m, &mut p, self.head, X, 25.0 * sit);
        }
        if curl > 0.0 {
            p[self.root].t.y -= curl * 0.10;
            Self::turn(m, &mut p, self.body, X, 3.0 * curl);
            // The chin rests on the paws.
            let down = m.joints[self.head].turned.back();
            let breath = (self.breath * std::f32::consts::TAU).sin();
            p[self.head].t = p[self.head].t + m.joints[self.body].turned.back().turn(v3(0.05, -0.46 + 0.012 * breath, 0.02)) * curl;
            p[self.head].r = p[self.head].r.lerp(m.rest[self.head].r * (down * (Quat::around(Y, 10.0) * Quat::around(X, 4.0) * Quat::around(Z, -9.0)) * down.back()), curl);
            let s = 1.0 + 0.022 * breath * curl;
            p[self.body].s = p[self.body].s.times(v3(s, 1.0, s));
        }
        if eat > 0.0 {
            // The shoulders go down, and the head further, with small bites.
            let bite = (self.chew * std::f32::consts::TAU).sin();
            p[self.root].t.y -= eat * 0.10;
            Self::turn(m, &mut p, self.body, X, 11.0 * eat);
            p[self.head].t = p[self.head].t + m.joints[self.body].turned.back().turn(v3(0.0, -0.21 + 0.022 * bite, 0.10)) * eat;
            Self::turn(m, &mut p, self.head, X, (20.0 + 4.0 * bite) * eat);
        }
        let breath = (self.breath * std::f32::consts::TAU).sin() * 0.008 * (1.0 - curl) * (1.0 - gait);
        p[self.body].s = p[self.body].s.times(v3(1.0 + breath, 1.0, 1.0 + breath));

        if w.climb != 0.0 {
            Self::turn(m, &mut p, self.root, X, -w.climb);
        }

        for n in 0..4 {
            let leg = &self.legs[n];
            let hip = m.joints[leg.upper].at;
            let free = self.held[n];
            if gait > 0.0 {
                let (z, y) = Self::foot(self.phase + leg.walk * (1.0 - run) + leg.run * run, run);
                self.reach(m, &mut p, n, v3(hip.x, y, hip.z + z), gait);
            }
            if sit > 0.0 {
                let at = if leg.front { v3(hip.x * 0.8, 0.0, 0.42) } else { v3(hip.x * 1.25, 0.0, -0.22) };
                self.reach(m, &mut p, n, at, sit * free * (1.0 - gait) * if n == WAVES { 1.0 - wave } else { 1.0 });
            }
            if eat > 0.0 {
                self.reach(m, &mut p, n, v3(hip.x * 1.1, 0.0, hip.z), eat * (1.0 - gait) * (1.0 - sit));
            }
            if curl > 0.0 {
                let at = if leg.front { v3(hip.x * 0.75, 0.02, 1.02) } else { v3(hip.x * 1.3, 0.02, -0.20) };
                self.reach(m, &mut p, n, at, curl * (1.0 - gait));
            }
        }

        let grab = smooth(self.grab);
        if grab > 0.0 {
            // One paw higher than the other.
            for n in (0..4).filter(|n| self.legs[*n].front) {
                let hip = m.joints[self.legs[n].upper].at;
                let more = if n == WAVES { 0.10 } else { -0.04 };
                let up = Quat::around(X, -w.climb).turn(v3(0.0, 0.30 + more, 0.62));
                let at = m.world(&p)[self.legs[n].upper].0.t;
                self.reach(m, &mut p, n, at + v3(hip.x.signum() * 0.10, up.y, up.z), grab);
            }
        }
        if wave > 0.0 {
            // Up beside the face, and from side to side.
            let hip = m.joints[self.legs[WAVES].upper].at;
            let side = hip.x.signum();
            let swing = (self.waved * std::f32::consts::TAU).sin();
            self.reach(m, &mut p, WAVES, v3(hip.x + side * (0.40 + 0.17 * swing), hip.y + 0.38 - 0.03 * swing.abs(), hip.z + 0.34), wave * (1.0 - gait));
        }

        // The tail lies on the ground, around the side that is seen.
        let lies = curl.max(sit * 0.85);
        if lies > 0.0 {
            let world = m.world(&p);
            let mut above = world[self.body].1;
            for (i, j) in self.tail.iter().enumerate() {
                let next = self.tail.get(i + 1).map_or(m.joints[*j].at + v3(0.13, 0.04, 0.07), |n| m.joints[*n].at);
                let dirs =
                    if curl >= sit { [(150.0, -0.55), (115.0, -0.25), (70.0, 0.0), (35.0, 0.0), (10.0, 0.1f32)] } else { [(165.0, -0.7), (140.0, -0.35), (105.0, 0.0), (75.0, 0.05), (50.0, 0.3)] };
                let (a, y): (f32, f32) = dirs[i];
                let (s, c) = a.to_radians().sin_cos();
                let r = Quat::between(next - m.joints[*j].at, v3(s, y, c)) * m.joints[*j].turned;
                p[*j].r = p[*j].r.lerp(above.back() * r, lies);
                above = above * p[*j].r;
            }
        }

        let look = (self.look.0 * (1.0 - curl), self.look.1 * (1.0 - curl));
        // The head goes most of the way, the eyes the rest.
        let r = m.joints[self.head].turned;
        p[self.head].r = p[self.head].r * (r.back() * (Quat::around(Y, look.0 * 0.85) * Quat::around(X, look.1 * 0.8)) * r);
        for e in self.eyes {
            Self::turn(m, &mut p, e, Y, (look.0 * 0.25).clamp(-9.0, 9.0));
            Self::turn(m, &mut p, e, X, (look.1 * 0.25).clamp(-7.0, 7.0));
        }
        only(&mut p, &self.blink, &self.eyes, self.lids());
        p
    }
    /// How far the eyes are closed.
    pub fn lids(&self) -> f32 {
        let blink = if self.going[0] < 1.0 { (self.going[0] * std::f32::consts::PI).sin() } else { 0.0 };
        self.closed.max(blink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foot_on_the_ground_does_not_slide() {
        for run in [0.0, 0.4, 1.0] {
            let d = 0.001;
            let mut down = 0;
            for i in 0..1000 {
                let at = i as f32 / 1000.0;
                let ((a, ya), (b, yb)) = (Rig::foot(at, run), Rig::foot(at + d, run));
                if ya == 0.0 && yb == 0.0 {
                    down += 1;
                    // Going back in the body exactly as fast as the body goes on.
                    if run == 0.0 || run == 1.0 {
                        assert!((a - b - d * Rig::stride(run)).abs() < 1e-4, "{at}: {} {}", a - b, d * Rig::stride(run));
                    }
                }
            }
            assert!(down > 400);
        }
    }

    #[test]
    fn ears_are_soft_and_never_torn() {
        let m = Model::read(crate::GLB).unwrap();
        for clip in ["Idle", "Run", "HappyReaction", "Sleep", "LookAround"] {
            let mut r = Rig::new(&m);
            r.play(&m, clip, true, 1.0, 0.2);
            let w = Want { running: clip == "Run", walking: clip == "Run", curl: clip == "Sleep", ..Want::default() };
            let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
            for i in 0..30 * 20 {
                r.step(&m, &w, if i % 100 == 99 { 0.4 } else { 1.0 / 30.0 }, &mut || (i % 7) as f32 / 7.0);
                for n in 0..2 {
                    assert!(r.bent[n].iter().all(|b| b.0.is_finite() && b.0.abs() <= 38.0));
                    (low[n], high[n]) = (low[n].min(r.bent[n][1].0), high[n].max(r.bent[n][1].0));
                }
            }
            assert!((0..2).all(|n| high[n] - low[n] > 3.0), "{clip}: {low:?} {high:?}");
        }
        let foot = m.mesh.verts.iter().filter(|v| is_ear(&m, v.joints[0]) && v.p.y < 1.47);
        assert!(foot.clone().count() > 0 && foot.into_iter().all(|v| v.weights[0] == 0.0));
    }
    fn is_ear(m: &Model, j: u8) -> bool {
        m.joints[j as usize].name.starts_with("Ear")
    }

    #[test]
    fn legs_reach_where_the_foot_belongs() {
        let m = Model::read(crate::GLB).unwrap();
        let mut r = Rig::new(&m);
        r.gait = 1.0;
        let w = Want { walking: true, ..Want::default() };
        for i in 0..20 {
            r.phase = i as f32 / 20.0;
            let p = r.pose(&m, &w);
            let world = m.world(&p);
            for leg in &r.legs {
                let knee = m.joints[leg.paw].at;
                let sole = v3(knee.x, 0.0, knee.z + 0.10);
                let at = world[leg.paw].0.at(m.joints[leg.paw].unbind.at(sole));
                let (z, y) = Rig::foot(r.phase + leg.walk, 0.0);
                let want = v3(knee.x, y, m.joints[leg.upper].at.z + z);
                assert!((at - want).len() < 0.06, "{:?} is not {:?}", at, want);
            }
        }
    }
}
