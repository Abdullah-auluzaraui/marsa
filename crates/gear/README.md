# Batteries of wireless devices

`src/lib.rs` is Marsa's. Everything else in this folder comes from **[Wireless Battery](https://github.com/cngksy/wireless-battery)** 2.2.3
(commit [`3d3d0c6`](https://github.com/cngksy/wireless-battery/tree/3d3d0c62ffed04a586e855d18b441e3c65c8a062)), and the credit belongs to:

- [cngksy and the Wireless Battery contributors](https://github.com/cngksy/wireless-battery/graphs/contributors)
- [Ferloom and the BatteryHub contributors](https://github.com/ferloom/Wireless-Device-Battery-Monitor/graphs/contributors), who wrote most of the readers in Rust
- krisgfx9 and the original BatteryHub contributors, whose C++ program those are based on (`krisgfx9/Wireless-Device-Battery-Monitor`, no longer on GitHub)

Where the protocol of a device comes from ([HeadsetControl](https://github.com/Sapd/HeadsetControl) and many others) stands at the top of its file in
`src/drivers`. Licence: GPL-3.0-or-later; the text is in [LICENSE](../../LICENSE).

## Changed in December 2026

- Only the readers were taken: no window, tray, history, learning of new devices, updates or settings.
- `drivers/bluetooth.rs` was left out, and `drivers/generic.rs` passes over Bluetooth, since Marsa shows what Windows knows of those.
- `drivers/razer_blackshark_ps.rs`, which was switched off, and code that only the parts above used were removed.
- Formatted like the rest of Marsa.
- `drivers/attackshark.rs`: no level while a mouse is on power, the X11 on its cable, and waiting for a mouse to come off it.

## Trying it

`cargo run -p smooth-gear --example list` prints what it finds. A device that is missing or wrong is best checked against Wireless Battery itself first.
