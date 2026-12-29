//! What they say, in the words of each: Oyen is a cheeky chatterbox, Mochi keeps it short.
use crate::brain::roll;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// The computer was started, or the user comes back after a while.
    Hello,
    Back,
    Late,
    Battery,
    Hungry,
    Full,
    Sulks,
    /// The user wanted to stop for a while at this time, which is `[]`.
    Break,
    Leave,
    /// The limit of `[]` is nearly used up, or back.
    Limit,
    Fresh,
}

type Lines = &'static [&'static str];

/// For Oyen and for Mochi. `{}` is the name, `[]` what it is about.
fn lines(a: About, hour: f32, id: bool) -> (Lines, Lines) {
    use About::*;
    match (a, id) {
        (Hello, true) => match hour as u32 {
            4..=10 => (&["Pagi, {}! Udah sarapan?", "Pagi, {}! Semangat hari ini!", "{} udah bangun! Main yuk!"], &["Pagi.", "Pagi, {}. Jangan berisik ya.", "Hmm, masih ngantuk."]),
            11..=14 => (&["Siang, {}! Makan siang yuk!", "Halo, {}! Aku kangen!"], &["Siang, {}.", "Oh, kamu."]),
            15..=17 => (&["Sore, {}! Masih semangat?", "Sore, {}! Main bola yuk!"], &["Sore, {}.", "Sore. Jangan lupa minum."]),
            18..=22 => (&["Malam, {}! Masih kerja?", "Malam, {}! Temenin aku dong!"], &["Malam, {}.", "Malam. Jangan kemaleman."]),
            _ => (&["{}, kok belum tidur?", "Begadang lagi, {}?"], &["Tidur sana.", "Udah larut, {}."]),
        },
        (Back, true) => (&["{} balik! Dari mana aja?", "Asyik, {} dateng!", "Lama banget, {}! Aku nungguin!"], &["Oh, udah balik.", "Aku nggak nungguin kok.", "Hai, {}."]),
        (Late, true) => (&["{}, udah malem banget lho.", "Istirahat dulu, {}!"], &["Tidur, {}.", "Lanjut besok aja."]),
        (Battery, true) => (&["{}, baterainya mau habis!", "Colokin chargernya, {}!"], &["Baterai. Charger. Sekarang.", "Nanti mati lho."]),
        (Hungry, true) => (&["{}, aku laper nih...", "Makan dong, {}! Klik kanan aku!"], &["Mangkukku kosong.", "Ehem. Makan?"]),
        (Full, true) => (&["Kenyang! Makasih, {}!", "Enak banget! Nambah dong!"], &["Lumayan.", "Makasih, {}."]),
        (Sulks, true) => (&["Hei, itu punyaku!"], &["Hmph! Oyen rakus.", "Ya udah, abisin aja."]),
        (Break, true) => (&["{}, udah jam []! Istirahat yuk!", "Hei {}! Jam [], waktunya istirahat!", "Jam []! Istirahat dulu yuk!"], &["Udah jam []. Istirahat.", "{}. Istirahat. Sekarang."]),
        (Leave, true) => (&["Ayo {}, tinggalin dulu layarnya!", "Makan, minum, terus elus aku!"], &["Kerjaannya nggak bakal kabur.", "Aku jagain laptopnya."]),
        (Limit, true) => (&["{}, limit [] hampir habis!", "Limit [] tinggal dikit nih!"], &["Limit [] mau habis. Hemat ya.", "[] hampir habis. Istirahat dulu."]),
        (Fresh, true) => (&["Limit [] udah balik, {}!", "Asyik, limit [] penuh lagi!"], &["Limit [] udah balik.", "[] siap lagi, {}."]),
        (Hello, false) => match hour as u32 {
            4..=10 => (&["Morning, {}! Had breakfast?", "{} is up! Let's play!"], &["Morning.", "Morning, {}. Keep it down."]),
            11..=17 => (&["Hi, {}! I missed you!", "Hello, {}! Ball?"], &["Hello, {}.", "Oh, it's you."]),
            18..=22 => (&["Evening, {}! Still working?", "Evening, {}! Stay with me!"], &["Evening, {}.", "Don't stay up late."]),
            _ => (&["{}, why are you still up?"], &["Go to bed.", "It's late, {}."]),
        },
        (Back, false) => (&["{} is back! Where were you?", "Yay, {}!"], &["Oh, you're back.", "I wasn't waiting.", "Hi, {}."]),
        (Late, false) => (&["{}, it's really late.", "Take a break, {}!"], &["Sleep, {}.", "Tomorrow is a day too."]),
        (Battery, false) => (&["{}, the battery is almost empty!", "Plug it in, {}!"], &["Battery. Charger. Now."]),
        (Hungry, false) => (&["{}, I'm hungry...", "Food, {}! Right-click me!"], &["My bowl is empty.", "Ahem. Food?"]),
        (Full, false) => (&["So full! Thanks, {}!", "Yum! More!"], &["Not bad.", "Thanks, {}."]),
        (Break, false) => (&["{}, it's []! Time for a break!", "Hey {}! It's [], break time!", "It's []! Take a break!"], &["It's []. Take a break.", "{}. Break. Now."]),
        (Leave, false) => (&["Come on, {}, leave the screen!", "Eat, drink, then pet me!"], &["Your work won't run away.", "I'll watch the computer."]),
        (Limit, false) => (&["{}, [] is nearly used up!", "Not much left of []!"], &["[] is nearly out. Go easy.", "[] is almost gone. Take a break."]),
        (Fresh, false) => (&["{}, [] is back!", "Yay, [] is full again!"], &["[] is back.", "[] is ready, {}."]),
        (Sulks, false) => (&["Hey, that's mine!"], &["Hmph! Greedy Oyen.", "Fine, have it all."]),
    }
}

pub fn line(a: About, mochi: bool, name: &str, what: &str, hour: f32, id: bool, dice: &mut u64) -> String {
    let (oyen, hers) = lines(a, hour, id);
    let of = if mochi { hers } else { oyen };
    // Without a name, one that does not need it.
    let of: Vec<&str> = of.iter().copied().filter(|l| !name.is_empty() || !l.contains("{}")).collect();
    match of.get((roll(dice) * of.len() as f32) as usize) {
        Some(l) => l.replace("{}", name).replace("[]", what),
        None => if id { "Meong!" } else { "Meow!" }.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everybody_has_something_to_say_at_any_hour() {
        let mut dice = 7;
        for a in [About::Hello, About::Back, About::Late, About::Battery, About::Hungry, About::Full, About::Sulks, About::Break, About::Leave, About::Limit, About::Fresh] {
            for n in 0..24 * 2 * 2 * 2 {
                let (mochi, id, name) = (n & 1 == 1, n & 2 == 2, if n & 4 == 4 { "Ada" } else { "" });
                let l = line(a, mochi, name, "12:00", (n / 8) as f32 + 0.5, id, &mut dice);
                assert!(!l.is_empty() && !l.contains(['{', '}', '[', ']']) && l.chars().count() < 40, "{l}");
                assert!(!name.is_empty() || !l.contains("Ada"));
            }
        }
    }
}
