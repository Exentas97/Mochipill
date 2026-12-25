#![windows_subsystem = "windows"]

mod app;
mod ask;
mod menu;
mod window;

fn main() -> island::draw::Result<()> {
    window::run()
}
