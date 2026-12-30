//! Wireless mice, keyboards, headsets and controllers.

#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    /// Stays the same while the name may not: a sleeping mouse does not say its model.
    pub id: String,
    pub name: String,
    /// Missing while it charges and does not say how far it is.
    pub percent: Option<u8>,
    pub charging: bool,
    pub kind: Kind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Headset,
    Keyboard,
    Gamepad,
}
impl Gear {
    pub fn low(&self) -> bool {
        !self.charging && self.percent.is_some_and(|p| p < 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_charges_is_not_low() {
        let gear = |percent, charging| Gear { id: "x11".into(), name: "X11".into(), percent, charging, kind: Kind::Mouse };
        assert!(gear(Some(19), false).low());
        assert!(!gear(Some(20), false).low());
        assert!(!gear(Some(19), true).low());
        assert!(!gear(None, true).low());
    }
}
