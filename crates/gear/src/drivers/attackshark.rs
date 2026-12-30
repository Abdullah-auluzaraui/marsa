//! Attack Shark mice (X1, X11 and others) on the Xenta 2.4 GHz receiver (VID 1D57, PID FA60), and
//! Delux M900 Pro / Inphic IN10 mice on its "KP 8K" sibling (PID FA65, see below).
//!
//! Protocol from Attack Shark Battery KDE by Gabriel Marques Ferrarezi (MIT,
//! gitlab.com/gabriel17166/Attack-Shark-Battery-KDE) and its Windows port
//! attackshark-battery-windows by daeoxide (MIT, github.com/daeoxide/attackshark-battery-windows).
//! The receiver's interface 2 (on Windows the collection with usage page 000A, 5-byte input)
//! pushes a frame about every 2 s on its own; nothing has to be sent:
//!
//!   03 MM 40 ST NN
//!   03     report ID
//!   MM     model marker, differs per mouse (E5, 55 on the X11, ...): not checked
//!   40     battery frame
//!   ST     01 on battery, 02 on power (not charging), 03 charging
//!   NN     battery level 0..100 % (frozen and approximate while on power)
//!
//! Link-blink frames (`03 MM 01 00 00`) are not battery frames. Right after the link comes up the
//! mouse may send one `03 MM 40 01 64` (100 %) that is wrong, so a frame counts only once the same
//! state and level were seen twice in a row. No frame within the timeout means the mouse is off
//! (the receiver stays enumerated).
//!
//! On a cable that carries data the X11 is 1D57:FA55 and the receiver goes silent (docs/PROTOCOL.md of
//! attackshark-battery-windows, facts only). On one that only carries power it stays on the receiver.
//! Either way NN is the level from before the cable: an X11 sent `03 55 40 03 1F` for 35 minutes and
//! `03 55 40 01 42` two seconds after it was unplugged (own capture, FA60). So no level on power.
//!
//! The same receiver family's 1D57:FA65 ("KP 8K") carries the Delux M900 Pro and Inphic IN10 mice
//! with the same frames. Delux M900 Pro: event 40 (model 3D / 30) as documented by
//! omarchy-delux-m900 (MIT, github.com/AeonArcHQ/omarchy-delux-m900, docs/re/findings.md, read off
//! DELUX.exe and real frames), event 41 (model 50) captured from hardware by the original C++
//! BatteryHub (GPL-3.0, src/drivers/misc_mice.cpp); Inphic model 73 / 74 from the original's
//! docs/inphic.md (Inphic HUB's model table). On FA65 state 02 means fully charged (100 %), 03
//! charging with the last measured level frozen. Event 41 is also sent by the Attack Shark V6.
//!
//! Model bytes on FA60, from the original's model table (misc_mice.cpp): 55 X11, 4E X3 Max, E5 V3
//! Pro, 24 V6, and 10 for the X6 / R1, which reports its level in tens (0..10: `03 10 40 01 09` is
//! 90 %, issue #8). 47 is the IO Nova SE on its dongle (`03 47 40 01 64`, USB capture in #172).
//!
//! On its USB cable the IO Nova SE is 1D57:2015 and sends the same frames itself, on interface 2
//! (the same 000A:0000 collection, report 03) every 2 s: `03 47 40 03 64` while charging (USB
//! capture with the dongle unplugged, #172).
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::HidDev;
use crate::util::hex4;

const VID: u16 = 0x1D57;
const RECEIVER: u16 = 0xFA60;
/// Delux / Inphic "KP 8K" receiver.
const RECEIVER_8K: u16 = 0xFA65;
/// Attack Shark X11 on its USB cable.
const CABLE_X11: u16 = 0xFA55;
/// IO Nova SE on its USB cable.
const CABLE_NOVA: u16 = 0x2015;
const ON_BATTERY: u8 = 0x01;
const ON_POWER: u8 = 0x02;
const CHARGING: u8 = 0x03;
/// Attack Shark X6 / R1: the level byte counts in tens (0..10).
const TENS_MODEL: u8 = 0x10;
/// Frames come about every 2 s; two matching ones are needed.
const WAIT_MS: u64 = 5500;

/// Decodes one input report (report ID included): Some((level, state)).
pub fn decode(r: &[u8]) -> Option<(i32, u8)> {
    if r.len() < 5 || r[0] != 0x03 || (r[2] != 0x40 && r[2] != 0x41) || r[4] > 100 {
        return None;
    }
    Some((r[4] as i32, r[3]))
}

/// Name for a receiver and the model byte (byte 1) of its frames.
pub fn model_name(pid: u16, model: u8) -> &'static str {
    match (pid, model) {
        (RECEIVER_8K, 0x30 | 0x3D | 0x50) => "Delux M900 Pro",
        (RECEIVER_8K, 0x73) => "Inphic IN10R MAX",
        (RECEIVER_8K, 0x74) => "Inphic IN10 MAX",
        (RECEIVER_8K, _) => "Wireless mouse",
        (_, 0x55) => "Attack Shark X11",
        (_, 0x4E) => "Attack Shark X3 Max",
        (_, 0xE5) => "Attack Shark V3 Pro",
        (_, 0x24) => "Attack Shark V6",
        (_, TENS_MODEL) => "Attack Shark X6 / R1",
        (_, 0x47) => "IO Nova SE",
        _ => "Attack Shark mouse",
    }
}

/// The level in percent for a frame's level byte: the X6 / R1 on FA60 counts in tens.
pub fn percent(pid: u16, model: u8, level: i32) -> i32 {
    if pid == RECEIVER && model == TENS_MODEL && level <= 10 { level * 10 } else { level }
}

/// Picks the reading from the frames seen during one poll: the first one confirmed by an equal
/// frame right after it, else the last one (unless it is the lone 100 % reconnect frame).
pub fn pick(frames: &[(i32, u8)]) -> Option<(i32, u8)> {
    if let Some(w) = frames.windows(2).find(|w| w[0] == w[1]) {
        return Some(w[0]);
    }
    match frames.last() {
        Some(&(100, ON_BATTERY)) if frames.len() == 1 => None,
        other => other.copied(),
    }
}

fn is_cable(pid: u16) -> bool {
    pid == CABLE_X11 || pid == CABLE_NOVA
}

fn base(pid: u16, model: Option<u8>) -> DeviceStatus {
    DeviceStatus {
        // One mouse, on its cable or not.
        key: format!("attackshark:{}", hex4(if is_cable(pid) { RECEIVER } else { pid })),
        name: model_name(pid, model.unwrap_or(0)).into(),
        kind: DeviceKind::Mouse,
        via: if is_cable(pid) { "USB cable" } else { "2.4 GHz receiver" }.into(),
        hw: Some((VID, pid)),
        grace_sec: 60,
        ..Default::default()
    }
}

/// Some(((level, state), model byte of the last battery frame)).
fn read_frames(d: &HidDev) -> Option<((i32, u8), u8)> {
    let end = crate::util::Deadline::in_ms(WAIT_MS);
    let mut frames = Vec::new();
    let mut model = 0;
    loop {
        let left = end.left_ms();
        if left == 0 {
            return pick(&frames).map(|f| (f, model));
        }
        let Some(r) = d.read(left) else { continue };
        if let Some(f) = decode(&r) {
            model = r[1];
            if frames.last() == Some(&f) {
                return Some((f, model)); // confirmed
            }
            frames.push(f);
        }
    }
}

pub fn poll(ctx: &mut PollContext) {
    for (vid, pid) in ctx.products(VID) {
        if pid == CABLE_X11 {
            ctx.add(DeviceStatus { charging: true, detail: "charging".into(), ..base(pid, Some(0x55)) }, vid, pid);
            continue;
        }
        if pid != RECEIVER && pid != RECEIVER_8K && pid != CABLE_NOVA {
            continue;
        }
        // The battery collection: page 000A (or a vendor page) with a 5-byte input report.
        let mut colls = ctx.find(vid, pid, |c| (c.page() == 0x000A || c.page() >= 0xFF00) && c.in_len() >= 5);
        if colls.is_empty() {
            continue;
        }
        colls.sort_by_key(|c| c.page() != 0x000A); // the status collection first
        let mut found = None;
        for c in &colls {
            let Some(d) = HidDev::open_read_only(c) else { continue };
            found = read_frames(&d);
            if found.is_some() {
                break;
            }
        }
        // A cable with no frames is not a mouse that is off: leave it out.
        if found.is_some() || pid != CABLE_NOVA {
            ctx.add(status(pid, found), vid, pid);
        }
    }
}

fn status(pid: u16, found: Option<((i32, u8), u8)>) -> DeviceStatus {
    match found {
        // KP 8K receiver: state 02 is "fully charged", shown as 100 %.
        Some(((_, ON_POWER), model)) if pid == RECEIVER_8K => DeviceStatus { percent: 100, full: true, charging: true, detail: "fully charged".into(), ..base(pid, Some(model)) },
        // On power 02 and 03 take turns once it is nearly full, and the level is an old one in both.
        Some(((_, ON_POWER | CHARGING), model)) => DeviceStatus { charging: true, detail: "charging".into(), ..base(pid, Some(model)) },
        Some(((level, state), model)) => {
            DeviceStatus { percent: percent(pid, model, level), detail: if state == ON_BATTERY { String::new() } else { format!("state {state:02X}") }, ..base(pid, Some(model)) }
        }
        None => DeviceStatus { connected: false, ..base(pid, None) },
    }
}

/// The level once the mouse with this key runs on its battery again, if that happens within `ms`.
/// The receiver is the one to listen to, whichever cable the mouse is on.
pub fn unplugged(key: &str, ms: u64) -> Option<i32> {
    let pid = [RECEIVER, RECEIVER_8K].into_iter().find(|p| base(*p, None).key == key)?;
    let c = crate::device::colls_of(VID, pid).into_iter().find(|c| c.page() == 0x000A && c.in_len() >= 5)?;
    let d = HidDev::open_read_only(&c)?;
    let end = crate::util::Deadline::in_ms(ms);
    // Nothing comes at the end of the time, and when the receiver is pulled out.
    off_cable(pid, std::iter::from_fn(|| d.read(end.left_ms())))
}

/// The first frame on battery may be the wrong 100 %, or a loose plug. The second one counts.
fn off_cable(pid: u16, frames: impl Iterator<Item = Vec<u8>>) -> Option<i32> {
    let mut before = false;
    for r in frames {
        let Some((level, state)) = decode(&r) else { continue };
        if state == ON_BATTERY && before {
            return Some(percent(pid, r[1], level));
        }
        before = state == ON_BATTERY;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_model_marker() {
        assert_eq!(decode(&[0x03, 0xE5, 0x40, 0x01, 0x4B]), Some((75, ON_BATTERY)));
        assert_eq!(decode(&[0x03, 0x55, 0x40, 0x03, 0x32]), Some((50, CHARGING)));
        assert_eq!(decode(&[0x03, 0x00, 0x40, 0x02, 0x50]), Some((80, ON_POWER)));
    }

    #[test]
    fn delux_and_inphic_frames() {
        // omarchy-delux-m900 findings.md: with the cable / without it.
        assert_eq!(decode(&[0x03, 0x3D, 0x40, 0x03, 0x46]), Some((70, CHARGING)));
        assert_eq!(decode(&[0x03, 0x3D, 0x40, 0x01, 0x4D]), Some((77, ON_BATTERY)));
        // Event 41 (M900 Pro model 50, Inphic, Attack Shark V6).
        assert_eq!(decode(&[0x03, 0x73, 0x41, 0x01, 0x64]), Some((100, ON_BATTERY)));
        assert_eq!(decode(&[0x03, 0x50, 0x41, 0x01, 0x3C]), Some((60, ON_BATTERY)));
        assert_eq!(decode(&[0x03, 0x3D, 0x50, 0x00, 0x06]), None); // command ACK, not power
        assert_eq!(model_name(RECEIVER_8K, 0x3D), "Delux M900 Pro");
        assert_eq!(model_name(RECEIVER_8K, 0x50), "Delux M900 Pro");
        assert_eq!(model_name(RECEIVER_8K, 0x73), "Inphic IN10R MAX");
        assert_eq!(model_name(RECEIVER_8K, 0x99), "Wireless mouse");
        assert_eq!(model_name(RECEIVER, 0x3D), "Attack Shark mouse");
    }

    #[test]
    fn x6_counts_in_tens() {
        // Issue #8: an X6 at 100 % sends 03 10 40 01 09 (the top tier).
        let (level, _) = decode(&[0x03, 0x10, 0x40, 0x01, 0x09]).unwrap();
        assert_eq!(percent(RECEIVER, 0x10, level), 90);
        assert_eq!(percent(RECEIVER, 0x10, 10), 100);
        assert_eq!(percent(RECEIVER, 0x47, 100), 100);
        assert_eq!(percent(RECEIVER_8K, 0x10, 9), 9);
        assert_eq!(model_name(RECEIVER, 0x10), "Attack Shark X6 / R1");
        assert_eq!(model_name(RECEIVER, 0x47), "IO Nova SE");
    }

    #[test]
    fn nova_se_on_its_cable() {
        // #172, 1D57:2015 with the dongle unplugged.
        assert_eq!(decode(&[0x03, 0x47, 0x40, 0x03, 0x64]), Some((100, CHARGING)));
        assert_eq!(model_name(CABLE_NOVA, 0x47), "IO Nova SE");
        assert_eq!(percent(CABLE_NOVA, 0x47, 100), 100);
        assert_eq!(base(CABLE_NOVA, Some(0x47)).via, "USB cable");
    }

    #[test]
    fn no_level_on_power() {
        for state in [ON_POWER, CHARGING] {
            let s = status(RECEIVER, Some(((31, state), 0x55)));
            assert_eq!((s.percent, s.charging, s.connected), (-1, true, true));
        }
        let s = status(RECEIVER, Some(((66, ON_BATTERY), 0x55)));
        assert_eq!((s.percent, s.charging), (66, false));
        let s = status(RECEIVER_8K, Some(((50, ON_POWER), 0x3D)));
        assert_eq!((s.percent, s.full), (100, true));
        // The same mouse on both ways, so the silent receiver is not a second one.
        assert_eq!(base(CABLE_X11, Some(0x55)).key, base(RECEIVER, None).key);
    }

    #[test]
    fn off_the_cable() {
        let level = |f: &[[u8; 5]]| off_cable(RECEIVER, f.iter().map(|r| r.to_vec()));
        let (cable, wrong, real) = ([3, 0x55, 0x40, 3, 0x1F], [3, 0x55, 0x40, 1, 100], [3, 0x55, 0x40, 1, 0x42]);
        assert_eq!(level(&[cable, cable, real, real]), Some(66));
        assert_eq!(level(&[cable, wrong, real]), Some(66));
        assert_eq!(level(&[cable, wrong, cable, wrong, cable]), None);
        assert_eq!(level(&[]), None);
    }

    #[test]
    fn not_battery_frames() {
        assert_eq!(decode(&[0x03, 0xE5, 0x01, 0x00, 0x00]), None);
        assert_eq!(decode(&[0x03, 0xE5, 0x40, 0x01, 0xC8]), None);
        assert_eq!(decode(&[0x03, 0xE5, 0x40]), None);
        assert_eq!(decode(&[0x02, 0xE5, 0x40, 0x01, 0x32]), None);
    }

    #[test]
    fn confirmation() {
        // Reconnect frame alone is not trusted; the real level confirmed twice wins.
        assert_eq!(pick(&[(100, ON_BATTERY)]), None);
        assert_eq!(pick(&[(100, ON_BATTERY), (62, ON_BATTERY), (62, ON_BATTERY)]), Some((62, ON_BATTERY)));
        assert_eq!(pick(&[(62, ON_BATTERY)]), Some((62, ON_BATTERY)));
        assert_eq!(pick(&[]), None);
    }
}
