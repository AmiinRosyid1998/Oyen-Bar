//! What the cat wants, and how it gets there. It knows the tops of the islands, where the pointer is and
//! how the computer feels, and decides by dice, so no two minutes are the same.
//!
//! Distances are units of the interface, `y` grows downwards, and the place of the cat is where its feet are.
use crate::math::*;
use crate::model::{Model, Pose};
use crate::rig::{Rig, Want};
use crate::sound::Sound;
use std::collections::VecDeque;

/// The top of an island, where a cat can stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub id: u32,
    pub l: f32,
    pub r: f32,
    pub y: f32,
}
impl Ledge {
    /// Where the middle of the cat may be. On a small island it stands in the middle.
    fn room(&self, size: f32) -> (f32, f32) {
        let m = (size * 0.45).min((self.r - self.l) / 2.0);
        (self.l + m, self.r - m)
    }
    pub(crate) fn keep(&self, x: f32, size: f32) -> f32 {
        let (l, r) = self.room(size);
        x.clamp(l, r.max(l))
    }
}

/// Where two cats can sit next to each other, `apart` to each side of it, as near to `x` as there is room.
pub fn beside(ledges: &[Ledge], x: f32, size: f32, apart: f32) -> f32 {
    let spot = |l: &Ledge| {
        let (a, b) = l.room(size);
        (b - a >= apart * 2.0).then(|| x.clamp(a + apart, b - apart))
    };
    ledges.iter().filter_map(spot).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs())).unwrap_or(x)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    Calm,
    #[default]
    Normal,
    Playful,
}

/// What the settings say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habits {
    pub size: f32,
    /// Units a second at a walk.
    pub speed: f32,
    /// 0–1: how often it goes to another island.
    pub jumps: f32,
    pub mood: Mood,
    pub may_jump: bool,
    pub cursor: bool,
    pub clicks: bool,
    pub system: bool,
    /// Below 1 it is quieter by nature than its mood says.
    pub temper: f32,
}
impl Default for Habits {
    fn default() -> Self {
        Habits { size: 72.0, speed: 42.0, jumps: 0.5, mood: Mood::Normal, may_jump: true, cursor: true, clicks: true, system: true, temper: 1.0 }
    }
}

/// The other cat.
#[derive(Clone, Copy, Debug)]
pub struct Friend {
    pub x: f32,
    pub on: Option<u32>,
    pub asleep: bool,
}

/// What goes on around it.
#[derive(Clone, Debug, Default)]
pub struct World {
    pub ledges: Vec<Ledge>,
    /// How wide the screen is.
    pub w: f32,
    pub cursor: Option<(f32, f32)>,
    /// Seconds since the user last did anything.
    pub idle: f32,
    /// Local time, in hours, and the day.
    pub hour: f32,
    pub day: i64,
    /// 0–1.
    pub cpu: f32,
    pub memory: f32,
    pub battery_low: bool,
    /// `None` without a battery.
    pub plugged: Option<bool>,
    pub friend: Option<Friend>,
    /// A ball that is about.
    pub toy: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Step {
    /// A clip once, standing or sitting.
    Do(&'static str, bool),
    /// One that goes round, for some seconds.
    Keep(&'static str, bool, f32),
    Go(f32, bool, &'static str),
    /// To another island, and where on it.
    Leap(u32, f32),
    /// Straight up from where it is, this high, with both paws after something.
    Hop(f32),
    Face(f32),
    Sleep(f32),
    /// Look to this side.
    Turn(f32),
    /// Until the other one is there too.
    Wait,
    /// Head down into a bowl.
    Eat(f32),
    /// Sit down, look at the user and wave.
    Wave(f32),
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    vx: f32,
    vy: f32,
    /// How long it is in the air, and is going to be.
    t: f32,
    total: f32,
    to: Option<u32>,
    x: f32,
    /// It is after something up there.
    grabs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Now {
    Rest,
    Crouch,
    Air,
    Land,
    Held,
    Petted,
    /// No island is left to stand on.
    Away,
}

/// How many pictures a second are worth drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pace {
    Away,
    Asleep,
    Resting,
    Lively,
}

/// One moment of it, ready to be drawn.
pub struct Look {
    pub pose: Pose,
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
    pub roll: f32,
    pub alpha: f32,
    /// How high it is above the ground, in units of the model. `None`: no ground.
    pub high: Option<f32>,
    pub settle: bool,
    pub closed: f32,
}

/// The model is this high.
pub const TALL: f32 = 1.85;
/// Degrees it is turned from the viewer when it walks, and when it stays.
const ALONG: f32 = 66.0;
const ASIDE: f32 = 46.0;

pub struct Brain {
    pub habits: Habits,
    rig: Rig,
    dice: u64,
    pub x: f32,
    pub y: f32,
    yaw: f32,
    dir: f32,
    speed: f32,
    now: Now,
    /// The island it is on.
    pub(crate) on: Option<u32>,
    /// What it does belongs to a scene with the other cat.
    pub(crate) in_scene: bool,
    /// Food or a game waits for it.
    pub(crate) wanted: bool,
    /// It runs this much faster, after something quick.
    pub(crate) hurry: f32,
    /// Called to wave there while it was in the air or in a hand, and for how long that still counts.
    called: Option<(f32, f32)>,
    plan: VecDeque<Step>,
    /// Whether the first of the plan has begun, and how long ago.
    begun: Option<f32>,
    flight: Option<Flight>,
    alpha: f32,
    roll: f32,
    want: Want,
    awake: f32,
    slept_for_user: bool,
    recent: VecDeque<u8>,
    /// Seconds until each of these may happen again.
    rest: [f32; 10],
    clicks: (u32, f32),
    stroke: (f32, f32),
    pointer: Option<(f32, f32)>,
    speeding: f32,
    busy: f32,
    plugged: Option<bool>,
    morning: i64,
    purring: bool,
    petted: f32,
    sounds: Vec<Sound>,
}

const VOICE: usize = 0;
const SWIPE: usize = 1;
const CHASE: usize = 2;
const HOT: usize = 3;
const FULL: usize = 4;
const CHARGE: usize = 5;
const CLICK: usize = 6;
const NOTICE: usize = 7;
const FLEE: usize = 8;
const ROOM: usize = 9;

impl Brain {
    pub fn new(m: &Model, habits: Habits, seed: u64) -> Brain {
        Brain {
            habits,
            rig: Rig::new(m),
            dice: seed | 1,
            x: 0.0,
            y: 0.0,
            yaw: ASIDE,
            dir: 1.0,
            speed: 0.0,
            now: Now::Away,
            on: None,
            in_scene: false,
            wanted: false,
            hurry: 1.0,
            called: None,
            plan: VecDeque::new(),
            begun: None,
            flight: None,
            alpha: 0.0,
            roll: 0.0,
            want: Want::default(),
            awake: 0.0,
            slept_for_user: false,
            recent: VecDeque::new(),
            rest: [20.0, 4.0, 15.0, 45.0, 75.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            clicks: (0, 0.0),
            stroke: (0.0, 0.0),
            pointer: None,
            speeding: 0.0,
            busy: 0.0,
            plugged: None,
            morning: -1,
            purring: false,
            petted: 0.0,
            sounds: vec![],
        }
    }

    fn roll(&mut self) -> f32 {
        roll(&mut self.dice)
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
    fn some<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.roll() * of.len() as f32) as usize).min(of.len() - 1)]
    }

    pub fn sounds(&mut self) -> Vec<Sound> {
        std::mem::take(&mut self.sounds)
    }
    /// It is purring, and goes on until it stops.
    pub fn purring(&self) -> bool {
        self.purring
    }
    pub fn asleep(&self) -> bool {
        self.now == Now::Rest && matches!(self.plan.front(), Some(Step::Sleep(_))) && self.begun.is_some()
    }
    /// -1 to the left, 1 to the right.
    pub fn facing(&self) -> f32 {
        self.dir
    }
    pub fn held(&self) -> bool {
        self.now == Now::Held
    }
    pub fn pace(&self) -> Pace {
        match self.now {
            Now::Away if self.alpha <= 0.0 => Pace::Away,
            Now::Rest if self.asleep() && self.rig.curl >= 1.0 => Pace::Asleep,
            Now::Rest if self.speed == 0.0 && matches!(self.plan.front(), None | Some(Step::Keep(..))) && self.begun.is_none_or(|t| t > 0.7) => Pace::Resting,
            _ => Pace::Lively,
        }
    }
    /// How far this point is from the cat; 0 is in the middle of it, 1 about its outline.
    pub fn nearness(&self, x: f32, y: f32) -> f32 {
        let s = self.habits.size;
        ((x - self.x) / (s * 0.72)).hypot((y - (self.y - s * 0.45)) / (s * 0.60))
    }

    /// Say something, if it has not just done so. What the user did is answered at once.
    pub(crate) fn say(&mut self, s: Sound, asked: bool) {
        if !asked {
            if self.rest[VOICE] > 0.0 {
                return;
            }
        } else if self.rest[CLICK] > 0.0 {
            return;
        }
        let quiet = match self.habits.mood {
            Mood::Calm => 260.0,
            Mood::Normal => 140.0,
            Mood::Playful => 80.0,
        };
        self.rest[VOICE] = quiet * self.between(0.7, 1.5);
        self.rest[CLICK] = 0.8;
        self.sounds.push(s);
    }

    fn drop_plan(&mut self) {
        self.plan.clear();
        self.begun = None;
        self.in_scene = false;
    }
    pub(crate) fn then(&mut self, s: impl IntoIterator<Item = Step>) {
        self.plan.extend(s);
    }
    /// Leave what it was doing for this. A sleeping cat has to wake up first.
    fn instead(&mut self, s: impl IntoIterator<Item = Step>) {
        let slept = self.asleep();
        self.drop_plan();
        if slept {
            self.then([Step::Do("WakeUp", false)]);
        }
        self.then(s);
    }

    // For what it does with the other cat; see `duet`.

    pub fn on(&self) -> Option<u32> {
        self.on
    }
    /// It has just been clicked or taken hold of.
    pub fn answers(&self) -> bool {
        self.clicks.0 > 0 || self.now == Now::Held
    }
    /// Nothing keeps it from joining in.
    pub(crate) fn free(&self) -> bool {
        self.now == Now::Rest && !self.in_scene && self.on.is_some() && !self.asleep() && !self.plan.iter().any(|s| matches!(s, Step::Leap(..) | Step::Sleep(_)))
    }
    /// It would come if it were called, even from its bed.
    pub(crate) fn ready(&self) -> bool {
        self.can_come() && !self.in_scene
    }
    /// On its feet, whatever it is at.
    pub(crate) fn can_come(&self) -> bool {
        self.now == Now::Rest && self.on.is_some()
    }
    pub fn eating(&self) -> bool {
        self.now == Now::Rest && matches!(self.plan.front(), Some(Step::Eat(_))) && self.begun.is_some_and(|t| t > 0.5)
    }
    /// How far it is with a blow of its paw.
    pub(crate) fn swipe(&self) -> Option<f32> {
        (self.now == Now::Rest && self.begun.is_some() && self.plan.front() == Some(&Step::Do("PawSwipe", false))).then(|| self.rig.part())
    }
    /// What it runs after has moved.
    pub(crate) fn aim(&mut self, to: f32) {
        if let Some(Step::Go(x, ..)) = self.plan.front_mut() {
            *x = to;
        }
    }
    /// Come to the user and say hello.
    pub fn greet(&mut self, w: &World, x: f32) {
        self.visit(w, x, [Step::Do("Meow", false), Step::Keep("TailWag", false, 2.5), Step::Do("HappyReaction", false)]);
    }
    /// Come and wave. Whoever is there first goes on until the other one has come; see `call_out`.
    pub fn beckon(&mut self, w: &World, x: f32) {
        self.called = if self.ready() { None } else { Some((x, 6.0)) };
        self.visit(w, x, [Step::Wave(25.0)]);
    }
    /// Now that both are there: wave for as long as it takes to say it.
    pub fn call_out(&mut self) {
        if self.arrived() {
            self.script([Step::Wave(10.0), Step::Do("Meow", true), Step::Wave(10.0), Step::Do("HappyReaction", false)]);
        }
    }
    /// Come with bad news.
    pub fn worry(&mut self, w: &World, x: f32) {
        self.visit(w, x, [Step::Do("SurprisedReaction", false), Step::Do("HeadTilt", true), Step::Keep("Idle", true, 3.0), Step::Do("TailFlick", true)]);
    }
    /// Come with good news.
    pub fn cheer(&mut self, w: &World, x: f32) {
        self.visit(w, x, [Step::Do("HappyReaction", false), Step::Do("Play", false), Step::Do("HappyReaction", false), Step::Keep("TailWag", false, 2.5)]);
    }
    /// It has come, and sits there.
    pub fn arrived(&self) -> bool {
        self.now == Now::Rest && self.begun.is_some() && matches!(self.plan.front(), Some(Step::Wave(_)))
    }
    /// The user has seen it.
    pub fn enough(&mut self) {
        self.called = None;
        if self.waving() {
            self.script([Step::Do("HappyReaction", false)]);
            self.in_scene = false;
        }
    }
    pub fn waving(&self) -> bool {
        self.called.is_some() || self.plan.iter().any(|s| matches!(s, Step::Wave(_)))
    }
    fn visit(&mut self, w: &World, x: f32, what: impl IntoIterator<Item = Step>) {
        if !self.ready() {
            return;
        }
        let far = |l: &Ledge| (l.l - x).max(x - l.r).max(0.0);
        let here = w.ledges.iter().find(|l| Some(l.id) == self.on).copied();
        let to = if self.habits.may_jump { w.ledges.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied() } else { here };
        let Some(to) = to else { return };
        self.script([]);
        self.run_to(w, to, x);
        self.then([Step::Face(0.0)]);
        self.then(what);
    }
    pub(crate) fn being_petted(&self) -> bool {
        self.now == Now::Petted
    }
    pub(crate) fn waits(&self) -> bool {
        self.now == Now::Rest && self.plan.front() == Some(&Step::Wait)
    }
    /// Something other than the scene has hold of it.
    pub(crate) fn disturbed(&self) -> bool {
        matches!(self.now, Now::Held | Now::Petted | Now::Away) || self.clicks.0 > 0
    }
    #[cfg(test)]
    pub(crate) fn still(&self) -> bool {
        self.now == Now::Rest && self.speed == 0.0
    }
    pub(crate) fn script(&mut self, s: impl IntoIterator<Item = Step>) {
        self.instead(s);
        self.in_scene = true;
    }
    pub(crate) fn go_to(&mut self, w: &World, to: Ledge, x: f32) {
        self.path(w, to, false);
        self.then([Step::Go(x, false, "Walk")]);
    }
    pub(crate) fn run_to(&mut self, w: &World, to: Ledge, x: f32) {
        self.path(w, to, true);
        self.then([Step::Go(x, true, "Run")]);
    }

    // What the user does.

    /// A click on it.
    pub fn clicked(&mut self) {
        if !self.habits.clicks || matches!(self.now, Now::Air | Now::Crouch | Now::Held | Now::Away) {
            return;
        }
        self.clicks = (self.clicks.0 + 1, 4.0);
        self.awake = self.awake.min(60.0);
        if self.clicks.0 > 5 {
            self.clicks.0 = 0;
            self.say(Sound::Surprised, true);
            self.instead([Step::Do("StartledReaction", false)]);
            let x = self.x + if self.roll() < 0.5 { -1.0 } else { 1.0 } * self.habits.size * 3.0;
            self.then([Step::Go(x, true, "Run"), Step::Do("LookAround", true)]);
            return;
        }
        let (clip, sound) = match (self.roll() * 5.0) as u32 {
            0 => ("HappyReaction", self.some_of(&[Sound::Happy, Sound::Chirp])),
            1 => ("CuriousReaction", self.some_of(&[Sound::Curious, Sound::Chirp])),
            2 => ("HeadTilt", Sound::Curious),
            _ => ("Meow", self.some_of(&[Sound::Soft, Sound::Happy, Sound::Curious])),
        };
        self.say(sound, true);
        self.instead([Step::Face(0.0), Step::Do(clip, false), Step::Keep("TailWag", false, 1.6)]);
    }
    fn some_of(&mut self, v: &[Sound]) -> Sound {
        self.some(v)
    }
    /// The hand stays on it, or leaves.
    pub fn petted(&mut self, on: bool) {
        if on && self.habits.clicks && matches!(self.now, Now::Rest | Now::Land) {
            self.drop_plan();
            self.now = Now::Petted;
            self.petted = 0.0;
        } else if !on && self.now == Now::Petted {
            self.now = Now::Rest;
            self.drop_plan();
            self.then([Step::Keep("Purr", true, 3.0), Step::Do("HappyReaction", false)]);
        }
    }
    /// Picked up, with its neck at this point.
    pub fn carried(&mut self, x: f32, y: f32) {
        if self.now != Now::Held {
            self.now = Now::Held;
            self.drop_plan();
            self.flight = None;
            self.say(Sound::Surprised, true);
        }
        let to = y + self.habits.size * 0.62;
        self.roll = (self.roll + (self.x - x) * 0.9).clamp(-32.0, 32.0);
        (self.x, self.y) = (x, to);
    }
    /// Put down, or dropped.
    pub fn let_go(&mut self, w: &World) {
        if self.now == Now::Held {
            self.fall(w, "Fall");
        }
    }

    // Moving through the air.

    fn gravity(&self) -> f32 {
        self.habits.size * 17.0
    }
    /// Off towards an island, high enough to look like a cat.
    fn launch(&mut self, to: Ledge, x: f32) {
        let (g, s) = (self.gravity(), self.habits.size);
        let x = to.keep(x, s);
        let far = (x - self.x).abs();
        let up = (self.y - to.y).max(0.0) + (s * 0.35 + far * 0.16).min(s * 1.7);
        let down = up - (self.y - to.y);
        let total = (2.0 * up / g).sqrt() + (2.0 * down / g).sqrt();
        self.flight = Some(Flight { vx: (x - self.x) / total, vy: -(2.0 * up * g).sqrt(), t: 0.0, total, to: Some(to.id), x, grabs: false });
        self.now = Now::Air;
        self.on = None;
    }
    fn hop(&mut self, from: Ledge, up: f32) {
        let g = self.gravity();
        let vy = (2.0 * up * g).sqrt();
        self.flight = Some(Flight { vx: 0.0, vy: -vy, t: 0.0, total: 2.0 * vy / g, to: Some(from.id), x: self.x, grabs: true });
        self.now = Now::Air;
        self.on = None;
    }
    /// It jumps after something above it.
    #[cfg(test)]
    pub(crate) fn grabs(&self) -> bool {
        self.flight.is_some_and(|f| f.grabs)
    }
    /// The ground is gone. Land on what is near, or jump up to it.
    fn fall(&mut self, w: &World, _clip: &str) {
        let s = self.habits.size;
        self.drop_plan();
        let Some(to) = nearest(&w.ledges, self.x, s) else {
            self.now = Now::Away;
            self.on = None;
            return;
        };
        let x = to.keep(self.x, s);
        if self.y > to.y - 4.0 {
            self.launch(to, x);
            return;
        }
        let total = (2.0 * (to.y - self.y) / self.gravity()).sqrt().max(0.05);
        self.flight = Some(Flight { vx: (x - self.x) / total, vy: 0.0, t: 0.0, total, to: Some(to.id), x, grabs: false });
        self.now = Now::Air;
        self.on = None;
    }

    // Time passes.

    pub fn step(&mut self, m: &Model, w: &World, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.rest.iter_mut().for_each(|r| *r = (*r - dt).max(0.0));
        self.clicks.1 -= dt;
        if self.clicks.1 < 0.0 {
            self.clicks.0 = 0;
        }
        self.awake += dt * if self.asleep() { -6.0 } else { 1.0 };
        self.awake = self.awake.max(0.0);
        self.want = Want { closed: 0.0, ..Want::default() };
        if let Some((x, left)) = self.called {
            self.called = Some((x, left - dt)).filter(|c| c.1 > 0.0);
            if self.ready() {
                self.beckon(w, x);
            }
        }
        self.watch_pointer(w, dt);
        let there = self.now != Now::Away;
        self.alpha = (self.alpha + if there { dt / 0.25 } else { -dt / 0.2 }).clamp(0.0, 1.0);

        if self.now == Now::Away {
            if let Some(l) = (!w.ledges.is_empty() && self.alpha <= 0.0).then(|| self.some(&w.ledges)) {
                // It comes down onto the bar.
                self.x = self.between(l.l, l.r);
                self.x = l.keep(self.x, self.habits.size);
                self.y = l.y - self.habits.size * 0.8;
                self.fall(w, "Fall");
                self.dir = if self.roll() < 0.5 { -1.0 } else { 1.0 };
            }
        }
        match self.now {
            Now::Away => {}
            Now::Held => {
                self.rig.play(m, "Fall", true, 0.5, 0.15);
                self.roll = ease(self.roll, 0.0, 5.0, dt);
                self.face(self.dir * 30.0, 8.0, dt);
            }
            Now::Air => self.fly(m, w, dt),
            _ => {
                if self.stand(w, dt) {
                    self.live(m, w, dt);
                }
            }
        }
        if self.now != Now::Held {
            self.roll = ease(self.roll, 0.0, 10.0, dt);
        }
        self.purring = self.now == Now::Petted || self.now == Now::Rest && self.begun.is_some() && matches!(self.plan.front(), Some(Step::Keep("Purr", ..)));
        self.look_at(w);
        self.x = if self.now == Now::Held { self.x } else { self.x.clamp(self.habits.size * 0.3, (w.w - self.habits.size * 0.3).max(self.habits.size * 0.3)) };
        let mut dice = self.dice;
        self.rig.step(m, &self.want, dt, &mut || roll(&mut dice));
        self.dice = dice;
    }

    /// Stay on the island, wherever it goes. `false` when it is no longer there.
    fn stand(&mut self, w: &World, dt: f32) -> bool {
        let s = self.habits.size;
        let here = self.on.and_then(|id| w.ledges.iter().find(|l| l.id == id)).copied();
        match here {
            Some(l) if self.x > l.l - s * 0.3 && self.x < l.r + s * 0.3 => {
                let x = l.keep(self.x, s);
                self.x = ease(self.x, x, 9.0, dt);
                // It rides on what moves a little, and goes down with gravity otherwise.
                self.y = ease(self.y, l.y, 18.0, dt);
                true
            }
            _ => {
                if self.rest[FLEE] <= 0.0 && !w.ledges.is_empty() {
                    self.rest[FLEE] = 20.0;
                    self.say(Sound::Surprised, false);
                }
                self.now = Now::Rest;
                self.fall(w, "Fall");
                false
            }
        }
    }

    fn fly(&mut self, m: &Model, w: &World, dt: f32) {
        let g = self.gravity();
        let Some(mut f) = self.flight else {
            self.now = Now::Rest;
            return;
        };
        // The island may move while the cat is on its way to it.
        let Some(to) = f.to.and_then(|id| w.ledges.iter().find(|l| l.id == id)).copied() else {
            self.fall(w, "Fall");
            return;
        };
        f.x = to.keep(f.x, self.habits.size);
        f.t += dt;
        let left = f.total - f.t;
        if left > 0.05 {
            f.vx = ease(f.vx, (f.x - self.x) / left, 14.0, dt);
        }
        self.x += f.vx * dt;
        self.y += f.vy * dt + 0.5 * g * dt * dt;
        f.vy += g * dt;
        if f.vx.abs() > 12.0 {
            self.dir = f.vx.signum();
        }
        self.face(self.dir * ALONG, 12.0, dt);
        self.want.climb = (-f.vy / (f.vx.abs() + 160.0)).atan().to_degrees().clamp(-30.0, 30.0) * 0.75;
        if f.grabs {
            // Upright, with its eyes on it, until it comes down again.
            let up = 1.0 - smooth((f.t / f.total.max(0.01) - 0.5) / 0.35);
            self.want.climb = 38.0 * up * smooth(f.t / 0.14) - 6.0 * (1.0 - up);
            self.want.grab = up > 0.5;
            self.want.look = (0.0, -12.0 * up);
        }
        let part = (f.t / f.total.max(0.01)).clamp(0.0, 1.0);
        if f.vy < 0.0 && f.t < 0.16 {
            self.rig.play(m, "JumpTakeoff", false, 1.3, 0.06);
        } else if part > 0.65 && self.rig.playing(m) != "Fall" {
            self.rig.play(m, "Fall", false, 1.0, 0.16);
        } else if part <= 0.65 {
            self.rig.play(m, "JumpAirborne", false, 0.0, 0.1);
            self.rig.set_part(part);
        }
        self.flight = Some(f);
        if f.vy > 0.0 && self.y >= to.y {
            self.y = to.y;
            self.x = f.x + (self.x - f.x).clamp(-3.0, 3.0);
            self.on = Some(to.id);
            self.flight = None;
            self.now = Now::Land;
            self.begun = None;
            self.speed = 0.0;
            self.rig.play(m, "JumpLanding", false, 1.15, 0.07);
        }
    }

    fn face(&mut self, yaw: f32, rate: f32, dt: f32) -> bool {
        self.yaw = ease(self.yaw, yaw, rate, dt);
        (self.yaw - yaw).abs() < 8.0
    }

    /// On its feet: go on with the plan, or make a new one.
    fn live(&mut self, m: &Model, w: &World, dt: f32) {
        match self.now {
            Now::Land => {
                self.face(self.dir * ALONG, 12.0, dt);
                if self.rig.over() {
                    if self.rig.playing(m) == "JumpLanding" {
                        self.rig.play(m, "Recover", false, 1.5, 0.12);
                    } else {
                        self.now = Now::Rest;
                    }
                }
                return;
            }
            Now::Petted => {
                self.petted += dt;
                self.want.sit = self.petted > 0.5;
                self.want.closed = 0.9;
                self.face(self.dir * 26.0, 7.0, dt);
                self.rig.play(m, "PettingReaction", true, 1.0, 0.3);
                return;
            }
            _ => {}
        }
        self.feel(w, dt);
        let Some(step) = self.plan.front().copied() else {
            self.in_scene = false;
            self.idle(m, dt);
            if !self.wanted && !self.make_room(w) {
                self.decide(w);
            }
            return;
        };
        let first = self.begun.is_none();
        let t = self.begun.unwrap_or(0.0) + dt;
        self.begun = Some(t);
        let s = self.habits.size;
        let mut done = false;
        if !matches!(step, Step::Go(..)) {
            self.speed = 0.0;
        }
        match step {
            Step::Do(clip, sit) => {
                if first {
                    self.rig.play(m, clip, false, 1.0, 0.22);
                    match clip {
                        "Yawn" => self.say(Sound::Yawn, false),
                        "Meow" => {
                            let s = self.some(&[Sound::Soft, Sound::Soft, Sound::Happy, Sound::Curious]);
                            self.say(s, false)
                        }
                        "CuriousReaction" => self.say(Sound::Chirp, false),
                        _ => {}
                    }
                }
                self.want.sit = sit;
                if matches!(clip, "WakeUp" | "Yawn") {
                    self.want.closed = if clip == "Yawn" { (self.rig.part() * std::f32::consts::PI).sin() * 0.7 } else { 1.0 - self.rig.part() };
                }
                self.face(self.dir * if matches!(clip, "Stretch" | "PawSwipe" | "Play") { ALONG } else { ASIDE }, 6.0, dt);
                done = self.rig.over();
            }
            Step::Keep(clip, sit, secs) => {
                self.rig.play(m, clip, true, 1.0, 0.35);
                self.want.sit = sit;
                if clip == "Purr" {
                    self.want.closed = 0.8;
                }
                self.face(self.dir * if sit { 38.0 } else { ASIDE }, 5.0, dt);
                done = t > secs;
            }
            Step::Turn(dir) => {
                self.dir = dir;
                self.idle_clip(m);
                done = self.face(dir * ASIDE, 9.0, dt) || t > 0.8;
            }
            Step::Wait => {
                self.idle(m, dt);
                done = t > 25.0;
            }
            Step::Eat(secs) => {
                self.want.eat = t > 0.2;
                self.want.closed = 0.25;
                self.idle_clip(m);
                self.face(self.dir * ALONG, 7.0, dt);
                done = t > secs;
            }
            Step::Wave(secs) => {
                self.want.sit = true;
                self.want.wave = t < secs - 0.4;
                self.idle_clip(m);
                self.face(self.dir * 8.0, 7.0, dt);
                done = t > secs;
            }
            Step::Face(yaw) => {
                let ok = self.face(self.dir * yaw.max(18.0), 9.0, dt);
                self.idle_clip(m);
                done = ok || t > 0.8;
            }
            Step::Go(x, run, clip) => {
                let Some(l) = self.on.and_then(|id| w.ledges.iter().find(|l| l.id == id)) else { return };
                let to = l.keep(x, s);
                let left = to - self.x;
                if left.abs() < 1.5 {
                    self.speed = 0.0;
                    done = true;
                } else {
                    let turn = self.dir != left.signum();
                    self.dir = left.signum();
                    let sees = self.yaw * self.dir;
                    self.face(self.dir * ALONG, if run { 14.0 } else { 8.0 }, dt);
                    if turn && sees < 0.0 && (self.yaw - self.dir * ALONG).abs() > 60.0 {
                        self.rig.play(m, if self.dir > 0.0 { "TurnLeft" } else { "TurnRight" }, false, 1.6, 0.12);
                    }
                    if sees > 25.0 {
                        let top = self.habits.speed * if run { 3.1 * self.hurry } else { 1.0 };
                        // Slower before it stops, but it does get there.
                        let near = (left.abs() / (s * if run { 0.9 } else { 0.35 })).clamp(0.25, 1.0);
                        self.speed = ease(self.speed, top * near, 7.0, dt);
                        let go = (self.speed * dt).min(left.abs());
                        self.x += go * self.dir;
                        let turned = self.yaw.to_radians().sin().abs().max(0.4);
                        self.want.step = go * TALL / s / turned;
                        self.want.walking = true;
                        self.want.running = run && self.speed > self.habits.speed * 1.5;
                        self.rig.play(m, clip, true, (self.speed / self.habits.speed / if run { 2.4 } else { 1.0 }).clamp(0.5, 1.6), 0.2);
                    } else {
                        // It steps on the spot while it turns.
                        self.want.walking = true;
                        self.want.step = dt * 0.8;
                    }
                }
                done |= t > 60.0;
            }
            Step::Leap(id, x) => {
                let Some(to) = w.ledges.iter().find(|l| l.id == id).copied().filter(|_| self.habits.may_jump) else {
                    self.drop_plan();
                    return;
                };
                if first {
                    self.dir = if x < self.x { -1.0 } else { 1.0 };
                    self.rig.play(m, "JumpAnticipation", false, 1.0, 0.12);
                    self.now = Now::Crouch;
                }
                self.want.look = (0.0, -8.0);
                let ok = self.face(self.dir * ALONG, 12.0, dt);
                if self.rig.over() && ok {
                    self.plan.pop_front();
                    self.begun = None;
                    self.launch(to, x);
                    return;
                }
            }
            Step::Hop(up) => {
                let Some(from) = self.on.and_then(|id| w.ledges.iter().find(|l| l.id == id)).copied() else { return };
                if first {
                    self.rig.play(m, "JumpAnticipation", false, 1.25, 0.1);
                    self.now = Now::Crouch;
                }
                self.want.look = (0.0, -26.0);
                self.face(self.dir * ALONG, 12.0, dt);
                if self.rig.over() {
                    self.plan.pop_front();
                    self.begun = None;
                    self.hop(from, up);
                    return;
                }
            }
            Step::Sleep(secs) => {
                self.want.curl = true;
                self.want.closed = if t > 0.7 { 1.0 } else { 0.4 };
                self.face(self.dir * 50.0, 4.0, dt);
                if first {
                    self.rig.play(m, "LieDown", false, 1.0, 0.3);
                } else if self.rig.over() {
                    self.rig.play(m, "Sleep", true, 1.0, 0.5);
                }
                let gone = self.habits.cursor && w.idle > 170.0;
                if self.slept_for_user && w.idle < 4.0 && t > 3.0 {
                    done = true;
                } else {
                    done = t > secs && !gone;
                }
                if done {
                    self.slept_for_user = false;
                    self.awake = 0.0;
                    self.plan.pop_front();
                    self.begun = None;
                    self.then([Step::Do("WakeUp", false)]);
                    let more = self.roll();
                    if more < 0.6 {
                        self.then([Step::Do("Stretch", false)]);
                    }
                    if more > 0.3 {
                        self.then([Step::Do("Yawn", true)]);
                    }
                    return;
                }
            }
        }
        if self.now == Now::Crouch && !matches!(step, Step::Leap(..) | Step::Hop(_)) {
            self.now = Now::Rest;
        }
        if done {
            self.plan.pop_front();
            self.begun = None;
        }
    }
    fn idle_clip(&mut self, m: &Model) {
        self.rig.play(m, "Idle", true, 1.0, 0.3);
    }
    fn idle(&mut self, m: &Model, dt: f32) {
        self.speed = 0.0;
        self.idle_clip(m);
        self.face(self.dir * ASIDE, 5.0, dt);
    }

    /// Look at the pointer when it is near, and follow it with the head.
    fn look_at(&mut self, w: &World) {
        if !matches!(self.now, Now::Rest | Now::Land) || self.asleep() || self.want.eat || matches!(self.plan.front(), Some(Step::Wave(_))) {
            return;
        }
        let Some((cx, cy)) = w.toy.or(w.cursor.filter(|_| self.habits.cursor)) else { return };
        let s = self.habits.size;
        let (dx, dy) = (cx - self.x, self.y - s * 0.62 - cy);
        let far = dx.hypot(dy);
        if far > s * 4.5 {
            return;
        }
        let k = 1.0 - smooth((far / s - 3.0) / 1.5);
        let (sy, cyaw) = self.yaw.to_radians().sin_cos();
        let deep = s * 0.9;
        let (side, ahead) = (dx * cyaw - deep * sy, dx * sy + deep * cyaw);
        let yaw = side.atan2(ahead).to_degrees().clamp(-58.0, 58.0);
        let pitch = -dy.atan2(side.hypot(ahead)).to_degrees().clamp(-22.0, 34.0);
        self.want.look = (yaw * k, pitch * k);
    }

    fn watch_pointer(&mut self, w: &World, dt: f32) {
        let was = std::mem::replace(&mut self.pointer, w.cursor);
        let went = match (was, w.cursor) {
            (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1),
            _ => 0.0,
        };
        self.speeding = ease(self.speeding, went / dt.max(0.005), 6.0, dt);
        if !self.habits.cursor {
            return;
        }
        let Some((cx, cy)) = w.cursor else { return };
        let s = self.habits.size;
        // A hand that goes to and fro over it, without a button.
        if self.nearness(cx, cy) < 0.8 && went > 0.0 {
            self.stroke = (self.stroke.0 + went, 0.5);
        }
        self.stroke.1 -= dt;
        if self.stroke.1 < 0.0 {
            self.stroke.0 = 0.0;
        }
        let meal = self.plan.iter().any(|s| matches!(s, Step::Eat(_) | Step::Wave(_)));
        // The laser is what they are after already.
        let meal = meal || w.toy == w.cursor;
        if self.now != Now::Rest || self.asleep() || w.idle > 20.0 || meal {
            return;
        }
        if self.stroke.0 > s * 3.2 && self.habits.clicks && !self.purring {
            self.stroke.0 = 0.0;
            self.instead([Step::Keep("Purr", true, 3.5)]);
            return;
        }
        if self.plan.iter().any(|p| matches!(p, Step::Leap(..))) {
            return;
        }
        let (dx, up) = (cx - self.x, self.y - cy);
        let near = dx.abs() < s * 1.3 && (-s * 0.1..s * 1.7).contains(&up) && self.nearness(cx, cy) > 0.55;
        if near && self.rest[SWIPE] <= 0.0 && self.speeding > 40.0 {
            let again = match self.habits.mood {
                Mood::Calm => 40.0,
                Mood::Normal => 18.0,
                Mood::Playful => 8.0,
            };
            self.rest[SWIPE] = again * self.between(0.7, 1.6);
            self.dir = if dx < 0.0 { -1.0 } else { 1.0 };
            let clip = if self.roll() < 0.7 { "PawSwipe" } else { "Play" };
            self.instead([Step::Do(clip, false), Step::Do(clip, false)]);
            return;
        }
        let chases = self.habits.mood != Mood::Calm && self.rest[CHASE] <= 0.0 && self.speeding > 260.0;
        if chases && dx.abs() > s * 1.2 && dx.abs() < s * 6.0 && up > -s * 0.6 && up < s * 2.5 {
            self.rest[CHASE] = self.between(25.0, 70.0) * if self.habits.mood == Mood::Playful { 0.5 } else { 1.0 };
            self.instead([Step::Go(cx - s * 0.6 * dx.signum(), true, "ChaseCursor"), Step::Do("PawSwipe", false)]);
            return;
        }
        if dx.abs() < s * 2.2 && (0.0..s * 3.0).contains(&up) && self.rest[NOTICE] <= 0.0 && self.plan.is_empty() {
            self.rest[NOTICE] = self.between(20.0, 50.0);
            if dx.abs() > s * 0.3 {
                self.dir = dx.signum();
            }
            let clip = self.some(&["CuriousReaction", "HeadTilt", "Sniff"]);
            self.instead([Step::Do(clip, false), Step::Keep("Idle", true, 3.0)]);
        }
    }

    /// Something about the computer that a cat would notice.
    fn feel(&mut self, w: &World, dt: f32) {
        if self.plan.iter().any(|p| matches!(p, Step::Leap(..) | Step::Wave(_))) {
            return;
        }
        // Nobody is here, so there is nothing to stay up for.
        if w.idle > 180.0 && !self.asleep() && !self.plan.iter().any(|p| matches!(p, Step::Sleep(_))) {
            self.slept_for_user = true;
            self.drop_plan();
            self.then([Step::Do("Yawn", true), Step::Sleep(60.0)]);
            return;
        }
        let was = std::mem::replace(&mut self.plugged, w.plugged);
        if !self.habits.system {
            return;
        }
        if was == Some(false) && w.plugged == Some(true) && self.rest[CHARGE] <= 0.0 {
            self.rest[CHARGE] = 60.0;
            self.say(Sound::Happy, true);
            self.instead([Step::Do("HappyReaction", false), Step::Keep("TailWag", false, 2.5)]);
            return;
        }
        self.busy = if w.cpu > 0.9 { self.busy + dt } else { (self.busy - dt * 2.0).max(0.0) };
        if self.busy > 8.0 && self.rest[HOT] <= 0.0 && !self.asleep() {
            self.rest[HOT] = self.between(420.0, 700.0);
            self.busy = 0.0;
            self.say(Sound::Surprised, false);
            // Startled by the fan, and then too warm for anything but lying down.
            self.instead([Step::Do("StartledReaction", false), Step::Do("SurprisedReaction", false), Step::Do("LookAround", false), Step::Do("Yawn", true), Step::Sleep(18.0)]);
            return;
        }
        if w.memory > 0.92 && self.rest[FULL] <= 0.0 && !self.asleep() {
            self.rest[FULL] = self.between(480.0, 800.0);
            let (x, s) = (self.x, self.habits.size);
            self.instead([Step::Do("TailFlick", false), Step::Go(x - s * 1.6, true, "Run"), Step::Do("LookAround", false), Step::Go(x + s * 1.6, true, "Run"), Step::Do("TailFlick", true)]);
            return;
        }
        if (5.0..9.5).contains(&w.hour) && self.morning != w.day && !self.asleep() {
            self.morning = w.day;
            self.instead([Step::Do("Yawn", true), Step::Do("Stretch", false), Step::Do("Meow", false)]);
        }
    }

    /// Two cats do not stand in one place.
    fn make_room(&mut self, w: &World) -> bool {
        let s = self.habits.size;
        let Some(f) = w.friend.filter(|f| f.on == self.on && (f.x - self.x).abs() < s * 0.8) else { return false };
        if self.rest[ROOM] > 0.0 {
            return false;
        }
        self.rest[ROOM] = 3.0;
        let Some(l) = w.ledges.iter().find(|l| Some(l.id) == self.on) else { return false };
        let (a, b) = l.room(s);
        let near = if self.x < f.x { -1.0 } else { 1.0 };
        let spot = [near, -near].map(|d| f.x + d * s * 1.15).into_iter().find(|x| (a..=b).contains(x));
        if let Some(x) = spot {
            self.then([Step::Go(x, false, "Walk")]);
            return true;
        }
        let others = self.others(w);
        if others.is_empty() {
            return false;
        }
        let to = nearest(&others, self.x, s).unwrap();
        self.travel(w, to);
        true
    }

    /// Nothing is planned. What now?
    fn decide(&mut self, w: &World) {
        let night = self.habits.system && !(6.0..22.0).contains(&w.hour);
        let weak = self.habits.system && w.battery_low;
        let (still, lively) = match self.habits.mood {
            Mood::Calm => (1.7, 0.45),
            Mood::Normal => (1.0, 1.0),
            Mood::Playful => (0.6, 1.9),
        };
        let (still, lively) = (still / self.habits.temper.sqrt(), lively * self.habits.temper);
        let lively = lively * if weak { 0.3 } else { 1.0 } * if night { 0.6 } else { 1.0 };
        // The longer it has been up, the more a nap appeals.
        let tired = (self.awake / 240.0).min(3.0) * if night { 3.0 } else { 1.0 } * if weak { 2.0 } else { 1.0 };
        let others = self.others(w);
        let kinds = [
            (0u8, 5.0 * lively),                                                         // walk
            (1, 1.1 * lively),                                                           // run
            (2, if others.is_empty() { 0.0 } else { 9.0 * self.habits.jumps * lively }), // another island
            (3, 3.0 * still),                                                            // sit
            (4, 2.6 * still),                                                            // wash
            (5, 1.0),                                                                    // stretch
            (6, 0.8 + tired),                                                            // yawn
            (7, 2.0),                                                                    // look around
            (8, 1.6),                                                                    // sniff
            (9, 1.1 * lively),                                                           // roll or play
            (10, 0.55),                                                                  // meow
            (11, 1.6),                                                                   // tail, ears
            (12, 2.2 * tired * still),                                                   // sleep
        ];
        let weight = |k: &(u8, f32)| if self.recent.contains(&k.0) { k.1 * 0.12 } else { k.1 };
        let total: f32 = kinds.iter().map(weight).sum();
        let mut at = roll(&mut self.dice) * total;
        let pick = kinds.iter().find(|k| {
            at -= if self.recent.contains(&k.0) { k.1 * 0.12 } else { k.1 };
            at <= 0.0
        });
        let kind = pick.map_or(3, |k| k.0);
        self.recent.push_back(kind);
        if self.recent.len() > 3 {
            self.recent.pop_front();
        }
        // A breath before the next thing, longer for a calm one.
        let pause = self.between(0.8, 3.6) * still / if self.habits.mood == Mood::Playful { 1.5 } else { 1.0 };
        self.then([Step::Keep("Idle", false, pause)]);
        let here = self.on.and_then(|id| w.ledges.iter().find(|l| l.id == id)).copied();
        let s = self.habits.size;
        let (l, r) = here.map_or((self.x, self.x), |l| l.room(s));
        match kind {
            0 | 1 => {
                let mut x = self.between(l, r);
                if (x - self.x).abs() < s * 0.6 {
                    x = if self.x - l > r - self.x { l } else { r };
                }
                let clip = if kind == 1 { "Run" } else { self.some(&["Walk", "Walk", "Explore"]) };
                if (x - self.x).abs() > s * 0.25 {
                    self.then([Step::Go(x, kind == 1, clip)]);
                } else {
                    self.then([Step::Do("LookAround", false)]);
                }
                if kind == 1 {
                    let back = self.between(l, r);
                    self.then([Step::Go(back, true, "Run"), Step::Do("Play", false)]);
                }
            }
            2 => {
                let to = self.some(&others);
                self.travel(w, to);
            }
            3 => {
                let secs = self.between(4.0, 12.0) * still;
                self.then([Step::Do("Sit", true), Step::Keep("Idle", true, secs)]);
            }
            4 => {
                let one = self.some(&["LickPaw", "Groom", "ScratchEar"]);
                let two = self.some(&["LickPaw", "Groom", "LickPaw"]);
                self.then([Step::Do(one, true), Step::Do(two, true), Step::Do(two, true), Step::Keep("Idle", true, 2.0)]);
            }
            5 => self.then([Step::Do("Stretch", false)]),
            6 => self.then([Step::Do("Yawn", true)]),
            7 => self.then([Step::Do("LookAround", true)]),
            8 => {
                let x = self.x + self.dir * s * 0.7;
                self.then([Step::Do("Sniff", false), Step::Go(x, false, "Explore"), Step::Do("Sniff", false)]);
            }
            9 => {
                let clip = self.some(&["RollOver", "Play"]);
                self.then([Step::Do(clip, false), Step::Do("HappyReaction", false)]);
            }
            10 => self.then([Step::Do("Meow", false), Step::Do("HeadTilt", false)]),
            11 => {
                let sit = self.roll() < 0.5;
                let clip = self.some(&["TailWag", "TailWag", "Idle"]);
                self.then([Step::Do("EarTwitch", sit), Step::Keep(clip, sit, 3.0), Step::Do("TailFlick", sit)]);
            }
            _ => {
                let secs = self.between(35.0, 90.0) * still * if night { 2.5 } else { 1.0 };
                self.then([Step::Do("Yawn", true), Step::Sleep(secs)]);
            }
        }
    }

    /// The islands it could go to.
    fn others(&self, w: &World) -> Vec<Ledge> {
        if !self.habits.may_jump || self.habits.jumps <= 0.0 {
            return vec![];
        }
        w.ledges.iter().filter(|l| Some(l.id) != self.on).copied().collect()
    }
    /// From island to island, without leaving one out.
    fn travel(&mut self, w: &World, to: Ledge) {
        let run = self.roll() < 0.3;
        self.path(w, to, run);
        let x = self.between(to.l, to.r);
        self.then([Step::Go(x, false, "Walk"), Step::Do("LookAround", false)]);
    }
    /// The steps and leaps to an island.
    fn path(&mut self, w: &World, to: Ledge, run: bool) {
        let s = self.habits.size;
        let mut row = w.ledges.clone();
        row.sort_by(|a, b| a.l.total_cmp(&b.l));
        let find = |id: Option<u32>| row.iter().position(|l| Some(l.id) == id);
        let (Some(mut a), Some(b)) = (find(self.on), find(Some(to.id))) else { return };
        while a != b {
            let n = if b > a { a + 1 } else { a - 1 };
            let (from, next, right) = (row[a], row[n], b > a);
            let (fl, fr) = from.room(s);
            let (nl, nr) = next.room(s);
            let edge = if right { fr } else { fl };
            let land = if right { (nl + s * 0.35).min(nr) } else { (nr - s * 0.35).max(nl) };
            self.then([Step::Go(edge, run, if run { "Run" } else { "Walk" }), Step::Leap(next.id, land)]);
            a = n;
        }
    }

    pub fn look(&self, m: &Model, w: &World) -> Look {
        let ground = self.on.or(self.flight.and_then(|f| f.to)).and_then(|id| w.ledges.iter().find(|l| l.id == id));
        let over = ground.filter(|l| self.now != Now::Held && self.x > l.l - 2.0 && self.x < l.r + 2.0);
        let high = over.map(|l| ((l.y - self.y) * TALL / self.habits.size).max(0.0));
        let clip = self.rig.playing(m);
        let free = matches!(self.now, Now::Air | Now::Held) || matches!(clip, "StartledReaction" | "SurprisedReaction");
        Look { pose: self.rig.pose(m, &self.want), x: self.x, y: self.y, yaw: self.yaw, roll: self.roll, alpha: self.alpha, high, settle: !free, closed: self.rig.lids() }
    }
    /// For pictures and tests: what the body is doing.
    pub fn doing<'m>(&self, m: &'m Model) -> &'m str {
        self.rig.playing(m)
    }
}

pub(crate) fn roll(dice: &mut u64) -> f32 {
    *dice ^= *dice << 13;
    *dice ^= *dice >> 7;
    *dice ^= *dice << 17;
    (*dice >> 40) as f32 / (1u64 << 24) as f32
}

fn nearest(v: &[Ledge], x: f32, size: f32) -> Option<Ledge> {
    v.iter().min_by(|a, b| (a.keep(x, size) - x).abs().total_cmp(&(b.keep(x, size) - x).abs())).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn model() -> &'static Model {
        static M: std::sync::OnceLock<Model> = std::sync::OnceLock::new();
        M.get_or_init(|| Model::read(crate::GLB).unwrap())
    }
    fn world() -> World {
        let l = |id, l, r| Ledge { id, l, r, y: 1000.0 };
        World { ledges: vec![l(1, 20.0, 210.0), l(2, 420.0, 640.0), l(3, 655.0, 1200.0), l(4, 1210.0, 1260.0), l(5, 1500.0, 1900.0)], w: 1920.0, hour: 13.0, ..World::default() }
    }
    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn it_lives_for_an_hour_without_leaving_the_islands() {
        let (m, mut w) = (model(), world());
        let habits = Habits { mood: Mood::Playful, jumps: 1.0, ..Habits::default() };
        let mut b = Brain::new(m, habits, 7);
        let (mut on, mut clips, mut talk) = (HashSet::new(), HashSet::new(), 0);
        for i in 0..30 * 3600 {
            w.idle = if (30 * 1800..30 * 2200).contains(&i) { 500.0 } else { 0.0 };
            b.step(m, &w, DT);
            clips.insert(b.doing(m));
            talk += b.sounds().len();
            assert!(b.x.is_finite() && (0.0..=1920.0).contains(&b.x) && b.y < 1001.0 && b.y > 700.0, "{i}: {} {}", b.x, b.y);
            if let Some(id) = b.on.filter(|_| i > 60) {
                on.insert(id);
                let l = w.ledges.iter().find(|l| l.id == id).unwrap();
                assert!(b.x >= l.l && b.x <= l.r && (b.y - l.y).abs() < 2.0, "{i}: beside the island");
            }
        }
        assert_eq!(on.len(), 5, "went to {on:?}");
        assert!(clips.len() > 25, "only {clips:?}");
        assert!((5..70).contains(&talk), "{talk} sounds in an hour");
    }

    #[test]
    fn it_sleeps_when_nobody_is_there_and_wakes_with_them() {
        let (m, mut w) = (model(), world());
        let mut b = Brain::new(m, Habits::default(), 3);
        let run = |b: &mut Brain, w: &World, secs: u32| (0..secs * 30).for_each(|_| b.step(m, w, DT));
        run(&mut b, &w, 5);
        w.idle = 400.0;
        run(&mut b, &w, 60);
        assert!(b.asleep());
        assert_eq!(b.pace(), Pace::Asleep);
        run(&mut b, &w, 600);
        assert!(b.asleep());
        w.idle = 0.0;
        run(&mut b, &w, 2);
        assert!(!b.asleep());
    }

    #[test]
    fn islands_that_go_away_or_move() {
        let (m, mut w) = (model(), world());
        let mut b = Brain::new(m, Habits::default(), 5);
        let run = |b: &mut Brain, w: &World, secs: f32| (0..(secs * 30.0) as u32).for_each(|_| b.step(m, w, DT));
        run(&mut b, &w, 4.0);
        let was = b.on.unwrap();
        w.ledges.retain(|l| l.id != was);
        run(&mut b, &w, 3.0);
        assert!(b.on.is_some_and(|id| id != was), "it is on another island");
        for l in &mut w.ledges {
            l.y = 60.0;
        }
        run(&mut b, &w, 3.0);
        assert!((b.y - 60.0).abs() < 1.0 || b.now == Now::Air);
        w.ledges.clear();
        run(&mut b, &w, 2.0);
        assert_eq!(b.pace(), Pace::Away);
        w = world();
        run(&mut b, &w, 3.0);
        assert!(b.on.is_some() && b.look(m, &w).alpha == 1.0);
    }

    #[test]
    fn it_answers_the_hand() {
        let (m, w) = (model(), world());
        let mut b = Brain::new(m, Habits::default(), 9);
        let run = |b: &mut Brain, secs: f32| (0..(secs * 30.0) as u32).for_each(|_| b.step(m, &w, DT));
        run(&mut b, 4.0);
        b.sounds();
        while b.now != Now::Rest {
            run(&mut b, 0.1);
        }
        b.clicked();
        assert_eq!(b.sounds().len(), 1);
        b.petted(true);
        run(&mut b, 1.0);
        assert!(b.purring());
        b.petted(false);
        run(&mut b, 6.0);
        assert!(!b.purring());
        // Carried over the desktop and dropped, it comes back to the bar.
        b.carried(300.0, 200.0);
        run(&mut b, 0.5);
        assert!(b.held() && b.look(m, &w).high.is_none());
        b.let_go(&w);
        run(&mut b, 3.0);
        assert!(b.on.is_some() && (b.y - 1000.0).abs() < 1.0);
    }

    #[test]
    fn it_does_as_the_settings_say() {
        let (m, w) = (model(), world());
        let mut b = Brain::new(m, Habits { may_jump: false, clicks: false, ..Habits::default() }, 11);
        (0..100).for_each(|_| b.step(m, &w, DT));
        let on = b.on;
        for _ in 0..30 * 900 {
            b.step(m, &w, DT);
            assert_eq!(b.on, on);
        }
        b.sounds();
        b.clicked();
        assert!(b.sounds().is_empty());
    }

    #[test]
    fn it_feels_the_computer() {
        let (m, mut w) = (model(), world());
        let seen = |b: &mut Brain, w: &World, clip: &str| {
            (0..30 * 25).any(|_| {
                b.step(m, w, DT);
                b.doing(m) == clip
            })
        };
        let mut b = Brain::new(m, Habits::default(), 21);
        w.plugged = Some(false);
        assert!(!seen(&mut b, &w, "StartledReaction"));
        w.plugged = Some(true);
        assert!(seen(&mut b, &w, "HappyReaction"));
        let mut b = Brain::new(m, Habits::default(), 22);
        w.cpu = 1.0;
        assert!(seen(&mut b, &w, "StartledReaction") || seen(&mut b, &w, "StartledReaction") || seen(&mut b, &w, "StartledReaction"));
        let mut b = Brain::new(m, Habits { system: false, ..Habits::default() }, 22);
        assert!(!seen(&mut b, &w, "StartledReaction") && !seen(&mut b, &w, "StartledReaction") && !seen(&mut b, &w, "StartledReaction"));
        let mut b = Brain::new(m, Habits::default(), 23);
        (w.cpu, w.hour, w.day) = (0.0, 7.0, 5);
        assert!(seen(&mut b, &w, "Stretch"));
    }
}
