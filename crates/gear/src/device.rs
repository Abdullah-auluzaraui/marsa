//! Device model and the driver chain (port of devices.h / devices.cpp / drivers.h).
use std::collections::BTreeSet;

use crate::drivers;
use crate::hid::{self, HidColl};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeviceKind {
    #[default]
    Other,
    Mouse,
    Headset,
    Keyboard,
    Gamepad,
    Phone,
    Microphone,
    /// In-ear headphones (a left and a right bud).
    Earbuds,
    /// A speaker (e.g. a portable Bluetooth box). Append new kinds: this is serialised by number.
    Speaker,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buds {
    pub left: i32,
    pub right: i32,
    pub left_charging: bool,
    pub right_charging: bool,
    /// The charging case: level and whether it charges, when the device reports it.
    pub case: Option<(i32, bool)>,
}

impl Buds {
    /// Level and charging state of the bud with the lower level (None when neither reports).
    pub fn weaker(&self) -> Option<(i32, bool)> {
        [(self.left, self.left_charging), (self.right, self.right_charging)].into_iter().filter(|b| b.0 >= 0).min_by_key(|b| b.0)
    }
}

/// One battery-powered device, as seen during a single poll.
#[derive(Clone, Debug)]
pub struct DeviceStatus {
    /// Stable identity across polls.
    pub key: String,
    pub name: String,
    /// "2.4 GHz receiver", "Bluetooth", "USB cable", ...
    pub via: String,
    pub kind: DeviceKind,
    /// 0..=100, or -1 when unknown right now.
    pub percent: i32,
    /// Extra breakdown, e.g. "L 80%, R 75%, case 40%".
    pub detail: String,
    /// Earbuds that report each bud: their levels (`percent` is the lower one in use).
    pub buds: Option<Buds>,
    /// Set when the device only reports coarse levels ("Low", "Full", ...).
    pub level_text: String,
    /// Level of the spare battery in the device's charging dock; None = no dock, or it is empty.
    pub dock_percent: Option<i32>,
    pub charging: bool,
    /// On power and fully charged.
    pub full: bool,
    pub asleep: bool,
    /// false: receiver present, device switched off.
    pub connected: bool,
    pub millivolts: i32,
    /// Keep showing the last value this long if the device stops answering.
    pub grace_sec: u32,
    pub vid: u16,
    /// The USB / HID product (vid, pid) the device is read through - its receiver, cable or BT HID
    /// link - or None when it is not read over HID (Bluetooth properties, BLE broadcasts, XInput).
    /// When that hardware is gone, the device is gone too (not "asleep").
    pub hw: Option<(u16, u16)>,
}

impl Default for DeviceStatus {
    fn default() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            via: String::new(),
            kind: DeviceKind::Other,
            percent: -1,
            detail: String::new(),
            buds: None,
            level_text: String::new(),
            dock_percent: None,
            charging: false,
            full: false,
            asleep: false,
            connected: true,
            millivolts: 0,
            grace_sec: 0,
            vid: 0,
            hw: None,
        }
    }
}

/// Shared state handed through the driver chain. A driver claims a (vid, pid) once it has handled
/// it, so the generic fallbacks further down do not report it twice.
#[derive(Default)]
pub struct PollContext {
    pub colls: Vec<HidColl>,
    pub claimed: BTreeSet<(u16, u16)>,
    pub out: Vec<DeviceStatus>,
}

impl PollContext {
    pub fn is_claimed(&self, vid: u16, pid: u16) -> bool {
        self.claimed.contains(&(vid, pid))
    }
    pub fn claim(&mut self, vid: u16, pid: u16) {
        self.claimed.insert((vid, pid));
    }
    pub fn add(&mut self, mut s: DeviceStatus, vid: u16, pid: u16) {
        if s.vid == 0 {
            s.vid = vid;
        }
        self.out.push(s);
        self.claim(vid, pid);
    }
    /// Distinct (vid, pid) pairs of one vendor that are not claimed yet.
    pub fn products(&self, vid: u16) -> Vec<(u16, u16)> {
        let set: BTreeSet<(u16, u16)> = self.colls.iter().filter(|c| c.vid == vid && !self.is_claimed(c.vid, c.pid)).map(|c| (c.vid, c.pid)).collect();
        set.into_iter().collect()
    }
    /// Collections of one product matching `pred` (cloned so drivers can mutate the context).
    pub fn find(&self, vid: u16, pid: u16, pred: impl Fn(&HidColl) -> bool) -> Vec<HidColl> {
        self.colls.iter().filter(|c| c.vid == vid && c.pid == pid && pred(c)).cloned().collect()
    }
}

/// What the last read found, for a driver that owns a device nobody else may see.
static HID_CACHE: std::sync::Mutex<Vec<HidColl>> = std::sync::Mutex::new(Vec::new());

/// HID (vid, pid) pairs hidden from the driver chain. The Logitech G435's older dongle
/// (046D:0ACB) answers only in bootloader mode, which pauses its own audio (issue #10), so no
/// driver may probe it blindly; the G435 driver owns it and reads it by itself, but only while
/// its audio is silent (`colls_of`). The newer dongle (046D:0ADF) is handled by that driver
/// through the normal chain.
const NEVER_TOUCH: [(u16, u16); 1] = [(0x046D, 0x0ACB)];

fn hid_collections() -> Vec<HidColl> {
    let colls = hid::enum_hid();
    *HID_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = colls.clone();
    colls
}

/// Collections of one (vid, pid) straight from the cache, ignoring the NEVER_TOUCH filter - for
/// the driver that owns such a device; nothing else in the chain ever sees them.
pub fn colls_of(vid: u16, pid: u16) -> Vec<HidColl> {
    HID_CACHE.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|c| c.vid == vid && c.pid == pid).cloned().collect()
}

/// Queries every supported device, enumerating them first. Blocking (a second or two); call from a
/// worker thread.
pub fn poll_all_devices() -> Vec<DeviceStatus> {
    in_mta(|| poll_with(hid_collections()))
}

/// Runs `f` on this thread joined to the MTA, then stops the broadcast listening.
fn in_mta(f: impl FnOnce() -> Vec<DeviceStatus>) -> Vec<DeviceStatus> {
    // WinRT (BLE watcher, Windows.Gaming.Input) needs the poll thread in the MTA. The shared BLE
    // watcher outlives each poll thread, so the MTA is kept alive once for the whole process
    // (CoIncrementMTAUsage); each thread then joins it and leaves it again (balanced).
    static MTA: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    MTA.get_or_init(|| unsafe {
        // The cookie is deliberately never released: the MTA lives as long as the process.
        let _ = windows::Win32::System::Com::CoIncrementMTAUsage();
    });
    struct Apartment(bool);
    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe { windows::Win32::System::WinRT::RoUninitialize() };
            }
        }
    }
    let _apartment = Apartment(unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED) }.is_ok());
    let out = f();
    // Broadcast listening is only needed while reading; between reads it would keep waking the
    // process for every Bluetooth LE advertisement nearby.
    crate::ble::stop_watcher();
    out
}

fn poll_with(colls: Vec<HidColl>) -> Vec<DeviceStatus> {
    let colls: Vec<HidColl> = colls.into_iter().filter(|c| !NEVER_TOUCH.contains(&(c.vid, c.pid))).collect();
    let mut ctx = PollContext { colls, ..Default::default() };
    // Vendor drivers first, generic fallbacks last (same order as the original chain).
    drivers::blackshark_v3pro_pc::poll(&mut ctx);
    drivers::extended_csharp::poll(&mut ctx);
    drivers::delux_m800_pro::poll(&mut ctx);
    drivers::sony_pulse3d::poll(&mut ctx);
    drivers::steelseries_gg::poll(&mut ctx);
    drivers::steelseries::poll(&mut ctx);
    drivers::logitech_g321::poll(&mut ctx);
    drivers::logitech_prox2::poll(&mut ctx);
    drivers::logitech_g435::poll(&mut ctx);
    drivers::logitech_g735::poll(&mut ctx);
    drivers::logitech_g533::poll(&mut ctx);
    drivers::logitech_g930::poll(&mut ctx);
    drivers::astro::poll(&mut ctx);
    drivers::astro_a50_gen4::poll(&mut ctx);
    drivers::logitech::poll(&mut ctx);
    drivers::blackshark_v3x::poll(&mut ctx);
    drivers::kraken_v3pro::poll(&mut ctx);
    drivers::razer::poll(&mut ctx);
    drivers::roccat::poll(&mut ctx);
    drivers::fnatic::poll(&mut ctx);
    drivers::attackshark::poll(&mut ctx);
    drivers::blackshark::poll(&mut ctx);
    drivers::wlmouse::poll(&mut ctx);
    drivers::hitscan::poll(&mut ctx);
    drivers::gwolves::poll(&mut ctx);
    drivers::inzone::poll(&mut ctx);
    drivers::betop::poll(&mut ctx);
    drivers::hyperx::poll(&mut ctx);
    drivers::hyperx_ngenuity::poll(&mut ctx);
    drivers::blackshark_v2pro::poll(&mut ctx);
    drivers::corsair::poll(&mut ctx);
    drivers::corsair_bragi::poll(&mut ctx);
    drivers::aula::poll(&mut ctx);
    drivers::atk::poll(&mut ctx);
    drivers::atk_serial::poll(&mut ctx);
    drivers::mchose::poll(&mut ctx);
    drivers::evision::poll(&mut ctx);
    drivers::darmoshark::poll(&mut ctx);
    drivers::darmoshark_m3pro::poll(&mut ctx);
    drivers::sonix::poll(&mut ctx);
    drivers::compx::poll(&mut ctx);
    drivers::compx_extra::poll(&mut ctx);
    drivers::aula_mouse::poll(&mut ctx);
    drivers::mchose_modern::poll(&mut ctx);
    drivers::ajazz_aj139::poll(&mut ctx);
    drivers::hyperx_core::poll(&mut ctx);
    drivers::areson::poll(&mut ctx);
    drivers::razer_nari::poll(&mut ctx);
    drivers::rog_pelta::poll(&mut ctx);
    drivers::atk_mercury::poll(&mut ctx);
    drivers::rongyuan::poll(&mut ctx);
    drivers::mchose_v9::poll(&mut ctx);
    drivers::barracuda_chroma::poll(&mut ctx);
    drivers::barracuda_x::poll(&mut ctx);
    drivers::hyperx_cloud2::poll(&mut ctx);
    drivers::turtlebeach_atlas::poll(&mut ctx);
    drivers::rawm::poll(&mut ctx);
    drivers::rapoo::poll(&mut ctx);
    drivers::ninjutso::poll(&mut ctx);
    drivers::jabra::poll(&mut ctx);
    drivers::jbl_quantum800::poll(&mut ctx);
    drivers::zowie::poll(&mut ctx);
    drivers::nzxt::poll(&mut ctx);
    drivers::keychron::poll(&mut ctx);
    drivers::keychron_nape::poll(&mut ctx);
    drivers::via_dongle::poll(&mut ctx);
    drivers::hyperx_flight::poll(&mut ctx); // tested on hardware (PR #93); before hyperx_legacy
    drivers::hyperx_legacy::poll(&mut ctx);
    drivers::drivercore::poll(&mut ctx);
    drivers::flydigi::poll(&mut ctx);
    drivers::gamesir::poll(&mut ctx);
    drivers::sinowealth::poll(&mut ctx);
    drivers::endgame_4k::poll(&mut ctx);
    drivers::mchose_glw::poll(&mut ctx);
    drivers::mchose_g3::poll(&mut ctx);
    drivers::ajazz_aj179::poll(&mut ctx);
    drivers::ajazz_8k::poll(&mut ctx);
    drivers::aula_hub::poll(&mut ctx);
    drivers::mchose_x9::poll(&mut ctx);
    drivers::mchose_v9pro2::poll(&mut ctx);
    drivers::piao::poll(&mut ctx);
    drivers::dareu::poll(&mut ctx);
    drivers::dareu_em901x::poll(&mut ctx);
    drivers::magegee::poll(&mut ctx);
    drivers::niceboy::poll(&mut ctx);
    drivers::raigor::poll(&mut ctx);
    drivers::fractal::poll(&mut ctx);
    drivers::audeze::poll(&mut ctx);
    drivers::incott::poll(&mut ctx);
    drivers::asus_mouse::poll(&mut ctx);
    drivers::rog_omni::poll(&mut ctx);
    drivers::machenike::poll(&mut ctx);
    drivers::eweadn_x23::poll(&mut ctx);
    drivers::playstation::poll(&mut ctx);
    drivers::steam::poll(&mut ctx); // listen-only; up to 5 s per live puck slot on a full read
    drivers::moto_buds::poll(&mut ctx);
    drivers::airpods::poll(&mut ctx);
    drivers::generic::poll(&mut ctx);
    drivers::xinput::poll(&mut ctx);
    ctx.out
}

#[cfg(test)]
mod missing_tests {
    use super::*;
    #[test]
    fn weaker_bud_is_shown() {
        let b = Buds { left: 80, right: 40, left_charging: false, right_charging: true, case: None };
        assert_eq!(b.weaker(), Some((40, true)));
        assert_eq!(Buds { left: -1, right: 70, ..Default::default() }.weaker(), Some((70, false)));
        assert_eq!(Buds { left: -1, right: -1, ..Default::default() }.weaker(), None);
    }
}
