// windows has unsafe calls and several kinds of brushes, linux does not
#![cfg_attr(not(windows), allow(unused_unsafe, clippy::useless_conversion))]

pub mod anim;
#[cfg_attr(not(windows), path = "linux/apps.rs")]
pub mod apps;
#[cfg_attr(not(windows), path = "linux/audio.rs")]
pub mod audio;
pub mod calendar;
#[cfg_attr(not(windows), path = "linux/calls.rs")]
pub mod calls;
pub mod chime;
#[cfg(windows)]
pub mod clipboard;
pub mod corner;
#[cfg_attr(not(windows), path = "linux/downloads.rs")]
pub mod downloads;
#[cfg_attr(not(windows), path = "linux/draw.rs")]
pub mod draw;
pub mod fir;
pub mod firework;
#[cfg_attr(not(windows), path = "linux/gpu.rs")]
pub mod gpu;
#[cfg_attr(not(windows), path = "linux/http.rs")]
pub mod http;
#[cfg_attr(not(windows), path = "linux/inbox.rs")]
pub mod inbox;
pub mod layout;
pub mod light;
#[cfg_attr(not(windows), path = "linux/media.rs")]
pub mod media;
pub mod model;
pub mod moon;
pub mod motion;
#[cfg_attr(not(windows), path = "linux/power.rs")]
pub mod power;
pub mod quotes;
pub mod render;
pub mod scene;
pub mod season;
pub mod sensors;
pub mod settings;
pub mod sites;
#[cfg_attr(not(windows), path = "linux/system.rs")]
pub mod system;
#[cfg(not(windows))]
#[path = "linux/text.rs"]
pub mod text;
pub mod timer;
#[cfg_attr(not(windows), path = "linux/update.rs")]
pub mod update;
pub mod water;
pub mod weather;
#[cfg(not(windows))]
#[path = "linux/x.rs"]
pub mod x;
