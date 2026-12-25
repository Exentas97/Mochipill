#![windows_subsystem = "windows"]

mod app;
#[cfg(windows)]
mod ask;
#[cfg_attr(not(windows), path = "linux/menu.rs")]
mod menu;
#[cfg_attr(not(windows), path = "linux/window.rs")]
mod window;

fn main() -> island::draw::Result<()> {
    window::run()
}
