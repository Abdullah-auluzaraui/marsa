//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod calc;
pub mod codes;
pub mod config;
pub mod currency;
pub mod date;
pub mod discord;
pub mod downs;
pub mod edit;
pub mod feeds;
pub mod gear;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod lyrics;
pub mod mail;
pub mod mix;
pub mod night;
pub mod quickadd;
pub mod release;
pub mod remind;
pub mod removal;
pub mod search;
pub mod session;
pub mod stash;
pub mod store;
pub mod tabs;
pub mod tasks;
pub mod toast;
pub mod units;
pub mod usage;
pub mod zones;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Marsa";
