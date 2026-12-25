#![windows_subsystem = "windows"]

mod app;
#[cfg(windows)]
#[path = "windows/ask.rs"]
mod ask;
#[cfg_attr(windows, path = "windows/menu.rs")]
#[cfg_attr(not(windows), path = "linux/menu.rs")]
mod menu;
#[cfg_attr(windows, path = "windows/window.rs")]
#[cfg_attr(not(windows), path = "linux/window.rs")]
mod window;

fn main() -> island::platform::draw::Result<()> {
    window::run()
}
