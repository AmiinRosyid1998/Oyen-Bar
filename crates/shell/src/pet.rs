//! Oyen on the bar: brings together the cat, the islands it walks on, its picture and its voice.
//! There is one of it, with one small surface, on one screen at a time. Its pictures are asked for one by
//! one from a clock of its own, so nothing runs when it is asleep on a dark screen, or switched off.
use crate::app::App;
use crate::input::Grab;
use crate::jobs::{Link, Msg};
use crate::overlay::{Overlay, Side};
use smooth_compose::painter::{Align, TextStyle};
use smooth_compose::{Gfx, Layer};
use smooth_core::config::{self, Config, Edge, PetMood, PetPerformance};
use smooth_core::rect;
use smooth_core::usage::Turn;
use smooth_pet::brain::{beside, Brain, Friend, Habits, Ledge, Mood, Pace, World, TALL};
use smooth_pet::draw::{Canvas, View};
use smooth_pet::duet::Duet;
use smooth_pet::model::{Mesh, Model};
use smooth_pet::sound::Sound;
use smooth_pet::talk::{self, About};
use smooth_pet::toys::{zed, Bowl, Laser, News, Picture, Toys};
use smooth_platform::util;
use smooth_platform::voice;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{h, Result, HSTRING};
use windows::UI::Composition::{AnimationIterationBehavior, ContainerVisual};
use windows_numerics::Vector3;

pub enum PetMsg {
    /// The model has been read.
    Here(Box<Model>),
    /// The body with all its points, for a large cat.
    Fine(Box<Mesh>),
    /// Time for the next picture.
    Beat,
}

/// The whole width of a screen, for when there are no islands on it to walk on.
const FLOOR: u32 = u32::MAX;
/// How long a finger rests on it before it counts as petting.
const PETTING: Duration = Duration::from_millis(320);
/// How far it is pulled before it lets itself be picked up.
const LIFT: f32 = 9.0;

/// A finger on a cat.
pub struct Finger {
    /// Which of them.
    pub who: usize,
    pub from: (f32, f32),
    pub since: Instant,
    pub button: crate::win::Button,
    pub petting: bool,
    pub carrying: bool,
}

/// One of them.
struct Cat {
    brain: Brain,
    /// It has a coat of its own; Oyen has the one in the model.
    mochi: bool,
    /// The body, as fine as its size on the screen asks for, and that size.
    mesh: Option<(f32, Mesh)>,
    canvas: Canvas,
    /// What the canvas is to show next.
    frame: Option<Frame>,
    /// Where it stands on the screen and how high it is there, which is not where it lives when it has grown.
    seen: (f32, f32),
    layer: Option<Layer>,
    /// The window its picture is in.
    home: isize,
    drawn: Instant,
    /// Boxes of the last picture that are cat, in pixels of the screen it is on.
    solid: Vec<(i32, i32, i32, i32)>,
    zzz: Option<Zzz>,
}

/// How well the cats are drawn.
struct Detail<'a> {
    /// Rays for a point, in each direction.
    fine: usize,
    /// The tallest picture of a cat. A larger one is stretched.
    most: f32,
    body: &'a Mesh,
}

/// A picture that is to be drawn, and where it goes: its corner, how much it is enlarged, how clear it is.
struct Frame {
    pose: smooth_pet::model::Pose,
    view: View,
    at: (f32, f32),
    zoom: f32,
    alpha: f32,
}
/// How far a cat has grown, 0–1, and how high and where it is then.
#[derive(Clone, Copy)]
struct Large {
    part: f32,
    size: f32,
    x: f32,
}
/// Of the height of the screen.
const LARGE: f32 = 0.40;
/// Higher pictures than this are enlarged by the compositor. Less when the computer is busy.
const DRAWN: (f32, f32) = (340.0, 260.0);

/// The ball in a hand, and how fast that goes.
pub struct Throw {
    at: (f32, f32),
    when: Instant,
    speed: (f32, f32),
    moved: bool,
}
impl Throw {
    pub fn new(x: f32, y: f32) -> Throw {
        Throw { at: (x, y), when: Instant::now(), speed: (0.0, 0.0), moved: false }
    }
}

/// A picture that is put somewhere, and can be taken away.
#[derive(Default)]
struct Thing(Option<Layer>);
impl Thing {
    fn off(&mut self) {
        if let Some(l) = self.0.take() {
            if let Ok(p) = l.visual.Parent() {
                let _ = p.Children().and_then(|c| c.Remove(&l.visual));
            }
        }
    }
    fn layer(&mut self, gfx: &Rc<Gfx>, s: &Overlay) -> Result<&Layer> {
        if self.0.is_none() {
            let l = gfx.layer()?;
            s.pets.Children()?.InsertAtTop(&l.visual)?;
            self.0 = Some(l);
        }
        Ok(self.0.as_ref().unwrap())
    }
    /// `x`, `y`: its left upper corner in pixels.
    fn show(&mut self, gfx: &Rc<Gfx>, s: &Overlay, p: &Picture, (x, y): (f32, f32), alpha: f32) -> Result<()> {
        let l = self.layer(gfx, s)?;
        l.paint(p.w as f32, p.h as f32, 1.0, |d| d.raw(p.w as u32, p.h as u32, &p.px))?;
        l.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        l.visual.SetOpacity(alpha)
    }
}

/// Three letters that rise from a sleeping cat. The compositor moves them, so they cost no pictures.
struct Zzz {
    all: ContainerVisual,
    _letters: Vec<Layer>,
}
impl Zzz {
    const EVERY: f32 = 3.6;
    fn new(gfx: &Rc<Gfx>, s: &Overlay, size: f32) -> Result<Zzz> {
        let c = &gfx.compositor;
        let all = c.CreateContainerVisual()?;
        let mut letters = vec![];
        for i in 0..3 {
            let l = gfx.layer()?;
            let p = zed(size * 0.23);
            l.paint(p.w as f32, p.h as f32, 1.0, |d| d.raw(p.w as u32, p.h as u32, &p.px))?;
            l.visual.SetOpacity(0.0)?;
            let half = p.w as f32 / 2.0;
            l.visual.SetCenterPoint(Vector3 { X: half, Y: half, Z: 0.0 })?;
            let line = c.CreateLinearEasingFunction()?;
            let run = |name: &HSTRING, keys: &[(f32, f32)]| -> Result<()> {
                let a = c.CreateScalarKeyFrameAnimation()?;
                for (at, v) in keys {
                    a.InsertKeyFrameWithEasingFunction(*at, *v, &line)?;
                }
                a.SetDuration(windows::Foundation::TimeSpan { Duration: (Self::EVERY * 1e7) as i64 })?;
                a.SetDelayTime(windows::Foundation::TimeSpan { Duration: (Self::EVERY / 3.0 * i as f32 * 1e7) as i64 })?;
                a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                l.visual.StartAnimation(name, &a)
            };
            let up = size * 0.62;
            run(h!("Offset.Y"), &[(0.0, -half), (1.0, -half - up)])?;
            // It sways on its way.
            run(h!("Offset.X"), &[(0.0, -half), (0.35, -half + size * 0.13), (0.7, -half + size * 0.10), (1.0, -half + size * 0.24)])?;
            run(h!("Scale.X"), &[(0.0, 0.45), (1.0, 1.0)])?;
            run(h!("Scale.Y"), &[(0.0, 0.45), (1.0, 1.0)])?;
            run(h!("Opacity"), &[(0.0, 0.0), (0.16, 1.0), (0.62, 0.95), (1.0, 0.0)])?;
            all.Children()?.InsertAtTop(&l.visual)?;
            letters.push(l);
        }
        s.pets.Children()?.InsertAtTop(&all)?;
        Ok(Zzz { all, _letters: letters })
    }
}
impl Drop for Zzz {
    fn drop(&mut self) {
        if let Ok(p) = self.all.Parent() {
            let _ = p.Children().and_then(|c| c.Remove(&self.all));
        }
    }
}

/// What one of them says, for as long as it takes to read.
struct Bubble {
    who: usize,
    text: String,
    age: f32,
    picture: Thing,
    /// Where its tail was painted.
    tail: f32,
    /// How many times as large as usual.
    f: f32,
}
const SAID: f32 = 4.6;
/// How far the light of the laser reaches.
const GLOW: f32 = 11.0;
/// How long after its time a break is still worth a word, in minutes.
const LATE: f32 = 10.0;
/// Between two times they start to talk by themselves.
const HUSH: f32 = 3600.0;

/// Oyen, and Mochi if she is wanted, with what they share.
pub struct Pet {
    model: Box<Model>,
    cats: Vec<Cat>,
    duet: Duet,
    last: Instant,
    voice: Option<Sender<voice::Cmd>>,
    clips: HashMap<(bool, Sound), voice::Samples>,
    humming: Option<bool>,
    spoke: Instant,
    toys: Toys,
    /// Pictures of the ball and of the bowl, with what the bowl's shows and the window they are in.
    ball: Thing,
    laser: Thing,
    bowl: Thing,
    /// Its near side, in front of the cats.
    brim: Thing,
    filled: Option<u32>,
    home: isize,
    say: std::collections::VecDeque<(f32, usize, String)>,
    bubble: Option<Bubble>,
    /// Seconds until they may talk again, and since the user was last away.
    hush: f32,
    away: bool,
    fresh: f32,
    low: bool,
    speak_soon: bool,
    /// The language in the settings.
    chosen: String,
    /// Something about a limit that they have not told yet, and since when.
    limit: Option<(String, Turn, Instant)>,
    /// What they have announced today: the day, the minute, and whether it was the time to go home.
    told: Vec<(i64, u16, bool)>,
    /// What they say once they are there: whether it is time to go home, and the time.
    calling: Option<(bool, String)>,
    /// They are there and wave, and how far they have grown, 0–1.
    there: bool,
    grown: f32,
    /// What a large cat is drawn from, while there is one.
    fine: Option<Box<Mesh>>,
    fetching: bool,
    dice: u64,
}
/// Mochi speaks this much higher.
const HIGHER: f32 = 1.2;

/// Wakes the interface once for every time it is asked to.
pub fn clock(link: &Link) -> Sender<Duration> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    let (tx, rx) = channel::<Duration>();
    let link = link.clone();
    util::thread("pet clock", move || unsafe {
        // An ordinary timer is late by up to half a picture.
        let t = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok();
        while let Ok(d) = rx.recv() {
            let due = -(d.as_nanos() as i64 / 100).max(1);
            match t {
                Some(t) if SetWaitableTimer(t, &due, 0, None, None, false).is_ok() => {
                    WaitForSingleObject(t, INFINITE);
                }
                _ => std::thread::sleep(d),
            }
            link.send(Msg::Pet(PetMsg::Beat));
        }
        if let Some(t) = t {
            let _ = CloseHandle(t);
        }
    });
    tx
}
/// Read the model without holding anything up.
pub fn fetch(link: &Link) {
    let link = link.clone();
    util::thread("pet", move || {
        if let Some(m) = Model::read(smooth_pet::GLB) {
            link.send(Msg::Pet(PetMsg::Here(Box::new(m))));
        }
    });
}

/// Of Oyen, or of Mochi, who is smaller and keeps more to herself.
fn habits(c: &Config, mochi: bool) -> Habits {
    let p = &c.pet;
    Habits {
        size: if mochi { (p.size * 0.9).round() } else { p.size },
        speed: if mochi { p.speed * 0.9 } else { p.speed },
        temper: if mochi { 0.65 } else { 1.0 },
        jumps: p.jumps,
        mood: match p.mood {
            PetMood::Calm => Mood::Calm,
            PetMood::Normal => Mood::Normal,
            PetMood::Playful => Mood::Playful,
        },
        may_jump: p.jumping,
        cursor: p.cursor,
        clicks: p.clicks,
        system: p.reactions,
    }
}

/// Pictures a second for walking, resting and sleeping, and samples along a pixel.
fn effort(p: PetPerformance, strained: bool) -> ([f32; 3], usize) {
    match p {
        PetPerformance::Low => ([20.0, 10.0, 3.0], 2),
        PetPerformance::Balanced => ([30.0, 15.0, 6.0], 2),
        PetPerformance::High => ([60.0, 30.0, 12.0], 3),
        PetPerformance::Auto if strained => ([24.0, 10.0, 4.0], 2),
        PetPerformance::Auto => ([30.0, 15.0, 6.0], 2),
    }
}

/// Is it a time of day to be quiet? The hours may go over midnight.
pub fn quiet_now(p: &smooth_core::config::Pet, hour: f32) -> bool {
    let (a, b) = (p.quiet_from as f32, p.quiet_to as f32);
    p.quiet && if a <= b { (a..b).contains(&hour) } else { hour >= a || hour < b }
}

/// The times that have just come.
fn due(times: &[u16], hour: f32) -> impl Iterator<Item = u16> + '_ {
    times.iter().copied().filter(move |t| (0.0..LATE).contains(&(hour * 60.0 - *t as f32)))
}
/// They speak the language of the interface. When that only follows Windows, the region says it better: many have Windows in
/// English and speak something else.
fn language(chosen: &str) -> &'static str {
    let now = smooth_core::i18n::language_code();
    if chosen == smooth_core::i18n::AUTO && util::speaks("id") {
        "id"
    } else if talk::speaks(now) {
        now
    } else {
        "en"
    }
}

/// The parts of the bar where there is room for a cat.
fn ledges(s: &Overlay, bottom: bool, floor: bool, size: f32) -> Vec<Ledge> {
    let taken = s.in_the_way();
    let mut rows: Vec<(u32, f32, f32, f32)> = vec![];
    if s.side == Side::Here && bottom {
        // The ends of an island are round.
        rows.extend(s.resting().map(|(i, r)| (i as u32 * 16, r.x + r.h * 0.2, r.right() - r.h * 0.2, r.y + 2.0)));
    } else if s.side == Side::Here || floor {
        rows.push((FLOOR - 16, 8.0, s.ctx.w - 8.0, s.ctx.h - 1.0));
    }
    let mut out = vec![];
    for (id, l, r, y) in rows {
        let mut free = vec![(l, r)];
        for t in taken.iter().filter(|t| t.y < y - 2.0 && t.bottom() > y - size * 0.8) {
            let (a, b) = (t.x - size * 0.35, t.right() + size * 0.35);
            free = free.into_iter().flat_map(|(l, r)| [(l, r.min(a)), (l.max(b), r)]).filter(|(l, r)| r > l).collect();
        }
        free.retain(|(l, r)| r - l > 24.0);
        out.extend(free.into_iter().enumerate().map(|(n, (l, r))| Ledge { id: id + n as u32, l, r, y }));
    }
    out
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

impl Pet {
    fn new(model: Box<Model>, c: &Config) -> Pet {
        let now = Instant::now();
        let mut p = Pet {
            model,
            cats: vec![],
            duet: Duet::new(seed()),
            last: now,
            voice: None,
            clips: HashMap::new(),
            humming: None,
            spoke: now,
            toys: Toys::new(seed()),
            ball: Thing::default(),
            laser: Thing::default(),
            bowl: Thing::default(),
            brim: Thing::default(),
            filled: None,
            home: 0,
            say: Default::default(),
            bubble: None,
            hush: 0.0,
            away: false,
            fresh: 0.0,
            low: false,
            speak_soon: false,
            chosen: c.general.language.clone(),
            limit: None,
            told: vec![],
            calling: None,
            there: false,
            grown: 0.0,
            fine: None,
            fetching: false,
            dice: seed() | 1,
        };
        p.settle(c);
        p
    }
    /// As many as are wanted, each with its habits.
    fn settle(&mut self, c: &Config) {
        self.chosen.clone_from(&c.general.language);
        let n = 1 + c.pet.mochi as usize;
        while self.cats.len() > n {
            self.cats.pop().unwrap().off();
            self.clips.retain(|k, _| !k.0);
        }
        while self.cats.len() < n {
            let mochi = !self.cats.is_empty();
            let brain = Brain::new(&self.model, habits(c, mochi), seed() ^ (mochi as u64) << 33);
            self.cats.push(Cat { brain, mochi, mesh: None, canvas: Canvas::default(), frame: None, seen: (0.0, 0.0), layer: None, home: 0, drawn: Instant::now(), solid: vec![], zzz: None });
        }
        for (i, cat) in self.cats.iter_mut().enumerate() {
            cat.brain.habits = habits(c, i > 0);
        }
    }
    fn off(&mut self) {
        self.cats.iter_mut().for_each(Cat::off);
        self.ball.off();
        self.laser.off();
        self.no_bowl();
        if let Some(b) = &mut self.bubble {
            b.picture.off();
        }
    }
    fn no_bowl(&mut self) {
        self.bowl.off();
        self.brim.off();
        self.filled = None;
    }

    fn samples(&mut self, mochi: bool, s: Sound) -> voice::Samples {
        let read = || Arc::new(if mochi { s.higher(HIGHER) } else { s.samples() }.unwrap_or_default());
        self.clips.entry((mochi, s)).or_insert_with(read).clone()
    }
    fn tell(&mut self, c: voice::Cmd) {
        let _ = self.voice.get_or_insert_with(voice::start).send(c);
    }
    fn speak(&mut self, mochi: bool, s: Sound, p: &smooth_core::config::Pet) {
        let loud = p.volume * if s == Sound::Purr { p.purr } else { p.meow } * s.gain();
        if loud > 0.0 {
            self.spoke = Instant::now();
            let v = self.samples(mochi, s);
            self.tell(voice::Cmd::Play(v, loud));
        }
    }
    /// `who` purrs; `Some(true)` is Mochi.
    fn hum(&mut self, who: Option<bool>, p: &smooth_core::config::Pet) {
        let who = who.filter(|_| p.volume * p.purr > 0.0);
        // One goes on until it has finished, even if the other has begun.
        let who = if who.is_some() && self.humming.is_some() { self.humming } else { who };
        if who != std::mem::replace(&mut self.humming, who) {
            let what = who.map(|m| (self.samples(m, Sound::Purr), p.volume * p.purr));
            self.tell(voice::Cmd::Hum(what));
        }
    }
    /// Let time pass for all of them.
    fn live(&mut self, w: &mut World, together: bool, often: f32, own: f32, dt: f32) {
        let about = |b: &Brain| Friend { x: b.x, on: b.on(), asleep: b.asleep() };
        for i in 0..self.cats.len() {
            w.toy = self.toys.seen();
            w.friend = self.cats.get(1 - i.min(1)).map(|c| about(&c.brain));
            self.cats[i].brain.step(&self.model, w, dt);
        }
        if let [a, b] = &mut self.cats[..] {
            if together && !self.toys.busy() {
                self.duet.step(&mut a.brain, &mut b.brain, w, often, dt);
            }
        }
        let alone = self.duet.scene().is_none();
        let mut cats: Vec<&mut Brain> = self.cats.iter_mut().map(|c| &mut c.brain).collect();
        self.toys.step(&mut cats, w, alone, own, dt);
    }

    /// Whatever they do with each other, the user comes first.
    fn call(&mut self) {
        if let [a, b] = &mut self.cats[..] {
            self.duet.interrupt(&mut a.brain, &mut b.brain);
        }
    }
    fn word(&mut self, about: About, who: usize, name: &str, what: &str, hour: f32, after: f32) {
        if who < self.cats.len() {
            let t = talk::line(about, who > 0, name, what, hour, language(&self.chosen), &mut self.dice);
            self.say.push_back((after, who, t));
        }
    }
    /// Both come to where the user is.
    fn gather(&mut self, w: &World, how: fn(&mut Brain, &World, f32)) {
        self.call();
        let x = w.cursor.map_or(self.cats[0].brain.x, |c| c.0);
        let n = self.cats.len();
        let apart = self.cats[0].brain.habits.size * 0.65;
        let x = if n > 1 { beside(&w.ledges, x, apart / 0.65, apart) } else { x };
        for (i, c) in self.cats.iter_mut().enumerate() {
            how(&mut c.brain, w, if n > 1 { x + if i == 0 { -apart } else { apart } } else { x });
        }
        // One voice is enough for both.
        self.speak_soon = true;
    }
    /// What the user asked to be told, whatever else they have said this hour.
    fn remind(&mut self, w: &World, cfg: &config::Pet, name: &str) {
        self.limit = self.limit.take().filter(|l| cfg.limits && l.2.elapsed() < Duration::from_secs(1800));
        let busy = self.toys.bowl.is_some() || self.bubble.is_some() || !self.say.is_empty();
        if self.fresh < 3.0 || w.idle > 60.0 || busy || self.cats.iter().any(|c| c.brain.held()) {
            return;
        }
        self.told.retain(|t| t.0 == w.day);
        let all = [(cfg.rest, &cfg.rest_at, false), (cfg.home, &cfg.home_at, true)];
        let next = all.iter().filter(|a| a.0).find_map(|(_, at, home)| due(&config::times(at), w.hour).map(|t| (w.day, t, *home)).find(|t| !self.told.contains(t)));
        if let Some(t) = next.filter(|_| self.calling.is_none() && !self.there) {
            self.told.push(t);
            self.beckon(w, t.2, t.1);
        } else if let Some((what, turn, _)) = self.limit.take_if(|_| !self.toys.busy()) {
            let (about, how): (_, fn(&mut Brain, &World, f32)) = match turn {
                Turn::NearlyOut => (About::Limit, Brain::worry),
                Turn::Fresh => (About::Fresh, Brain::cheer),
            };
            self.gather(w, how);
            self.word(about, 0, name, &what, w.hour, 1.2);
            self.word(about, 1, name, &what, w.hour, 0.4);
        }
    }
    /// Come and wave, because it is this time.
    fn beckon(&mut self, w: &World, home: bool, at: u16) {
        let mut cats: Vec<&mut Brain> = self.cats.iter_mut().map(|c| &mut c.brain).collect();
        self.toys.clear(&mut cats);
        self.say.clear();
        self.calling = Some((home, config::times_text(&[at])));
        self.gather(w, Brain::beckon);
    }
    /// They grow when both are there, say what it is about, and shrink when they have waved.
    fn call_out(&mut self, w: &World, grow: bool, name: &str, dt: f32) {
        let any = self.cats.iter().any(|c| c.brain.waving());
        if any && !self.there && self.cats.iter().all(|c| c.brain.arrived() || !c.brain.waving()) {
            self.there = true;
            self.cats.iter_mut().for_each(|c| c.brain.call_out());
            if let Some((home, at)) = self.calling.take() {
                let (first, more) = if home { (About::Home, About::Leave) } else { (About::Break, About::Rest) };
                for (about, who, after) in [(first, 0, 0.7), (first, 1, 0.3), (more, 0, 0.3), (more, 1, 0.3)] {
                    self.word(about, who, name, &at, w.hour, after);
                }
            }
        }
        if !any {
            (self.there, self.calling) = (false, None);
        }
        // The body for it takes a moment to read.
        let up = self.there && grow && (self.fine.is_some() || self.grown > 0.0);
        if !any && self.grown <= 0.0 {
            self.fine = None;
        }
        self.grown = (self.grown + if up { dt / 0.7 } else { -dt / 0.5 }).clamp(0.0, 1.0);
    }
    /// The user has seen it, and wants the screen back.
    fn enough(&mut self) {
        self.cats.iter_mut().for_each(|c| c.brain.enough());
        self.say.clear();
        if let Some(mut b) = self.bubble.take() {
            b.picture.off();
        }
    }
    /// Side by side, as large as they are to be now.
    fn large(&self, s: &Overlay) -> Vec<Option<Large>> {
        let part = smooth_pet::math::smooth(self.grown);
        let size = s.ctx.h * LARGE;
        let n = self.cats.len();
        let apart = if n > 1 { size * 0.38 } else { 0.0 };
        let mid = self.cats.iter().map(|c| c.brain.x).sum::<f32>() / n as f32;
        let edge = (apart + size * 0.55).min(s.ctx.w / 2.0);
        let mid = mid.clamp(edge, s.ctx.w - edge);
        let one = |(i, c): (usize, &Cat)| Large { part, size: if c.mochi { size * 0.9 } else { size }, x: if i == 0 { mid - apart } else { mid + apart } };
        self.cats.iter().enumerate().map(|c| (part > 0.0).then(|| one(c))).collect()
    }
    /// Is there something to say? Only the first few words of an hour are theirs.
    fn chat(&mut self, w: &World, cfg: &smooth_core::config::Pet, name: &str, dt: f32) {
        self.hush -= dt;
        self.fresh += dt;
        let news = self.toys.news();
        self.remind(w, cfg, name);
        self.call_out(w, cfg.grow, name, dt);
        if !cfg.greet {
            self.away = false;
            return;
        }
        for n in news {
            match n {
                News::Full(i) if self.say.is_empty() => self.word(About::Full, i, name, "", w.hour, 0.3),
                News::Sulks(i) => self.word(About::Sulks, i, name, "", w.hour, 0.6),
                _ => {}
            }
        }
        if w.idle > 600.0 {
            self.away = true;
        }
        let back = self.away && w.idle < 2.0;
        self.away &= !back;
        let low = cfg.reactions && w.battery_low;
        let weak = low && !std::mem::replace(&mut self.low, low);
        // They land first.
        if self.calling.is_some() || self.there || self.hush > 0.0 || self.fresh < 3.0 || w.idle > 60.0 || self.toys.busy() || !self.say.is_empty() {
            return;
        }
        let about = if weak {
            About::Battery
        } else if self.fresh < 60.0 {
            About::Hello
        } else if back {
            About::Back
        } else if cfg.food && self.toys.hunger > 3.0 * 3600.0 {
            About::Hungry
        } else if !(4.0..23.0).contains(&w.hour) {
            About::Late
        } else {
            return;
        };
        self.hush = HUSH;
        self.gather(w, Brain::greet);
        self.word(about, 0, name, "", w.hour, 1.6);
        self.word(about, 1, name, "", w.hour, 0.5);
    }
    /// What lies about, and what is said.
    fn props(&mut self, gfx: &Rc<Gfx>, s: &Overlay, dt: f32) -> Result<()> {
        if self.home != s.show {
            self.home = s.show;
            self.ball.off();
            self.laser.off();
            self.no_bowl();
            if let Some(b) = &mut self.bubble {
                b.picture.off();
            }
        }
        let k = s.scale;
        match &self.toys.bowl {
            Some(b) => {
                let p = (b.food * 24.0) as u32;
                let w = b.size * k;
                let (pw, ph) = (w.ceil() + 4.0, (w * 0.62).ceil() + 2.0);
                let at = ((b.x * k - pw / 2.0).round(), (b.y * k + w * Bowl::UNDER - ph).round());
                if self.filled != Some(p) {
                    self.filled = Some(p);
                    let new = self.bowl.0.is_none();
                    self.bowl.show(gfx, s, &b.picture(w, false), at, b.alpha)?;
                    if let Some(l) = self.bowl.0.as_ref().filter(|_| new) {
                        // The cats put their heads over it.
                        let all = s.pets.Children()?;
                        all.Remove(&l.visual)?;
                        all.InsertAtBottom(&l.visual)?;
                    }
                    self.brim.show(gfx, s, &b.picture(w, true), at, b.alpha)?;
                } else {
                    for l in [&self.bowl.0, &self.brim.0].into_iter().flatten() {
                        l.visual.SetOffset(Vector3 { X: at.0, Y: at.1, Z: 0.0 })?;
                        l.visual.SetOpacity(b.alpha)?;
                    }
                }
            }
            None => self.no_bowl(),
        }
        match &self.toys.ball {
            Some(b) if b.moving() || self.ball.0.is_none() => {
                let p = b.picture(b.r * k);
                self.ball.show(gfx, s, &p, (b.x * k - p.w as f32 / 2.0, b.y * k - p.h as f32 / 2.0), b.alpha)?;
            }
            Some(_) => {}
            None => self.ball.off(),
        }
        match self.toys.laser.filter(|l| l.seen) {
            Some(d) => {
                let r = GLOW * k;
                let half = ((r * 2.0).ceil() + 2.0) / 2.0;
                let at = (d.x * k - half, d.y * k - half);
                match self.laser.0.as_ref().filter(|l| !l.stale()) {
                    Some(l) => l.visual.SetOffset(Vector3 { X: at.0, Y: at.1, Z: 0.0 })?,
                    None => self.laser.show(gfx, s, &Laser::picture(r), at, 1.0)?,
                }
            }
            None => self.laser.off(),
        }

        if self.bubble.is_none() {
            if let Some(next) = self.say.front_mut() {
                next.0 -= dt;
                if next.0 <= 0.0 {
                    let (_, who, text) = self.say.pop_front().unwrap();
                    self.bubble = Some(Bubble { who, text, age: 0.0, picture: Thing::default(), tail: -1.0, f: 1.0 });
                }
            }
        }
        let Some(b) = &mut self.bubble else { return Ok(()) };
        b.age += dt;
        let Some(c) = self.cats.get(b.who).filter(|_| b.age < SAID) else {
            b.picture.off();
            self.bubble = None;
            return Ok(());
        };
        // A large cat has a loud voice.
        let f = if self.grown > 0.4 { 2.2 } else { 1.0 };
        let (high, text) = (30.0 * f, 13.0 * f);
        let w = (gfx.shared.measure(&b.text, text, 500, None).0 + 26.0 * f).ceil();
        let (at, size) = c.seen;
        let x = (at - w / 2.0).clamp(6.0, (s.ctx.w - w - 6.0).max(6.0));
        let tail = (at - x).clamp(18.0 * f, w - 18.0 * f).round();
        let fresh = b.picture.0.is_none();
        let l = b.picture.layer(gfx, s)?;
        if fresh || l.stale() || (tail - b.tail).abs() > 1.5 || b.f != f {
            (b.tail, b.f) = (tail, f);
            let (ink, paper) = (smooth_core::color::rgb(0xffffff), smooth_core::color::rgb(0x17181c));
            l.paint(w, high + 12.0 * f, k, |p| {
                p.circle(tail, high - f, 5.5 * f, paper);
                p.circle(tail + 3.0 * f, high + 8.0 * f, 2.5 * f, paper);
                p.fill(rect(0.0, 0.0, w, high), high / 2.0, paper);
                p.text(&b.text, rect(6.0 * f, 0.0, w - 12.0 * f, high), TextStyle { size: text, weight: 500, align: Align::Center, color: ink, wrap: false });
            })?;
        }
        // It comes up with a little hop.
        let come = (b.age / 0.22).min(1.0);
        let y = c.brain.y - size * 1.14 - high - 10.0 * f + (1.0 - come) * (1.0 - come) * 10.0;
        l.visual.SetOffset(Vector3 { X: (x * k).round(), Y: (y.max(4.0) * k).round(), Z: 0.0 })?;
        l.visual.SetOpacity(come.min((SAID - b.age) / 0.3).clamp(0.0, 1.0))
    }
}

impl Cat {
    /// Take the picture off the screen.
    fn off(&mut self) {
        if let Some(l) = self.layer.take() {
            if let Ok(p) = l.visual.Parent() {
                let _ = p.Children().and_then(|c| c.Remove(&l.visual));
            }
        }
        (self.home, self.solid, self.zzz) = (0, vec![], None);
    }
    fn dream(&mut self, gfx: &Rc<Gfx>, s: &Overlay, w: &World) -> Result<()> {
        // Nobody sees it when the user has been gone for long.
        if self.brain.pace() != Pace::Asleep || w.idle > 900.0 {
            self.zzz = None;
            return Ok(());
        }
        let size = self.brain.habits.size;
        if self.zzz.is_none() {
            self.zzz = Some(Zzz::new(gfx, s, size * s.scale)?);
        }
        let (x, y) = (self.brain.x + self.brain.facing() * size * 0.42, self.brain.y - size * 0.62);
        self.zzz.as_ref().unwrap().all.SetOffset(Vector3 { X: x * s.scale, Y: y * s.scale, Z: 0.0 })
    }

    /// Say what is to be drawn.
    fn plan(&mut self, m: &Model, gfx: &Rc<Gfx>, s: &Overlay, w: &World, large: Option<Large>, how: &Detail) -> Result<()> {
        let Detail { fine, most, body } = *how;
        self.frame = None;
        let look = self.brain.look(m, w);
        if look.alpha <= 0.0 {
            self.off();
            return Ok(());
        }
        if self.layer.is_none() || self.home != s.show {
            self.off();
            let l = gfx.layer()?;
            s.pets.Children()?.InsertAtBottom(&l.visual)?;
            (self.layer, self.home) = (Some(l), s.show);
        }
        // One that grows is drawn at its full size all the way, and made smaller where it is shown.
        let own = self.brain.habits.size;
        let (now, high, stands) = match large {
            Some(l) => (own + (l.size - own) * l.part, (l.size * s.scale).min(most.max(own * s.scale)), look.x + (l.x - look.x) * l.part),
            None => (own, own * s.scale, look.x),
        };
        self.seen = (stands, now);
        let zoom = if large.is_some() { now * s.scale / high } else { 1.0 };
        let unit = high / TALL;
        let (cw, ch) = ((unit * 3.5).ceil(), (unit * 2.75).ceil());
        // The picture sits on whole pixels, and the cat between them inside of it.
        let foot = (cw / 2.0, ch - unit * 0.34);
        let (x, y) = (stands * s.scale - foot.0 * zoom, look.y * s.scale - foot.1 * zoom);
        let (px, py) = (x.floor(), y.floor());
        let v = View {
            unit,
            w: cw as usize + 1,
            h: ch as usize + 1,
            foot: (foot.0 + (x - px) / zoom, foot.1 + (y - py) / zoom),
            yaw: look.yaw,
            roll: look.roll,
            shadow: look.high,
            fine,
            settle: look.settle,
            closed: look.closed,
        };
        if self.mesh.as_ref().is_none_or(|x| x.0 != unit) {
            self.mesh = Some((unit, if self.mochi { smooth_pet::mochi::mesh(m, body).fit(unit) } else { body.fit(unit) }));
        }
        self.frame = Some(Frame { pose: look.pose, view: v, at: (px, py), zoom, alpha: look.alpha });
        Ok(())
    }
    /// Put what was drawn on the screen.
    fn put(&mut self, s: &Overlay) -> Result<()> {
        let (Some(f), Some(l)) = (self.frame.take(), &self.layer) else { return Ok(()) };
        let c = &self.canvas;
        let ((px, py), zoom) = (f.at, f.zoom);
        l.paint(c.w as f32, c.h as f32, 1.0, |p| p.raw(c.w as u32, c.h as u32, &c.px))?;
        l.visual.SetOffset(Vector3 { X: px, Y: py, Z: 0.0 })?;
        l.visual.SetScale(Vector3 { X: zoom, Y: zoom, Z: 1.0 })?;
        l.visual.SetOpacity(f.alpha)?;
        // The feet reach over the edge of the island, and there the island takes the clicks.
        let until = (f.view.foot.1 - 3.0 * s.scale).max(0.0) as usize;
        let step = ((6.0 * s.scale) as usize).max(c.h / 32);
        let to = |v: i32, from: f32| (v as f32 * zoom + from) as i32;
        self.solid = c.solid(step, until).into_iter().map(|(l, t, r, b)| (to(l, px), to(t, py), to(r, px), to(b, py))).collect();
        Ok(())
    }
}

impl App {
    /// The settings were changed, or it is the start.
    pub fn pet_changed(&mut self) {
        let on = self.st.cfg.pet.enabled;
        match &mut self.pet {
            Some(p) if on => {
                p.settle(&self.st.cfg);
                if !self.st.cfg.pet.ball {
                    p.toys.ball = None;
                }
                if !self.st.cfg.pet.food {
                    p.toys.bowl = None;
                }
                if !self.st.cfg.pet.laser {
                    p.toys.laser = None;
                }
                // How loud it hums is said when it begins.
                let who = p.humming.take();
                if who.is_some() {
                    p.hum(who, &self.st.cfg.pet);
                }
                let left = p.cats.len();
                if matches!(&self.grab, Grab::Pet(f) if f.who >= left) {
                    self.grab = Grab::None;
                    crate::win::capture(None);
                }
            }
            Some(_) => {
                if let Some(mut p) = self.pet.take() {
                    p.off();
                }
                if matches!(self.grab, Grab::Pet(_) | Grab::Ball(_)) {
                    self.grab = Grab::None;
                    crate::win::capture(None);
                }
                self.pet_clock = None;
                self.pet_beats = false;
                for s in &mut self.screens {
                    s.pet_touch(&self.st, vec![]);
                }
            }
            None if on && !self.pet_coming => {
                self.pet_coming = true;
                fetch(&self.link);
            }
            None => {}
        }
        // An island that is hidden, or a cat that sees nothing, needs no numbers.
        self.dirty |= crate::views::topic::VIEW;
    }

    pub fn pet_message(&mut self, m: PetMsg) {
        match m {
            PetMsg::Here(model) => {
                self.pet_coming = false;
                if self.st.cfg.pet.enabled && self.pet.is_none() {
                    self.pet = Some(Pet::new(model, &self.st.cfg));
                    self.pet_after(10.0);
                }
            }
            PetMsg::Fine(mesh) => {
                if let Some(p) = &mut self.pet {
                    (p.fine, p.fetching) = (Some(mesh), false);
                }
            }
            PetMsg::Beat => {
                self.pet_beats = false;
                self.pet_beat();
            }
        }
    }
    fn pet_after(&mut self, ms: f32) {
        if !self.pet_beats {
            self.pet_beats = true;
            let clock = self.pet_clock.get_or_insert_with(|| clock(&self.link));
            let _ = clock.send(Duration::from_secs_f32(ms.max(1.0) / 1000.0));
        }
    }

    /// The screen it is on: where it already is, or the first with something to stand on.
    fn pet_screen(&self) -> Option<usize> {
        let home = self.pet.as_ref().map_or(0, |p| p.cats[0].home);
        let fits = |s: &&Overlay| s.side == Side::Here || self.pet_over_video(s.m.id);
        let n = self.screens.iter().position(|s| s.show == home && fits(&s));
        n.or_else(|| self.screens.iter().position(|s| fits(&s)))
    }
    /// It stays on a screen where something other than a game is full screen, if that is wanted.
    pub fn pet_over_video(&self, monitor: isize) -> bool {
        let p = &self.st.cfg.pet;
        p.enabled && !p.hide_fullscreen && !self.game && self.covered.contains(&monitor)
    }

    fn pet_world(&self, s: &Overlay) -> World {
        let st = &self.st;
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let (x, y) = self.pointer();
        let size = st.cfg.pet.size;
        World {
            ledges: ledges(s, bottom, self.pet_over_video(s.m.id), size),
            w: s.ctx.w,
            cursor: (util::monitor_at(x, y) == s.m.id).then(|| s.desktop_point(x, y)),
            idle: if self.run.hands_off { 0.0 } else { util::idle_seconds() as f32 },
            hour: util::local_now().rem_euclid(86_400) as f32 / 3600.0,
            day: util::local_now().div_euclid(86_400),
            cpu: st.stats.cpu,
            memory: if st.stats.mem_total > 0 { st.stats.mem_used as f32 / st.stats.mem_total as f32 } else { 0.0 },
            battery_low: st.battery.is_some_and(|b| !b.plugged && b.percent <= 20),
            plugged: st.battery.map(|b| b.plugged),
            friend: None,
            toy: None,
        }
    }

    fn pet_beat(&mut self) {
        if self.pet.is_none() {
            return;
        }
        let n = self.pet_screen().filter(|_| self.awake() && !self.game);
        let Some(n) = n else {
            // Nobody can see it. Look again now and then, which costs nothing.
            let quiet = self.st.cfg.pet.clone();
            let p = self.pet.as_mut().unwrap();
            p.hum(None, &quiet);
            p.off();
            p.last = Instant::now();
            for s in &mut self.screens {
                s.pet_touch(&self.st, vec![]);
            }
            return self.pet_after(700.0);
        };
        let mut world = self.pet_world(&self.screens[n]);
        let cfg = self.st.cfg.pet.clone();
        let strained = world.cpu > 0.85 || self.st.battery.is_some_and(|b| !b.plugged) || world.battery_low;
        let (rate, fine) = effort(cfg.performance, strained);

        // A finger that rests on it.
        let p = self.pet.as_mut().unwrap();
        if let Grab::Pet(f) = &mut self.grab {
            if p.grown <= 0.0 && !f.petting && !f.carrying && f.button == crate::win::Button::Left && f.since.elapsed() > PETTING {
                f.petting = true;
                p.cats[f.who].brain.petted(true);
            }
        }

        let given = if self.st.cfg.general.name.trim().is_empty() { &self.st.user } else { &self.st.cfg.general.name };
        let name = given.split_whitespace().next().unwrap_or("").to_string();
        let now = Instant::now();
        let mut left = now.duration_since(p.last).as_secs_f32().min(1.0);
        p.last = now;
        let often = match cfg.mood {
            PetMood::Calm => 0.6,
            PetMood::Normal => 1.0,
            PetMood::Playful => 1.8,
        };
        let passed = left;
        while left > 0.0 {
            // Small steps land where they should.
            let dt = left.min(0.04);
            p.live(&mut world, cfg.together, often, if cfg.ball { often } else { 0.0 }, dt);
            left -= dt;
        }
        p.chat(&world, &cfg, &name, passed);
        if cfg.grow && p.fine.is_none() && !p.fetching && p.cats.iter().any(|c| c.brain.waving()) {
            p.fetching = true;
            let link = self.link.clone();
            util::thread("large pet", move || {
                if let Some(m) = Model::fine(smooth_pet::GLB) {
                    link.send(Msg::Pet(PetMsg::Fine(Box::new(m))));
                }
            });
        }
        let quiet = !cfg.sound || quiet_now(&cfg, world.hour);
        if std::mem::take(&mut p.speak_soon) && !quiet {
            p.speak(false, Sound::Happy, &cfg);
        }
        // They are quickly read again, and silent most of the time.
        if p.humming.is_none() && p.spoke.elapsed() > Duration::from_secs(60) {
            p.clips = HashMap::new();
        }
        let hand = matches!(self.grab, Grab::Pet(_));
        for i in 0..p.cats.len() {
            for s in p.cats[i].brain.sounds() {
                // They do not talk at the same time, unless one is being answered.
                if !quiet && (hand || p.spoke.elapsed() > Duration::from_millis(1800) || p.cats[i].brain.answers()) {
                    p.speak(i > 0, s, &cfg);
                }
            }
        }
        let purrs = p.cats.iter().position(|c| c.brain.purring()).filter(|_| !quiet).map(|i| i > 0);
        p.hum(purrs, &cfg);

        let (mut fps, mut touch) = (0.0f32, vec![]);
        let large = p.large(&self.screens[n]);
        let grown = p.grown > 0.0;
        // Large pictures take their time, so there are fewer of them.
        let (slow, most) = if strained { (14.0, DRAWN.1) } else { (22.0, DRAWN.0) };
        let body = p.fine.as_deref().filter(|_| grown).unwrap_or(&p.model.mesh);
        // The edges of a large one need fewer rays.
        let how = Detail { fine: if grown { fine.min(2) } else { fine }, most, body };
        for (c, large) in p.cats.iter_mut().zip(large) {
            let close = world.cursor.map_or(f32::MAX, |(x, y)| c.brain.nearness(x, y));
            let own = match c.brain.pace() {
                Pace::Away => 1.5,
                Pace::Asleep => rate[2],
                Pace::Resting if close > 5.0 => rate[1],
                _ => rate[0],
            };
            let own = if grown { slow } else { own };
            fps = fps.max(own);
            // One that sleeps is not drawn as often as the other needs.
            if now.duration_since(c.drawn).as_secs_f32() > 0.8 / own {
                c.drawn = now;
                if c.plan(&p.model, &self.gfx, &self.screens[n], &world, large, &how).is_err() {
                    c.off();
                }
                if c.dream(&self.gfx, &self.screens[n], &world).is_err() {
                    c.zzz = None;
                }
            }
        }
        let m = &*p.model;
        let mut jobs: Vec<_> = p.cats.iter_mut().filter_map(|Cat { canvas, mesh, frame, .. }| Some((canvas, &mesh.as_ref()?.1, frame.as_ref()?))).collect();
        let draw = |(c, mesh, f): (&mut Canvas, &Mesh, &Frame)| c.draw(m, mesh, &f.pose, &f.view);
        if let Some(last) = jobs.pop() {
            if grown {
                std::thread::scope(|s| {
                    jobs.into_iter().for_each(|j| drop(s.spawn(move || draw(j))));
                    draw(last);
                });
            } else {
                jobs.into_iter().for_each(draw);
                draw(last);
            }
        }
        for c in &mut p.cats {
            if c.put(&self.screens[n]).is_err() {
                // The device went away; the next picture gets a new surface.
                c.off();
            }
            // Clicks are taken only while the pointer is near: changing the shape of a window is not free.
            let k = self.screens[n].scale;
            let near = world.cursor.is_some_and(|(x, y)| {
                if grown {
                    let (x, y) = ((x * k) as i32, (y * k) as i32);
                    c.solid.iter().any(|b| x >= b.0 && x < b.2 && y >= b.1 && y < b.3)
                } else {
                    c.brain.nearness(x, y) < 2.2
                }
            });
            if near && (grown || cfg.clicks || cfg.drag) {
                touch.extend(c.solid.iter().copied());
            }
        }
        if p.props(&self.gfx, &self.screens[n], passed).is_err() {
            p.ball.off();
            p.laser.off();
            p.no_bowl();
        }
        self.st.laser = p.toys.laser.is_some();
        if self.st.laser {
            // It has to keep up with the hand.
            fps = 60.0;
        }
        if let Some(b) = &p.toys.ball {
            if b.moving() {
                fps = fps.max(if cfg.performance == PetPerformance::Low || strained { rate[0] } else { 60.0 });
            }
            let k = self.screens[n].scale;
            if world.cursor.is_some_and(|c| (c.0 - b.x).hypot(c.1 - b.y) < b.r * 5.0) {
                let r = b.r * 1.15;
                touch.push((((b.x - r) * k) as i32, ((b.y - r) * k) as i32, ((b.x + r) * k) as i32, ((b.y + b.r * 0.8) * k) as i32));
            }
        }
        if p.toys.bowl.is_some() || p.bubble.is_some() || !p.say.is_empty() {
            fps = fps.max(rate[1]);
        }
        for (i, s) in self.screens.iter_mut().enumerate() {
            s.pet_touch(&self.st, if i == n { touch.clone() } else { vec![] });
        }
        let spent = now.elapsed().as_secs_f32() * 1000.0;
        self.pet_after((1000.0 / fps - spent).max(4.0));
    }

    /// Which cat is at this place on screen `n`? Oyen is in front.
    pub fn on_pet(&self, n: usize, x: f32, y: f32) -> Option<usize> {
        let s = &self.screens[n];
        let (x, y) = ((x * s.scale) as i32, (y * s.scale) as i32);
        self.pet.as_ref()?.cats.iter().position(|c| c.home == s.show && c.solid.iter().any(|b| x >= b.0 && x < b.2 && y >= b.1 && y < b.3))
    }
    pub fn on_ball(&self, n: usize, x: f32, y: f32) -> bool {
        let Some(p) = self.pet.as_ref().filter(|p| p.home == self.screens[n].show) else { return false };
        p.toys.ball.is_some_and(|b| (x - b.x).hypot(y - b.y) < b.r * 1.3)
    }
    pub fn ball_moved(&mut self, x: f32, y: f32) {
        let (Grab::Ball(t), Some(p)) = (&mut self.grab, &mut self.pet) else { return };
        if !t.moved && (x - t.at.0).hypot(y - t.at.1) < 3.0 {
            return;
        }
        let dt = t.when.elapsed().as_secs_f32().max(0.004);
        let k = 1.0 - (-dt / 0.05).exp();
        t.speed = (t.speed.0 + ((x - t.at.0) / dt - t.speed.0) * k, t.speed.1 + ((y - t.at.1) / dt - t.speed.1) * k);
        (t.at, t.when, t.moved) = ((x, y), Instant::now(), true);
        p.toys.hold(x, y);
    }
    pub fn ball_released(&mut self, t: Throw) {
        let Some(p) = &mut self.pet else { return };
        p.call();
        if !t.moved {
            // Only a tap.
            let side = if t.when.elapsed().as_nanos().is_multiple_of(2) { 1.0 } else { -1.0 };
            return p.toys.release(side * 320.0, -330.0);
        }
        // Held still before it was let go of.
        let k = (1.0 - t.when.elapsed().as_secs_f32() / 0.12).max(0.0);
        p.toys.release(t.speed.0 * k, t.speed.1 * k);
    }
    pub fn pet_feed(&mut self) {
        let Some(n) = self.pet_screen() else { return };
        let world = self.pet_world(&self.screens[n]);
        let size = self.st.cfg.pet.size;
        if let Some(p) = &mut self.pet {
            p.call();
            // Near the one that was clicked, which is where the pointer still is.
            let x = world.cursor.map_or(p.cats[0].brain.x, |c| c.0);
            p.toys.feed(&world, x, size, p.cats.len());
            p.filled = None;
        }
    }
    /// Switch the laser on, or off again.
    pub fn pet_laser(&mut self) {
        let Some(n) = self.pet_screen() else { return };
        let world = self.pet_world(&self.screens[n]);
        if let Some(p) = &mut self.pet {
            if p.toys.laser.take().is_none() {
                p.call();
                let b = &p.cats[0].brain;
                let (x, y) = world.cursor.unwrap_or((b.x, b.y));
                p.toys.shine(x, y);
            }
            self.st.laser = p.toys.laser.is_some();
        }
    }
    /// Show what they do when it is time for a break.
    pub fn pet_wave(&mut self) {
        let Some(n) = self.pet_screen() else { return };
        let world = self.pet_world(&self.screens[n]);
        if let Some(p) = &mut self.pet {
            p.enough();
            p.beckon(&world, false, (world.hour * 60.0) as u16);
        }
    }
    /// A limit is nearly used up, or back. They say so as soon as they can.
    pub fn pet_limit(&mut self, name: &str, turn: Turn) {
        if let Some(p) = self.pet.as_mut().filter(|_| self.st.cfg.pet.limits) {
            p.limit = Some((name.into(), turn, Instant::now()));
        }
    }
    pub fn pet_throw(&mut self) {
        let size = self.st.cfg.pet.size;
        let Some(n) = self.pet_screen() else { return };
        let world = self.pet_world(&self.screens[n]);
        if let Some(p) = &mut self.pet {
            p.call();
            let b = &p.cats[0].brain;
            let x = world.cursor.map_or(b.x, |c| c.0);
            let y = b.y;
            p.toys.throw(x, y, size);
        }
    }
    pub fn pet_moved(&mut self, x: f32, y: f32) {
        let drag = self.st.cfg.pet.drag;
        let (Grab::Pet(f), Some(p)) = (&mut self.grab, &mut self.pet) else { return };
        if p.grown > 0.0 {
            return;
        }
        let far = (x - f.from.0).hypot(y - f.from.1);
        if f.button != crate::win::Button::Left || !drag || !f.carrying && far < if f.petting { LIFT * 3.0 } else { LIFT } {
            return;
        }
        if f.petting {
            p.cats[f.who].brain.petted(false);
            f.petting = false;
        }
        f.carrying = true;
        p.cats[f.who].brain.carried(x, y);
    }
    /// The finger is lifted; `true` when it was a click with the right button.
    pub fn pet_released(&mut self, f: Finger, clicked: bool) -> bool {
        let Some(n) = self.pet_screen() else { return false };
        let world = self.pet_world(&self.screens[n]);
        if let Some(p) = self.pet.as_mut().filter(|p| p.grown > 0.0) {
            p.enough();
            return clicked && f.button == crate::win::Button::Right;
        }
        let Some(c) = self.pet.as_mut().and_then(|p| p.cats.get_mut(f.who)) else { return false };
        if f.carrying {
            c.brain.let_go(&world);
        } else if f.petting {
            c.brain.petted(false);
        } else if clicked && f.button == crate::win::Button::Left {
            c.brain.clicked();
        }
        clicked && f.button == crate::win::Button::Right
    }
    /// Let the settings hear how loud it is. Whoever asks for it wants it now, quiet hours or not.
    pub fn pet_preview(&mut self) {
        let cfg = self.st.cfg.pet.clone();
        self.pet_heard = (self.pet_heard + 1) % Sound::ALL.len();
        if let Some(p) = &mut self.pet {
            // Every other round is hers.
            let mochi = p.cats.len() > 1 && self.pet_heard % 2 == 1;
            p.speak(mochi, Sound::ALL[self.pet_heard], &cfg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_hours_go_over_midnight() {
        let mut p = smooth_core::config::Pet { quiet: true, quiet_from: 22, quiet_to: 7, ..Default::default() };
        assert_eq!([21.9, 22.0, 3.0, 6.9, 7.0, 12.0].map(|h| quiet_now(&p, h)), [false, true, true, true, false, false]);
        (p.quiet_from, p.quiet_to) = (1, 5);
        assert_eq!([0.5, 1.0, 4.9, 5.0].map(|h| quiet_now(&p, h)), [false, true, true, false]);
        p.quiet = false;
        assert!(!quiet_now(&p, 2.0));
    }
    #[test]
    fn a_break_is_due_at_its_time_and_a_little_after() {
        let t = [720, 930];
        assert_eq!([11.99, 12.0, 12.1, 12.2, 15.5, 0.0].map(|h| due(&t, h).next()), [None, Some(720), Some(720), None, Some(930), None]);
    }
    #[test]
    fn they_know_every_language_of_the_interface() {
        for l in smooth_core::i18n::locales() {
            assert!(talk::speaks(l.code), "{} is not in `talk`", l.code);
        }
    }
    #[test]
    fn harder_work_is_only_for_those_who_ask() {
        let all = [PetPerformance::Low, PetPerformance::Balanced, PetPerformance::High].map(|p| effort(p, false).0[0]);
        assert!(all.is_sorted());
        assert!(effort(PetPerformance::Auto, true).0[0] < effort(PetPerformance::Auto, false).0[0]);
    }
}
