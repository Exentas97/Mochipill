// windows has unsafe calls and several kinds of brushes, linux does not
#![cfg_attr(not(windows), allow(unused_unsafe, clippy::useless_conversion))]

pub mod features;
pub mod model;
// both folders offer the same modules, each for its own system
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(not(windows), path = "linux/mod.rs")]
pub mod platform;
pub mod season;
pub mod settings;
pub mod ui;
