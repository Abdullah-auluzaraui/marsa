//! Batteries of wireless mice, keyboards, headsets and controllers, asked from the devices themselves.
//!
//! Everything beside this file is the work of the Wireless Battery project; see the README next to it.
#![cfg(windows)]
// Kept close to where it comes from, so that newer readers can be taken over without rewriting them.
#![allow(clippy::all, dead_code)]
mod audio;
mod ble;
mod compatible;
mod device;
mod drivers;
mod hid;
mod util;

use device::{DeviceKind, DeviceStatus};
use smooth_core::gear::{Gear, Kind};

/// Takes seconds: some devices only speak now and then. What sleeps keeps the number it had `before`.
pub fn read(before: &[Gear]) -> Vec<Gear> {
    compatible::poll().into_iter().filter_map(|d| gear(d, before)).collect()
}

fn gear(d: DeviceStatus, before: &[Gear]) -> Option<Gear> {
    let kind = match d.kind {
        DeviceKind::Headset | DeviceKind::Earbuds => Kind::Headset,
        DeviceKind::Keyboard => Kind::Keyboard,
        DeviceKind::Gamepad => Kind::Gamepad,
        _ => Kind::Mouse,
    };
    if d.connected && d.percent >= 0 {
        return Some(Gear { id: d.key, name: d.name, percent: d.percent.min(100) as u8, kind });
    }
    // Some do not give a number while they charge. And a receiver often cannot tell a sleeping mouse
    // from one that is off, and mice sleep all the time.
    let there = d.connected || d.asleep || matches!(kind, Kind::Mouse | Kind::Keyboard);
    before.iter().find(|g| there && g.id == d.key).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_sleeps_keeps_its_number() {
        let see = |key: &str, kind, percent, connected| DeviceStatus { key: key.into(), name: key.to_uppercase(), kind, percent, connected, ..Default::default() };
        let mouse = gear(see("x11", DeviceKind::Mouse, 62, true), &[]).unwrap();
        let headset = gear(see("cloud", DeviceKind::Earbuds, 180, true), &[]).unwrap();
        assert_eq!((mouse.percent, mouse.kind, headset.percent, headset.kind), (62, Kind::Mouse, 100, Kind::Headset));
        let before = [mouse.clone(), headset];
        assert_eq!(gear(see("x11", DeviceKind::Mouse, -1, false), &before), Some(mouse));
        assert_eq!(gear(see("cloud", DeviceKind::Headset, -1, false), &before), None);
        assert_eq!(gear(see("cloud", DeviceKind::Headset, -1, true), &before), Some(before[1].clone()));
        assert_eq!(gear(see("x11", DeviceKind::Mouse, -1, false), &[]), None);
    }
}
