//! What time it is elsewhere, as Windows knows it: no list of our own, and nothing online.
use crate::util::{now, reg_keys, text};
use windows::core::HSTRING;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Time::*;

const ALL: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Time Zones";

/// Every time zone: its key, and what Windows calls it, with some of its cities.
pub fn all() -> Vec<(String, String)> {
    let name = |key: &str| {
        let mut k = HKEY::default();
        let mut b = [0u16; 256];
        unsafe {
            RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("{ALL}\\{key}")), None, KEY_READ, &mut k).ok().ok()?;
            // In the language of Windows, if that is there.
            let ok = RegLoadMUIStringW(k, &HSTRING::from("MUI_Display"), Some(windows::core::PWSTR(b.as_mut_ptr())), 512, None, 0, None).is_ok();
            let _ = RegCloseKey(k);
            ok.then(|| text(&b)).or_else(|| crate::util::reg_text(HKEY_LOCAL_MACHINE, &format!("{ALL}\\{key}"), "Display"))
        }
    };
    reg_keys(HKEY_LOCAL_MACHINE, ALL).into_iter().filter_map(|k| Some((k.clone(), name(&k)?))).collect()
}

/// Seconds that the clocks of a zone are ahead of UTC right now.
pub fn ahead(key: &str) -> Option<i64> {
    let zone = |i| {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        (unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } == 0).then_some(z)
    };
    let z = (0..).map_while(zone).find(|z| text(&z.TimeZoneKeyName) == key)?;
    unsafe {
        let ticks = |s: i64| (s + 11_644_473_600) * 10_000_000;
        let (utc, mut there) = (ticks(now()), SYSTEMTIME::default());
        let mut s = SYSTEMTIME::default();
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: utc as u32, dwHighDateTime: (utc >> 32) as u32 }, &mut s).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(Some(&z), &s, &mut there).ok()?;
        let mut f = FILETIME::default();
        SystemTimeToFileTime(&there, &mut f).ok()?;
        Some((((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) - utc) / 10_000_000)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn riyadh_is_three_hours_ahead_all_year() {
        assert_eq!(super::ahead("Arab Standard Time"), Some(3 * 3600));
        assert_eq!(super::ahead("Nowhere"), None);
        let all = super::all();
        assert!(all.len() > 100 && all.iter().any(|z| z.0 == "Arab Standard Time" && z.1.contains("03:00")));
    }
}
