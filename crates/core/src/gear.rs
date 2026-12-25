//! Wireless mice and headsets, as listed by the separate "Wireless Battery" program.

#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    pub name: String,
    pub percent: u8,
    pub kind: Kind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Headset,
    Keyboard,
}
impl Gear {
    pub fn low(&self) -> bool {
        self.percent < 20
    }
}

/// `Attack Shark X11  [2.4 GHz receiver]  62%   (xenta:FA60)`. What is off has no number. A mouse
/// left alone falls asleep and stops answering, so it keeps the number it had `before`.
pub fn read(list: &str, before: &[Gear]) -> Vec<Gear> {
    let line = |l: &str| {
        let (name, rest) = l.split_once("  ")?;
        let state = rest.split_once(']')?.1;
        if name.is_empty() {
            return None;
        }
        if state.trim_start().starts_with("asleep") {
            return before.iter().find(|g| g.name == name).cloned();
        }
        let head = &state[..state.find('%')?];
        let percent: u32 = head[head.trim_end_matches(|c: char| c.is_ascii_digit()).len()..].parse().ok()?;
        let low = l.to_lowercase();
        let kind = if low.contains("keyboard") {
            Kind::Keyboard
        } else if low.contains("headset") {
            Kind::Headset
        } else {
            Kind::Mouse
        };
        Some(Gear { name: name.into(), percent: percent.min(100) as u8, kind })
    };
    list.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_list() {
        let list = "Attack Shark X11  [2.4 GHz receiver]  62%   (xenta:FA60)\r\nHyperX Cloud 3  [HeadsetControl]  {HyperX}  off / not connected   (hsc:03F0:089D)\r\nCloud II  [HeadsetControl]  80%   (hsc:1)\r\n";
        let g = read(list, &[]);
        assert_eq!(g.iter().map(|g| (g.name.as_str(), g.percent, g.kind)).collect::<Vec<_>>(), [("Attack Shark X11", 62, Kind::Mouse), ("Cloud II", 80, Kind::Headset)]);
        // Asleep it keeps its number; switched off it does not.
        assert_eq!(read("Attack Shark X11  [2.4 GHz receiver]  asleep   (xenta:FA60)\nCloud II  [HeadsetControl]  off / not connected", &g), g[..1]);
        assert!(read("Attack Shark X11  [2.4 GHz receiver]  asleep", &[]).is_empty());
        assert!(["", "%", "a  ]%", "no devices", "ąę  [x]  ٪%"].iter().all(|t| read(t, &[]).is_empty()));
    }
}
