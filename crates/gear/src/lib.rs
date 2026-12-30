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

/// Waits up to `ms` for one that charges without a number to come off its cable, and gives `all` with what it
/// says then. Only listens, so it costs next to nothing. `None` if there is nothing to wait for, or it stayed.
pub fn unplugged(all: &[Gear], ms: u64) -> Option<Vec<Gear>> {
    let i = all.iter().position(|g| g.percent.is_none())?;
    let percent = drivers::attackshark::unplugged(&all[i].id, ms)?;
    let mut all = all.to_vec();
    (all[i].percent, all[i].charging) = (Some(percent.clamp(0, 100) as u8), false);
    Some(all)
}

fn gear(d: DeviceStatus, before: &[Gear]) -> Option<Gear> {
    let kind = match d.kind {
        DeviceKind::Headset | DeviceKind::Earbuds => Kind::Headset,
        DeviceKind::Keyboard => Kind::Keyboard,
        DeviceKind::Gamepad => Kind::Gamepad,
        _ => Kind::Mouse,
    };
    // Some do not give a number while they charge, and the one from before is no longer true.
    if d.connected && (d.percent >= 0 || d.charging) {
        return Some(Gear { id: d.key, name: d.name, percent: (d.percent >= 0).then(|| d.percent.min(100) as u8), charging: d.charging, kind });
    }
    // A receiver often cannot tell a sleeping mouse from one that is off, and mice sleep all the time.
    let there = d.connected || d.asleep || matches!(kind, Kind::Mouse | Kind::Keyboard);
    before.iter().find(|g| there && g.id == d.key && g.percent.is_some()).map(|g| Gear { charging: false, ..g.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_sleeps_keeps_its_number() {
        let see = |key: &str, kind, percent, connected| DeviceStatus { key: key.into(), name: key.to_uppercase(), kind, percent, connected, ..Default::default() };
        let mouse = gear(see("x11", DeviceKind::Mouse, 62, true), &[]).unwrap();
        let headset = gear(see("cloud", DeviceKind::Earbuds, 180, true), &[]).unwrap();
        assert_eq!((mouse.percent, mouse.kind, headset.percent, headset.kind), (Some(62), Kind::Mouse, Some(100), Kind::Headset));
        let before = [mouse.clone(), headset];
        assert_eq!(gear(see("x11", DeviceKind::Mouse, -1, false), &before), Some(mouse));
        assert_eq!(gear(see("cloud", DeviceKind::Headset, -1, false), &before), None);
        assert_eq!(gear(see("cloud", DeviceKind::Headset, -1, true), &before), Some(before[1].clone()));
        assert_eq!(gear(see("x11", DeviceKind::Mouse, -1, false), &[]), None);
    }
    #[test]
    fn what_charges_shows_no_old_number() {
        let see = |percent, connected, charging| DeviceStatus { key: "x11".into(), kind: DeviceKind::Mouse, percent, connected, charging, ..Default::default() };
        let before = gear(see(19, true, false), &[]).unwrap();
        let charging = gear(see(-1, true, true), &[before]).unwrap();
        assert_eq!((charging.percent, charging.charging), (None, true));
        // Off the cable and asleep at once: nobody knows how full it is.
        assert_eq!(gear(see(-1, false, false), &[charging]), None);
        // One that does say how far it is.
        let known = gear(see(40, true, true), &[]).unwrap();
        assert_eq!((known.percent, known.charging), (Some(40), true));
        assert!(!gear(see(-1, false, false), &[known]).unwrap().charging);
    }
}
