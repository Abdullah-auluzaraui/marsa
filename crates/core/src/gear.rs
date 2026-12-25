//! Wireless mice, keyboards, headsets and controllers.

#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    /// Stays the same while the name may not: a sleeping mouse does not say its model.
    pub id: String,
    pub name: String,
    pub percent: u8,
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
        self.percent < 20
    }
}
