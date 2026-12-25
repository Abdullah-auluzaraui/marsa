//! One passive BLE advertisement watcher shared by the drivers that read battery levels from
//! broadcasts (AirPods proximity messages and Google Fast Pair). It only listens; nothing is sent.
//! Port of ble_adverts.cpp / fastpair.cpp, using the `windows` crate's WinRT projection instead of
//! hand-written ABI declarations.
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows::Devices::Bluetooth::Advertisement::{BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementWatcherStatus, BluetoothLEScanningMode};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, IBuffer};

use crate::drivers::airpods;

/// Broadcasts are kept this long, and at most this many addresses (phones and earbuds nearby
/// rotate their random addresses every few minutes, so without limits a crowded place would grow
/// the map without end).
pub const KEEP_SECS: u64 = 300;
pub const MAX_ADDRESSES: usize = 64;

/// Inserts `v` for `addr`, drops entries older than `keep_secs`, and evicts the oldest entries
/// beyond `max`.
pub fn insert_bounded<V>(m: &mut HashMap<u64, V>, addr: u64, v: V, at: impl Fn(&V) -> Instant, keep_secs: u64, max: usize) {
    m.insert(addr, v);
    m.retain(|_, v| at(v).elapsed().as_secs() < keep_secs);
    while m.len() > max {
        let Some(oldest) = m.iter().min_by_key(|(_, v)| at(v)).map(|(k, _)| *k) else { break };
        m.remove(&oldest);
    }
}

// ---- watcher -----------------------------------------------------------------------------------

fn buffer_bytes(buf: &IBuffer) -> Option<Vec<u8>> {
    let len = buf.Length().ok()? as usize;
    let reader = DataReader::FromBuffer(buf).ok()?;
    let mut v = vec![0u8; len];
    reader.ReadBytes(&mut v).ok()?;
    Some(v)
}

static RECEIVED: AtomicUsize = AtomicUsize::new(0);

/// Number of advertisements received so far (diagnostics).
pub fn received_count() -> usize {
    RECEIVED.load(Ordering::Relaxed)
}

fn on_received(args: &BluetoothLEAdvertisementReceivedEventArgs) -> windows::core::Result<()> {
    RECEIVED.fetch_add(1, Ordering::Relaxed);
    let adv = args.Advertisement()?;
    let addr = args.BluetoothAddress()?;
    let rssi = args.RawSignalStrengthInDBm()? as i32;

    let mdata = adv.GetManufacturerDataByCompanyId(0x004C)?;
    for i in 0..mdata.Size()? {
        if let Some(bytes) = mdata.GetAt(i).and_then(|m| m.Data()).ok().and_then(|b| buffer_bytes(&b)) {
            airpods::on_advert(addr, rssi, &bytes);
        }
    }
    Ok(())
}

/// When the watcher last started listening: broadcasts heard after it are fresh.
static STARTED: Mutex<Option<Instant>> = Mutex::new(None);

/// When the current listening started (None = not listening yet).
pub fn listening_since() -> Option<Instant> {
    *STARTED.lock().ok()?
}

fn mark_started() {
    if let Ok(mut t) = STARTED.lock() {
        *t = Some(Instant::now());
    }
}

fn watcher() -> &'static Mutex<Option<BluetoothLEAdvertisementWatcher>> {
    static W: OnceLock<Mutex<Option<BluetoothLEAdvertisementWatcher>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(None))
}

/// Starts the watcher, or restarts it after the radio was switched off. Returns true when it was
/// just started, so the caller can give devices a moment (they broadcast every 1-2 s) to be heard.
pub fn ensure_watcher() -> bool {
    let Ok(mut guard) = watcher().lock() else { return false };
    if let Some(w) = guard.as_ref() {
        // A stop requested at the end of the previous read may still be in progress.
        for _ in 0..20 {
            if w.Status().ok() != Some(BluetoothLEAdvertisementWatcherStatus::Stopping) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let st = w.Status().unwrap_or(BluetoothLEAdvertisementWatcherStatus::Started);
        if st == BluetoothLEAdvertisementWatcherStatus::Stopped || st == BluetoothLEAdvertisementWatcherStatus::Aborted || st == BluetoothLEAdvertisementWatcherStatus::Created {
            let ok = w.Start().is_ok();
            if ok {
                mark_started();
            }
            return ok;
        }
        return false;
    }
    let start = || -> windows::core::Result<BluetoothLEAdvertisementWatcher> {
        let w = BluetoothLEAdvertisementWatcher::new()?;
        w.SetScanningMode(BluetoothLEScanningMode::Passive)?;
        w.Received(&TypedEventHandler::new(|_, args: windows::core::Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            if let Some(a) = args.as_ref() {
                let _ = on_received(a);
            }
            Ok(())
        }))?;
        w.Start()?;
        Ok(w)
    };
    match start() {
        Ok(w) => {
            mark_started();
            *guard = Some(w);
            true
        }
        Err(_) => false,
    }
}

// ---- GATT Battery Service (phones) --------------------------------------------------------------

/// Waits up to `ms` for a WinRT operation; cancels it when it takes longer.
pub(crate) fn wait<T: windows::core::RuntimeType + 'static>(op: windows_future::IAsyncOperation<T>, ms: u64) -> Option<T> {
    use windows_future::AsyncStatus;
    let end = Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        match op.Status().ok()? {
            AsyncStatus::Completed => return op.GetResults().ok(),
            AsyncStatus::Started => {}
            _ => return None,
        }
        if Instant::now() >= end {
            let _ = op.Cancel();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Stops listening until the next `ensure_watcher` (called at the end of every read). Broadcasts
/// heard so far stay available; the next read starts the watcher again and waits for fresh ones.
pub fn stop_watcher() {
    let Ok(guard) = watcher().lock() else { return };
    if let Some(w) = guard.as_ref()
        && w.Status().ok() == Some(BluetoothLEAdvertisementWatcherStatus::Started)
    {
        let _ = w.Stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadcast_caches_stay_bounded() {
        let mut m: HashMap<u64, Instant> = HashMap::new();
        for addr in 0..1000u64 {
            insert_bounded(&mut m, addr, Instant::now(), |v| *v, KEEP_SECS, MAX_ADDRESSES);
        }
        assert_eq!(m.len(), MAX_ADDRESSES);
        assert!(m.contains_key(&999)); // the newest stay
        // Entries past their time are dropped.
        let old = Instant::now() - std::time::Duration::from_secs(KEEP_SECS + 1);
        let mut m: HashMap<u64, Instant> = HashMap::from([(1, old), (2, old)]);
        insert_bounded(&mut m, 3, Instant::now(), |v| *v, KEEP_SECS, MAX_ADDRESSES);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![3]);
    }
}
