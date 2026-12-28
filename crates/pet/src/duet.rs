//! What two cats do together. Now and then one scene is picked: they walk up to each other, wait until both are
//! there, and play it. Whoever is clicked, picked up or loses its island simply drops out, and the scene is over.
use crate::brain::{roll, Brain, Ledge, Step, World};
use crate::sound::Sound;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scene {
    /// Nose to nose.
    Greet,
    /// One washes the other.
    Wash,
    Sit,
    Nap,
    Chase,
    /// A paw in the face, and somebody runs off offended.
    Tiff,
    /// The other one is being petted.
    Jealous,
    /// The other one sleeps, and it looks warm there.
    Join,
}

#[derive(Clone, Copy, Debug)]
struct Playing {
    scene: Scene,
    /// Who begins.
    lead: usize,
    acting: bool,
    secs: f32,
}

pub struct Duet {
    playing: Option<Playing>,
    rest: f32,
    dice: u64,
    last: Option<Scene>,
    petted: [f32; 2],
}

impl Duet {
    pub fn new(seed: u64) -> Duet {
        Duet { playing: None, rest: 14.0, dice: seed | 1, last: None, petted: [0.0; 2] }
    }
    pub fn scene(&self) -> Option<Scene> {
        self.playing.map(|p| p.scene)
    }
    /// The user wants them for something else.
    pub fn interrupt(&mut self, a: &mut Brain, b: &mut Brain) {
        if self.playing.is_some() {
            self.stop([a, b]);
            self.rest = 20.0;
        }
    }
    fn stop(&mut self, cats: [&mut Brain; 2]) {
        self.playing = None;
        for c in cats {
            if c.in_scene {
                c.script([]);
                c.in_scene = false;
            }
        }
    }

    /// Call after both have moved. `often`: 1 is normal, more is more often.
    pub fn step(&mut self, a: &mut Brain, b: &mut Brain, w: &World, often: f32, dt: f32) {
        for (p, c) in self.petted.iter_mut().zip([&*a, &*b]) {
            *p = if c.being_petted() { *p + dt } else { 0.0 };
        }
        if let Some(mut p) = self.playing {
            p.secs += dt;
            self.playing = Some(p);
            let alone = matches!(p.scene, Scene::Jealous | Scene::Join);
            let in_it = |c: &Brain, n: usize| c.in_scene || alone && n != p.lead;
            if !in_it(a, 0) || !in_it(b, 1) || p.secs > 45.0 {
                let (over, tired) = (p.acting && !a.in_scene && !b.in_scene, p.scene == Scene::Nap);
                // One that has finished does not cut the other short.
                if p.acting && !over && p.secs < if tired { 100.0 } else { 20.0 } && !a.disturbed() && !b.disturbed() {
                    return;
                }
                self.stop([a, b]);
                self.rest = (22.0 + 40.0 * roll(&mut self.dice)) / often.max(0.1);
            } else if !p.acting && a.waits() && b.waits() {
                self.act(p, a, b, w);
                self.playing = Some(Playing { acting: true, secs: 0.0, ..p });
            }
            return;
        }
        // Somebody else gets all the love.
        if let Some(n) = (0..2).find(|n| self.petted[*n] > 2.5) {
            let (host, guest) = if n == 0 { (&*a, &mut *b) } else { (&*b, &mut *a) };
            if guest.free() && self.come(host, guest, w, 1.15, [Step::Do("Meow", false), Step::Do("CuriousReaction", false), Step::Keep("Idle", true, 4.0)]) {
                self.petted = [f32::MIN / 2.0; 2];
                self.playing = Some(Playing { scene: Scene::Jealous, lead: 1 - n, acting: true, secs: 0.0 });
            }
            return;
        }
        self.rest -= dt;
        if self.rest > 0.0 {
            return;
        }
        self.rest = 4.0;
        let (sa, sb) = (a.asleep(), b.asleep());
        if sa != sb {
            let (host, guest, lead) = if sa { (&*a, &mut *b, 1) } else { (&*b, &mut *a, 0) };
            if guest.free() && roll(&mut self.dice) < 0.35 && self.come(host, guest, w, 1.12, [Step::Do("Sniff", false), Step::Do("Yawn", true), Step::Sleep(40.0)]) {
                self.playing = Some(Playing { scene: Scene::Join, lead, acting: true, secs: 0.0 });
            }
            return;
        }
        if !a.free() || !b.free() || w.idle > 120.0 {
            return;
        }
        let night = !(6.0..22.0).contains(&w.hour);
        let all = [(Scene::Greet, 3.0), (Scene::Wash, 2.2), (Scene::Sit, 2.0), (Scene::Nap, if night { 4.0 } else { 0.9 }), (Scene::Chase, 2.4), (Scene::Tiff, 1.2)];
        let fits = |s: &(Scene, f32)| Some(s.0) != self.last;
        let mut at = roll(&mut self.dice) * all.iter().filter(|s| fits(s)).map(|s| s.1).sum::<f32>();
        let scene = all.iter().filter(|s| fits(s)).find(|s| {
            at -= s.1;
            at <= 0.0
        });
        let scene = scene.map_or(Scene::Greet, |s| s.0);
        let gap = match scene {
            Scene::Wash => 0.92,
            Scene::Sit => 0.86,
            Scene::Nap => 1.16,
            _ => 1.08,
        };
        if self.meet(a, b, w, gap) {
            self.last = Some(scene);
            // The orange one starts most of the trouble.
            let lead = if roll(&mut self.dice) < if matches!(scene, Scene::Chase | Scene::Tiff) { 0.7 } else { 0.4 } { 0 } else { 1 };
            self.playing = Some(Playing { scene, lead, acting: false, secs: 0.0 });
        }
    }

    /// Both walk to a place with room for two.
    fn meet(&mut self, a: &mut Brain, b: &mut Brain, w: &World, gap: f32) -> bool {
        let size = (a.habits.size + b.habits.size) / 2.0;
        let gap = gap * size;
        let wide = |l: &Ledge| l.r - l.l > gap + size * 0.95;
        let on = |c: &Brain| w.ledges.iter().find(|l| Some(l.id) == c.on).copied();
        let (Some(la), Some(lb)) = (on(a), on(b)) else { return false };
        let may = a.habits.may_jump && b.habits.may_jump;
        let place = if la.id == lb.id {
            Some(la).filter(wide)
        } else if !may {
            None
        } else {
            let mid = (a.x + b.x) / 2.0;
            let far = |l: &Ledge| ((l.l + l.r) / 2.0 - mid).abs();
            [la, lb].into_iter().find(wide).or_else(|| w.ledges.iter().filter(|l| wide(l)).min_by(|x, y| far(x).total_cmp(&far(y))).copied())
        };
        let Some(l) = place else { return false };
        let half = size * 0.46 + gap / 2.0;
        let mid = match (la.id == l.id, lb.id == l.id) {
            (true, false) => a.x,
            (false, true) => b.x,
            _ => (a.x + b.x) / 2.0,
        };
        let mid = mid.clamp(l.l + half, (l.r - half).max(l.l + half));
        // Each stays on the side it comes from.
        let side = if a.x <= b.x { -0.5 } else { 0.5 };
        for (c, s) in [(a, side), (b, -side)] {
            c.script([]);
            c.go_to(w, l, mid + gap * s);
            c.then([Step::Wait]);
        }
        true
    }
    /// One walks up to the other, which goes on with what it does.
    fn come<const N: usize>(&mut self, host: &Brain, guest: &mut Brain, w: &World, gap: f32, then: [Step; N]) -> bool {
        let Some(l) = w.ledges.iter().find(|l| Some(l.id) == host.on).copied() else { return false };
        if guest.on != host.on && !guest.habits.may_jump {
            return false;
        }
        let gap = gap * (host.habits.size + guest.habits.size) / 2.0;
        let edge = guest.habits.size * 0.45;
        let fits = |x: &f32| *x >= l.l + edge && *x <= l.r - edge;
        let near = if guest.x <= host.x { -1.0 } else { 1.0 };
        let Some(x) = [near, -near].map(|s| host.x + s * gap).into_iter().find(fits) else { return false };
        guest.script([]);
        guest.go_to(w, l, x);
        guest.then([Step::Turn((host.x - x).signum())]);
        guest.then(then);
        true
    }

    fn act(&mut self, p: Playing, a: &mut Brain, b: &mut Brain, w: &World) {
        let towards = (b.x - a.x).signum();
        let (one, two, dir) = if p.lead == 0 { (a, b, towards) } else { (b, a, -towards) };
        // `one` looks along `dir` at `two`.
        let (at_two, at_one) = (Step::Turn(dir), Step::Turn(-dir));
        match p.scene {
            Scene::Greet => {
                one.script([at_two, Step::Do("Sniff", false), Step::Do("HeadTilt", false), Step::Do("HappyReaction", false)]);
                two.script([at_one, Step::Keep("Idle", false, 0.5), Step::Do("Sniff", false), Step::Keep("TailWag", false, 2.0)]);
                one.say(Sound::Chirp, false);
            }
            Scene::Wash => {
                one.script([at_two, Step::Do("LickPaw", true), Step::Do("LickPaw", true), Step::Do("Groom", true), Step::Keep("Idle", true, 2.0)]);
                two.script([at_one, Step::Keep("Purr", true, 5.5), Step::Do("HappyReaction", false)]);
            }
            Scene::Sit => {
                // Shoulder to shoulder, looking the same way.
                one.script([at_two, Step::Do("Sit", true), Step::Keep("TailWag", true, 6.0), Step::Do("LookAround", true)]);
                two.script([at_two, Step::Do("Sit", true), Step::Keep("Idle", true, 5.0), Step::Do("Yawn", true)]);
            }
            Scene::Nap => {
                let secs = 30.0 + 40.0 * roll(&mut self.dice);
                one.script([at_two, Step::Do("Yawn", true), Step::Sleep(secs)]);
                two.script([at_one, Step::Keep("Idle", true, 1.2), Step::Do("Yawn", true), Step::Sleep(secs + 4.0)]);
            }
            Scene::Chase | Scene::Tiff => {
                let play = p.scene == Scene::Chase;
                one.script([at_two, Step::Do("PawSwipe", false)]);
                two.script([at_one, Step::Keep("Idle", false, 0.35), Step::Do(if play { "CuriousReaction" } else { "StartledReaction" }, false)]);
                if !play {
                    two.say(Sound::Surprised, false);
                }
                // Away from the other: to another island if there is one on that side, or along this one.
                let Some(here) = w.ledges.iter().find(|l| Some(l.id) == two.on).copied() else { return };
                let beyond = |l: &&Ledge| if dir > 0.0 { l.l >= here.r } else { l.r <= here.l };
                let next = w.ledges.iter().filter(beyond).min_by(|x, y| (x.l - here.l).abs().total_cmp(&(y.l - here.l).abs())).copied().filter(|_| one.habits.may_jump);
                let size = two.habits.size;
                let to = next.unwrap_or(here);
                let end = if dir > 0.0 { to.r } else { to.l };
                two.run_to(w, to, end);
                if play {
                    one.run_to(w, to, end - dir * size * 1.3);
                    one.then([Step::Do("Play", false), Step::Do("HappyReaction", false)]);
                    two.then([at_one, Step::Do("Play", false), Step::Keep("TailWag", false, 1.5)]);
                } else {
                    // Its back to the other one, on purpose.
                    two.then([at_two, Step::Keep("Idle", true, 4.0), Step::Do("Groom", true)]);
                    one.then([Step::Do("HeadTilt", false), Step::Do("LickPaw", true)]);
                }
            }
            Scene::Jealous | Scene::Join => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::{Friend, Habits, Mood};
    use crate::model::Model;
    use std::collections::HashSet;

    #[test]
    fn two_cats_share_the_islands_for_an_hour() {
        let m = Model::read(crate::GLB).unwrap();
        let l = |id, l, r| Ledge { id, l, r, y: 1000.0 };
        let mut w = World { ledges: vec![l(1, 200.0, 310.0), l(2, 325.0, 480.0), l(3, 490.0, 730.0), l(4, 745.0, 1130.0), l(5, 1140.0, 1500.0)], w: 1920.0, hour: 13.0, ..World::default() };
        let mut a = Brain::new(&m, Habits::default(), 7);
        let mut b = Brain::new(&m, Habits { size: 65.0, mood: Mood::Calm, ..Habits::default() }, 8);
        let mut d = Duet::new(9);
        let (mut seen, mut over, mut long, mut worst) = (HashSet::new(), 0, 0, 0);
        for i in 0..30 * 3600 {
            w.friend = Some(Friend { x: b.x, on: b.on, asleep: b.asleep() });
            a.step(&m, &w, 1.0 / 30.0);
            w.friend = Some(Friend { x: a.x, on: a.on, asleep: a.asleep() });
            b.step(&m, &w, 1.0 / 30.0);
            d.step(&mut a, &mut b, &w, 1.0, 1.0 / 30.0);
            seen.extend(d.scene());
            if i > 90 {
                let close = a.on.is_some() && a.on == b.on && (a.x - b.x).abs() < 30.0 && a.still() && b.still();
                long = if close { long + 1 } else { 0 };
                (over, worst) = (over + close as u32, worst.max(long));
            }
            for c in [&a, &b] {
                assert!((0.0..=1920.0).contains(&c.x) && (600.0..1001.0).contains(&c.y), "{i}: {} {}", c.x, c.y);
            }
        }
        for s in [Scene::Greet, Scene::Wash, Scene::Sit, Scene::Nap, Scene::Chase, Scene::Tiff, Scene::Join] {
            assert!(seen.contains(&s), "never {s:?}: {seen:?}");
        }
        assert!(worst < 30 * 12 && over < 30 * 60, "one stood in the other for {} s, {} s in all", worst / 30, over / 30);
    }

    #[test]
    fn a_click_ends_the_scene_and_petting_brings_the_other() {
        let m = Model::read(crate::GLB).unwrap();
        let w = World { ledges: vec![Ledge { id: 1, l: 100.0, r: 900.0, y: 500.0 }], w: 1000.0, hour: 13.0, ..World::default() };
        let (mut a, mut b, mut d) = (Brain::new(&m, Habits::default(), 1), Brain::new(&m, Habits::default(), 2), Duet::new(3));
        let run = |a: &mut Brain, b: &mut Brain, d: &mut Duet, until: &dyn Fn(&Brain, &Brain, &Duet) -> bool| {
            (0..30 * 200).any(|_| {
                a.step(&m, &w, 1.0 / 30.0);
                b.step(&m, &w, 1.0 / 30.0);
                d.step(a, b, &w, 3.0, 1.0 / 30.0);
                until(a, b, d)
            })
        };
        assert!(run(&mut a, &mut b, &mut d, &|_, _, d| d.scene().is_some()));
        a.clicked();
        run(&mut a, &mut b, &mut d, &|_, _, _| true);
        assert!(d.scene().is_none() && !b.in_scene);
        assert!(run(&mut a, &mut b, &mut d, &|a, b, _| a.free() && b.free()));
        a.petted(true);
        assert!(run(&mut a, &mut b, &mut d, &|_, _, d| d.scene() == Some(Scene::Jealous)));
    }
}
