# Mochipill

[![CI](https://github.com/Exentas97/Mochipill/actions/workflows/ci.yml/badge.svg)](https://github.com/Exentas97/Mochipill/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A soft, bouncy island for your Windows or Linux desktop. Mochipill is a
lightweight, Dynamic Island-style widget written in pure Rust. No Electron, no
web view: one small program that draws itself.

<p align="center"><img src="docs/player.png" width="410" alt="Expanded media player with cover art, progress bar and controls"></p>

## Features

| | |
|---|---|
| <img src="docs/clock.png" width="300" alt="Clock pill"> | **Clock**, in gold on dark glass, with the battery level on laptops |
| <img src="docs/media.png" width="300" alt="Media pill"> | **Now playing** from Spotify, browsers and other players, with bars that follow the sound |
| <img src="docs/spotify.png" width="300" alt="Green water pouring into the pill"><br><img src="docs/youtube.png" width="300" alt="YouTube connected, with the pill full and glowing red"> | **Spotify, YouTube, Netflix, Discord and Steam** pour into the island when you open them |
| <img src="docs/dashboard.png" width="300" alt="Home page with time, CPU, RAM, weather and a quote"> | **Home** with the date, CPU and RAM, the weather and a quote for the day |
| <img src="docs/system.png" width="300" alt="System page"> | **System**: CPU, GPU and RAM in little lamps, their heat, every drive, internet speed, battery and running time |
| <img src="docs/calendar.png" width="300" alt="Calendar page"> | **Calendar** |
| <img src="docs/tools.png" width="300" alt="Timer and power buttons"> | **Timer**, and buttons to lock, sleep and restart |
| <img src="docs/clipboard.png" width="300" alt="Copied texts"> | **Clipboard history**: the last five copied texts, only kept in memory |
| <img src="docs/message.png" width="300" alt="A notification in the island"><br><img src="docs/call.png" width="300" alt="A call with answer and decline"> | **Notifications and calls** from other apps |
| <img src="docs/volume.png" width="300" alt="Volume pill"><br><img src="docs/charging.png" width="300" alt="Charging pill"><br><img src="docs/note.png" width="300" alt="Caps Lock notice"> | **Notices** for volume, charging, Caps Lock, finished downloads and more |
| <img src="docs/update.png" width="300" alt="Pink pill that says Update available"> | **Updates** itself when you click |

The light in the glass follows the day: blue at noon, amber at sunset, deep sapphire at
night. While music plays, it takes the colour of the cover.

It also hides itself while a full-screen app is in front, and clicks beside the
island go through to the window behind it.

## Install

Get Mochipill from the
[latest release](https://github.com/Exentas97/Mochipill/releases/latest):

- **`mochipill-setup.exe`** (from v0.2.0) installs it for your account, with a
  Start menu shortcut and an uninstaller. No administrator rights needed, except for
  CPU and case heat.
- **`mochipill.exe`** is the portable version. Just run it.

The Windows files are not code-signed, so Windows SmartScreen may show a warning the
first time.

### Ubuntu

From v0.2.0 there is a package for Ubuntu 22.04 and newer, on 64-bit Intel and AMD:

```sh
sudo apt install ./mochipill-linux-amd64.deb
mochipill &
```

It starts by itself the next time you sign in. On other distributions, make
`mochipill-linux-x86_64` executable and run it. It needs nothing else, but uses
`pactl` for the volume and `zenity` to ask for your city.

## Usage

- **Hover** or **click** to expand. The tabs along the top switch between the pages.
- **Click** the buttons to control playback, or the progress bar to seek.
- **Click the cover** in the player to open the app the music comes from.
- **Scroll** to change the volume, or drag the bar when it shows.
- **Right-click** to choose your city for the weather, to quit, or to put off an
  update. On Windows it also plays, pauses and skips songs on the player page, and
  clears the copied texts on the clipboard page. Everything else is on from the
  start, there is nothing to set up.
- **Sweep the snow** off the closed pill with the mouse in winter.
- **Notifications** from other apps are only read on your computer. Windows Settings,
  under Privacy, can stop apps from reading them.

### CPU and case heat on Windows

Windows only lets a driver read these two, so the installer brings everything that is
needed:

- [PawnIO](https://pawnio.eu), a signed open source driver,
- a small service that asks it for the temperatures while the pill is open. The pill
  itself never gets administrator rights.

Windows asks for an administrator once. If you say no, Mochipill still works, just without
these two. The anti-cheat of some games may not like sensor drivers. If that happens,
remove *Mochipill CPU and case heat* and *PawnIO* in Windows Settings. Updates do not
bring them back.

CPU heat works on Intel and on AMD Ryzen. Case heat depends on the motherboard. What is
not known stays hidden, and the speed of the CPU is shown instead of its heat.

If LibreHardwareMonitor (with its web server on), HWiNFO (with shared memory on), Core
Temp, AIDA64 or MSI Afterburner is already running, Mochipill can use that instead. On
Linux nothing has to be installed.

## Build

You need Windows 10 or 11 and [Rust](https://rustup.rs) with the Visual Studio
C++ build tools.

```powershell
git clone https://github.com/Exentas97/Mochipill
cd Mochipill
cargo build --release
.\target\release\mochipill.exe
```

No Visual Studio? Use Rust's GNU toolchain instead:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --release
```

To build the installer as well, install [Inno Setup 6](https://jrsoftware.org/isinfo.php)
and run `.\installer\build.ps1`. The result is placed in `dist`.

On Linux, `cargo build --release` is enough. `./installer/build.sh` makes the
package, after `rustup target add x86_64-unknown-linux-musl`.

## Project layout

| Path | Purpose |
|---|---|
| `src/main.rs`, `src/app.rs` | Starts the app and brings everything together |
| `src/model.rs` | What to show, and when |
| `src/settings.rs` | Fixed choices and the city |
| `src/ui/` | Sizes, springs, transitions, water and everything that is drawn |
| `src/features/` | Weather, calendar, timer, sensors, quotes, the hourly chime |
| `src/season/` | Decorations for Christmas, New Year and Eid |
| `src/windows/` | Window, drawing, music, sound, notifications and so on, for Windows |
| `src/linux/` | The same modules for Linux, with X11, D-Bus and its own drawing |
| `src/windows/helper/` | The service that reads CPU and case heat, its own small program |
| `installer/` | Makes the Windows installer and the Ubuntu package |
| `tests/`, `examples/` | Scripts that use the app like a person, and the pictures for this page |

Run the tests with `cargo test`. After a visual change, update the pictures with
`cargo run --example previews -- docs`.

## Known limits

- The portable version cannot replace itself. Its update pill opens the download
  page instead.
- Shows on the primary monitor only.
- On Linux, calls cannot be answered, the sound bars do not follow the real sound,
  and new versions have to be installed by hand.
- On Wayland it runs through XWayland. It cannot see windows of apps that use Wayland
  directly, so it stays on top of their full-screen windows, and only notices YouTube
  or Netflix in a browser that tells which site is playing.
- The normal Windows volume popup still appears as well.
- Notifications and calls also keep showing the usual Windows pop-up. Only calls that
  ring in such a pop-up can be answered, and a running call has to be ended in its app.
- The bar in games has no frame rate, because Windows only gives that to
  administrators. It cannot show over exclusive full screen.
- YouTube is recognised by the title of the browser window, so only when its tab
  is the one in front.

## Contributing

Issues and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md),
and see [CHANGELOG.md](CHANGELOG.md) for what is new.

## License

[MIT](LICENSE). The font, Sour Gummy, is under the
[SIL Open Font License](src/fonts/OFL.txt).

Mochipill is an independent project and is not affiliated with Apple,
Spotify, YouTube, Netflix, Discord or Steam. Their names and logos are trademarks of their owners.
