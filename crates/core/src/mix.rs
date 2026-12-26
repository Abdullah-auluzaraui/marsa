//! How loud everything is around a voice call. All of it is a factor on what the user has set, never a new setting.

use std::collections::VecDeque;

/// What is left of the music while somebody talks.
const UNDER: f32 = 0.3;
/// Quieter than this is nobody, in peaks of 0–1. Measured in calls: words were at 0.1 to 0.5, and a noise between them
/// that went on all the time wandered between 0.015 and 0.058.
const FAINT: f32 = 0.06;
/// How far a voice stands out from the quietest tenth of the last while, which is what is always there.
const OUT: f32 = 2.5;
const WHILE: usize = 200;
/// Seconds between two levels that are kept for that.
const EVERY: f32 = 0.1;
/// Seconds of voice until the music makes way, longer than a click, and of silence until it comes back.
const SURE: f32 = 0.15;
const PAUSE: f32 = 1.2;

#[derive(Clone, Debug, PartialEq)]
pub struct Mix {
    /// 0: only the call, 1: only the rest.
    pub balance: f32,
    /// The programs that play the music, by their file names without the end. Nothing makes way if there is none.
    pub music: Vec<String>,
}
impl Default for Mix {
    fn default() -> Self {
        Self { balance: 0.5, music: vec![] }
    }
}
impl Mix {
    /// Of the call, and of everything else.
    pub fn gains(&self) -> (f32, f32) {
        let b = if self.balance.is_finite() { self.balance.clamp(0.0, 1.0) } else { 0.5 };
        // Squared, as ears hear it.
        let g = |x: f32| (2.0 * x).min(1.0).powi(2);
        (g(1.0 - b), g(b))
    }
    pub fn plays(&self, stem: &str) -> bool {
        self.music.iter().any(|m| m.eq_ignore_ascii_case(stem))
    }
    /// What a program should be at.
    pub fn gain(&self, stem: &str, call: bool, talk: bool) -> f32 {
        match (self.gains(), call) {
            ((g, _), true) => g,
            ((_, g), _) if talk && self.plays(stem) => g * UNDER,
            ((_, g), _) => g,
        }
    }
    pub fn idle(&self) -> bool {
        self.music.is_empty() && self.gains() == (1.0, 1.0)
    }
}

/// Tells people who talk from a fan that runs next to them.
#[derive(Debug, Default)]
pub struct Ear {
    past: VecDeque<f32>,
    since: f32,
    voiced: f32,
    silent: f32,
    talk: bool,
}
impl Ear {
    /// The level now, and the seconds since the last one. Whether there is a voice at this moment.
    pub fn hear(&mut self, level: f32, dt: f32) -> bool {
        self.since += dt;
        if self.since >= EVERY || self.past.is_empty() {
            self.since = 0.0;
            self.past.truncate(WHILE - 1);
            self.past.push_front(level);
        }
        let mut all: Vec<f32> = self.past.iter().copied().collect();
        let tenth = all.len() / 10;
        let usual = *all.select_nth_unstable_by(tenth, f32::total_cmp).1;
        let voice = level > FAINT.max(usual * OUT);
        if voice {
            (self.voiced, self.silent) = (self.voiced + dt, 0.0);
            self.talk |= self.voiced >= SURE;
        } else {
            self.silent += dt;
            if self.silent >= PAUSE {
                (self.talk, self.voiced) = (false, 0.0);
            }
        }
        voice
    }
    /// Somebody talks, gaps between the words included.
    pub fn talk(&self) -> bool {
        self.talk
    }
}

/// One step from `now` towards `to`: down fast, so that the first words are heard, and up gently.
pub fn towards(now: f32, to: f32, dt: f32) -> f32 {
    let x = to + (now - to) * (-dt / if to < now { 0.12 } else { 0.45 }).exp();
    if (x - to).abs() < 0.01 {
        to
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(e: &mut Ear, seconds: f32, level: impl Fn(usize) -> f32) -> usize {
        (0..(seconds * 10.0) as usize)
            .filter(|i| {
                e.hear(level(*i), 0.1);
                e.talk()
            })
            .count()
    }
    #[test]
    fn the_balance_leaves_the_louder_side_alone() {
        let at = |balance| Mix { balance, ..Default::default() }.gains();
        assert_eq!(at(0.5), (1.0, 1.0));
        assert_eq!(at(0.0), (1.0, 0.0));
        assert_eq!(at(1.0), (0.0, 1.0));
        assert_eq!(at(0.25), (1.0, 0.25));
        assert_eq!(at(f32::NAN), (1.0, 1.0));
        assert!(Mix::default().idle());
    }
    #[test]
    fn only_the_music_makes_way() {
        let m = Mix { balance: 0.5, music: vec!["MSEdge".into()] };
        assert_eq!(m.gain("msedge", false, true), UNDER);
        assert_eq!(m.gain("msedge", false, false), 1.0);
        assert_eq!(m.gain("game", false, true), 1.0);
        assert_eq!(m.gain("Discord", true, true), 1.0);
        assert!(!m.idle());
    }
    #[test]
    fn talk_is_heard_and_a_fan_is_not() {
        let mut e = Ear::default();
        assert_eq!(run(&mut e, 5.0, |_| 0.004), 0, "a silent line");
        assert_eq!(run(&mut e, 0.1, |_| 0.4), 0, "a click");
        run(&mut e, 2.0, |_| 0.0);
        // Words with a short gap in between: from the second moment on.
        let words = |i: usize| if i % 7 == 6 { 0.004 } else { 0.12 };
        assert_eq!(run(&mut e, 60.0, words), 599);
        assert!(run(&mut e, 3.0, |_| 0.0) <= 12, "back after a pause");
        // As it was in a call where nobody said a word.
        const NOISE: [f32; 26] =
            [0.029, 0.012, 0.015, 0.017, 0.018, 0.02, 0.025, 0.045, 0.044, 0.043, 0.037, 0.028, 0.021, 0.037, 0.057, 0.057, 0.045, 0.033, 0.027, 0.049, 0.05, 0.05, 0.035, 0.026, 0.017, 0.022];
        assert_eq!(run(&mut e, 60.0, |i| NOISE[i % 26]), 0);
        assert!(run(&mut e, 2.0, |i| if i % 7 == 6 { 0.03 } else { 0.18 }) >= 18, "and somebody talks over it");
        run(&mut e, 20.0, |_| 0.09);
        assert_eq!(run(&mut e, 20.0, |_| 0.09), 0, "used to a loud fan");
    }
    #[test]
    fn it_arrives() {
        let mut x = 1.0;
        let n = (0..100).take_while(|_| {
            x = towards(x, 0.3, 0.03);
            x != 0.3
        });
        assert!(n.count() < 25);
        assert_eq!(towards(0.995, 1.0, 0.03), 1.0);
    }
}
