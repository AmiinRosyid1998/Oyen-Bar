//! Its voice.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Soft,
    Happy,
    Curious,
    Surprised,
    Chirp,
    Yawn,
    Purr,
}
impl Sound {
    pub const ALL: [Sound; 7] = [Sound::Soft, Sound::Happy, Sound::Curious, Sound::Surprised, Sound::Chirp, Sound::Yawn, Sound::Purr];
    pub fn file(self) -> &'static [u8] {
        match self {
            Sound::Soft => include_bytes!("../assets/meow_soft.wav"),
            Sound::Happy => include_bytes!("../assets/meow_happy.wav"),
            Sound::Curious => include_bytes!("../assets/meow_curious.wav"),
            Sound::Surprised => include_bytes!("../assets/meow_surprised.wav"),
            Sound::Chirp => include_bytes!("../assets/chirp.wav"),
            Sound::Yawn => include_bytes!("../assets/yawn.wav"),
            Sound::Purr => include_bytes!("../assets/purr.wav"),
        }
    }
    /// Recorded more quietly than the others.
    pub fn gain(self) -> f32 {
        if self == Sound::Soft {
            2.4
        } else {
            1.0
        }
    }
    /// In a higher voice, for a smaller cat.
    pub fn higher(self, by: f32) -> Option<Vec<i16>> {
        let s = self.samples()?;
        let at = |i: usize| s.get(i).copied().unwrap_or(0) as f32;
        Some(
            (0..(s.len() as f32 / by) as usize)
                .map(|i| {
                    let x = i as f64 * by as f64;
                    let (n, k) = (x as usize, x.fract() as f32);
                    (at(n) * (1.0 - k) + at(n + 1) * k) as i16
                })
                .collect(),
        )
    }
    /// 16-bit samples, one channel, 48 000 a second.
    pub fn samples(self) -> Option<Vec<i16>> {
        read(self.file())
    }
}

fn read(b: &[u8]) -> Option<Vec<i16>> {
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut good) = (12, false);
    while let Some(h) = b.get(at..at + 8) {
        let n = u32::from_le_bytes(h[4..].try_into().ok()?) as usize;
        let d = b.get(at + 8..(at + 8 + n).min(b.len()))?;
        match &h[..4] {
            b"fmt " => good = d.get(..16)? == [1, 0, 1, 0, 0x80, 0xBB, 0, 0, 0, 0x77, 1, 0, 2, 0, 16, 0],
            b"data" if good => return Some(d.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes([s[0], s[1]])).collect()),
            _ => {}
        }
        at += 8 + n + (n & 1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_can_be_read_and_heard() {
        for s in Sound::ALL {
            let v = s.samples().unwrap_or_else(|| panic!("{s:?}"));
            assert!(v.len() > 30_000 && v.iter().any(|x| x.abs() > 3000), "{s:?}");
        }
        assert!(read(b"RIFF").is_none() && read(b"RIFF....WAVEdata").is_none());
    }
}
