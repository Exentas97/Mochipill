#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    island::platform::helper::run();
}
