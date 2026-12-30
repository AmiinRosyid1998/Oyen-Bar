//! What they say, in the words of each: Oyen is a cheeky chatterbox, Mochi keeps it short.
//!
//! A language is one file in `talk/`. A line is `what = Oyen | Oyen / Mochi | Mochi`, with as many ways to say it as there are.
//! `{}` is the name of the user, `[]` what it is about: a time, or whose limit it is.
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
    /// The user wanted to stop for a while at this time, and a word more about it.
    Break,
    Rest,
    /// The same for the end of the working day.
    Home,
    Leave,
    /// A limit is nearly used up, or back.
    Limit,
    Fresh,
}
impl About {
    fn key(self, hour: f32) -> &'static str {
        match self {
            About::Hello => match hour as u32 {
                4..=10 => "morning",
                11..=14 => "day",
                15..=17 => "afternoon",
                18..=22 => "evening",
                _ => "night",
            },
            About::Back => "back",
            About::Late => "late",
            About::Battery => "battery",
            About::Hungry => "hungry",
            About::Full => "full",
            About::Sulks => "sulks",
            About::Break => "break",
            About::Rest => "rest",
            About::Home => "home",
            About::Leave => "leave",
            About::Limit => "limit",
            About::Fresh => "fresh",
        }
    }
}

macro_rules! languages {
    ($($code:literal)*) => { const LANGUAGES: &[(&str, &str)] = &[$(($code, include_str!(concat!("talk/", $code, ".txt")))),*]; };
}
// The same as in `i18n.rs`, English first.
languages!("en" "cs" "de" "es" "fr" "id" "it" "hu" "pl" "pt" "vi" "tr" "ru" "ja" "zh-cn" "zh-tw" "ko");

/// Do they know this language?
pub fn speaks(code: &str) -> bool {
    LANGUAGES.iter().any(|l| l.0 == code)
}

/// All the ways one of them has to say it. Not every language has a word of its own for every part of the day.
fn lines(key: &str, mochi: bool, code: &str) -> Vec<&'static str> {
    let text = LANGUAGES.iter().find(|l| l.0 == code).unwrap_or(&LANGUAGES[0]).1;
    let find = |key: &str| text.lines().filter_map(|l| l.split_once(" = ")).find(|l| l.0 == key).and_then(|l| l.1.split_once(" / "));
    let all = find(key).or_else(|| find("day").filter(|_| key == "afternoon"));
    all.map_or(vec![], |(oyen, hers)| if mochi { hers } else { oyen }.split(" | ").map(str::trim).collect())
}

/// `code`: the language, as the interface calls it.
pub fn line(a: About, mochi: bool, name: &str, what: &str, hour: f32, code: &str, dice: &mut u64) -> String {
    // Without a name, one that does not need it.
    let of: Vec<&str> = lines(a.key(hour), mochi, code).into_iter().filter(|l| !name.is_empty() || !l.contains("{}")).collect();
    match of.get((roll(dice) * of.len() as f32) as usize) {
        Some(l) => l.replace("{}", name).replace("[]", what),
        None => if code == "id" { "Meong!" } else { "Meow!" }.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [About; 13] = {
        use About::*;
        [Hello, Back, Late, Battery, Hungry, Full, Sulks, Break, Rest, Home, Leave, Limit, Fresh]
    };
    #[test]
    fn everybody_has_something_to_say_at_any_hour_in_any_language() {
        let mut dice = 7;
        for (code, _) in LANGUAGES {
            for a in ALL {
                for n in 0..24 * 2 {
                    let (mochi, hour) = (n & 1 == 1, (n / 2) as f32 + 0.5);
                    let ways = lines(a.key(hour), mochi, code);
                    assert!(!ways.is_empty() && ways.iter().all(|l| !l.is_empty()), "{code} {a:?} {hour}");
                    let told = matches!(a, About::Break | About::Home | About::Limit | About::Fresh);
                    assert!(ways.iter().all(|l| told || !l.contains("[]")), "{code} {a:?}");
                    for name in ["Ada", ""] {
                        let l = line(a, mochi, name, "12:00", hour, code, &mut dice);
                        assert!(!l.is_empty() && !l.contains(['{', '}', '[', ']', '|', '/']) && l.chars().count() < 48, "{code}: {l}");
                        assert!(!name.is_empty() || !l.contains("Ada"));
                    }
                }
            }
        }
        assert!(speaks("id") && !speaks("xx"));
        assert_eq!(lines("back", true, "xx"), lines("back", true, "en"));
    }
}
