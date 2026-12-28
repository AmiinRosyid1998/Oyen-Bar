//! Plays short sounds of our own. The device is open only while something is heard.
use crate::util::thread;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Media::Audio::*;

/// One channel, 48 000 samples a second.
pub type Samples = Arc<Vec<i16>>;

pub enum Cmd {
    /// Once, this loud (0–1).
    Play(Samples, f32),
    /// Over and over, fading in; `None` fades it out.
    Hum(Option<(Samples, f32)>),
    /// Everything fades out now.
    Hush,
}

const RATE: usize = 48_000;
/// 30 ms.
const BLOCK: usize = 1440;
const BLOCKS: usize = 4;

/// Ends when the sender is dropped.
pub fn start() -> Sender<Cmd> {
    let (tx, rx) = channel();
    thread("voice", move || run(rx));
    tx
}

struct Track {
    s: Samples,
    at: usize,
    gain: f32,
    /// Now, and where it is going.
    level: f32,
    to: f32,
    round: bool,
}

#[derive(Default)]
pub struct Mixer {
    tracks: Vec<Track>,
}
/// How much of a loop its end and its beginning share.
const SEAM: usize = RATE / 8;
impl Mixer {
    pub fn take(&mut self, c: Cmd) {
        match c {
            Cmd::Play(s, gain) => {
                // One cat has one voice.
                self.tracks.iter_mut().filter(|t| !t.round).for_each(|t| t.to = 0.0);
                self.tracks.push(Track { s, at: 0, gain, level: 0.0, to: 1.0, round: false });
            }
            Cmd::Hum(Some((s, gain))) => match self.tracks.iter_mut().find(|t| t.round) {
                Some(t) => (t.to, t.gain) = (1.0, gain),
                None => self.tracks.push(Track { s, at: 0, gain, level: 0.0, to: 1.0, round: true }),
            },
            Cmd::Hum(None) => self.tracks.iter_mut().filter(|t| t.round).for_each(|t| t.to = 0.0),
            Cmd::Hush => self.tracks.iter_mut().for_each(|t| t.to = 0.0),
        }
    }
    pub fn silent(&self) -> bool {
        self.tracks.is_empty()
    }
    pub fn fill(&mut self, out: &mut [i16]) {
        for o in out.iter_mut() {
            let mut sum = 0.0;
            for t in &mut self.tracks {
                // A voice comes at once, a hum slowly.
                let step = if t.round { 1.0 / (0.5 * RATE as f32) } else { 1.0 / (0.02 * RATE as f32) };
                let step = if t.to < t.level { step.min(1.0 / (0.15 * RATE as f32)) } else { step };
                t.level += (t.to - t.level).clamp(-step, step);
                let n = t.s.len();
                let mut v = t.s.get(t.at).copied().unwrap_or(0) as f32;
                if t.round && n > 2 * SEAM && t.at >= n - SEAM {
                    let into = t.at - (n - SEAM);
                    let k = into as f32 / SEAM as f32;
                    v = v * (1.0 - k) + t.s[into] as f32 * k;
                }
                sum += v * t.gain * t.level;
                t.at += 1;
                if t.round && t.at >= n {
                    t.at = if n > 2 * SEAM { SEAM } else { 0 };
                }
            }
            *o = sum.clamp(-32767.0, 32767.0) as i16;
        }
        self.tracks.retain(|t| (t.round || t.at < t.s.len()) && (t.to > 0.0 || t.level > 0.0));
    }
}

fn run(rx: Receiver<Cmd>) {
    while let Ok(c) = rx.recv() {
        let mut mix = Mixer::default();
        mix.take(c);
        if !sing(&rx, &mut mix) {
            return;
        }
    }
}

/// Until nothing has been heard for a moment. `false`: nobody is left to ask for more.
fn sing(rx: &Receiver<Cmd>, mix: &mut Mixer) -> bool {
    unsafe {
        let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut out = HWAVEOUT::default();
        // Without a device it stays quiet.
        if waveOutOpen(Some(&mut out), WAVE_MAPPER, &f, None, None, CALLBACK_NULL) != 0 {
            return true;
        }
        let size = size_of::<WAVEHDR>() as u32;
        let mut data = vec![[0i16; BLOCK]; BLOCKS];
        let mut heads: Vec<WAVEHDR> = data.iter_mut().map(|d| WAVEHDR { lpData: windows::core::PSTR(d.as_mut_ptr() as _), dwBufferLength: (BLOCK * 2) as u32, ..Default::default() }).collect();
        for h in &mut heads {
            waveOutPrepareHeader(out, h, size);
            h.dwFlags |= WHDR_DONE;
        }
        let (mut quiet, mut more) = (0, true);
        while more && quiet < 30 {
            for (h, d) in heads.iter_mut().zip(&mut data) {
                // The driver writes to the flags.
                if std::ptr::read_volatile(&raw const h.dwFlags) & WHDR_DONE != 0 {
                    mix.fill(d);
                    quiet = if mix.silent() { quiet + 1 } else { 0 };
                    if waveOutWrite(out, h, size) != 0 {
                        // It was unplugged.
                        quiet = 30;
                        *mix = Mixer::default();
                        break;
                    }
                }
            }
            match rx.recv_timeout(Duration::from_millis(12)) {
                Ok(c) => mix.take(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => more = false,
            }
        }
        waveOutReset(out);
        for h in &mut heads {
            waveOutUnprepareHeader(out, h, size);
        }
        waveOutClose(out);
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds_fade_and_end() {
        let s: Samples = Arc::new(vec![10_000; 24_000]);
        let mut m = Mixer::default();
        m.take(Cmd::Play(s.clone(), 0.5));
        let mut b = vec![0i16; 24_000];
        m.fill(&mut b);
        assert!(b[0] < 10 && (4900..=5000).contains(&b[10_000]));
        assert!(m.silent());

        // A hum has no end of its own, and no gap where it begins again.
        m.take(Cmd::Hum(Some((s, 1.0))));
        let mut b = vec![0i16; 96_000];
        m.fill(&mut b);
        assert!(b[1] < 100 && b[30_000..].iter().all(|x| *x > 9900));
        assert!(!m.silent());
        m.take(Cmd::Hum(None));
        m.fill(&mut b);
        assert!(b[0] > 9000 && *b.last().unwrap() == 0 && m.silent());
    }
}
