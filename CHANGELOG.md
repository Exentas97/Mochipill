# Changelog

Notable changes to this project. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- CPU heat and case heat on the system page. On Windows, the installer
  adds a small service and the signed PawnIO driver for this, and asks for an
  administrator once. No other program is needed, but if LibreHardwareMonitor, HWiNFO,
  Core Temp, AIDA64 or MSI Afterburner is running, that works too.
- Every drive is shown, not only the first two. With more than six, click the card to
  see the rest. A drive that is almost full turns red.
- The speed of the CPU, and how much memory is in use.

### Changed

- The system page is wide instead of tall, with numbers made of little lamps.
- On a narrow screen everything is a little smaller, so the widest page still fits.
- The 7 leans, so it no longer looks like a 1.

### Removed

- The speed of the GPU fan.

### Fixed

- Board heat stays hidden on computers that always report the same number.

## [0.4.0] - 2026-12-27

### Added

- A winter picture at the bottom of the home page on Windows, with a snowman, a tree
  and lanterns under a cold blue sky.

### Changed

- The visitors at the end of December are gone. On Linux the snowman stays.
- The weather is only in the right-click menu of the clock, the music pill and the
  home page.

### Fixed

- The player stays open while a browser tab loads the next song.

## [0.3.0] - 2026-12-26

### Added

- Snow in December, January and February. It falls behind the text, piles up on the
  island and hangs from it as icicles. Sweep it off with the mouse.
- Visitors on the home page from 24 to 30 December, a countdown on New Year's Eve
  and a greeting on New Year's Day.
- On Windows, the right-click menu plays, pauses and skips songs on the player page,
  and clears the copied texts on the clipboard page.

### Changed

- All text is in a new, rounder font, Sour Gummy, which comes with the app.

## [0.2.0] - 2026-12-25

### Added

- Runs on Linux too, with a package for Ubuntu.
- Installer with a Start menu shortcut, optional startup with Windows, and an
  uninstaller. It closes a running copy before updating.
- App icon.
- Opening Spotify, YouTube, Netflix, Discord or Steam pours water into the island,
  in its own colour, which splashes to both sides, fills it and glows around the
  logo.
- Updates itself. New versions are downloaded in the background and wait behind a
  pink *Update available* pill until you click it.
- Tabs in the open island, and a system page with CPU, RAM, GPU use, temperature and
  fan, the heat of the board, free disk space, internet speed, battery time left and
  how long the computer has been running.
- A notice when the battery is fully charged.
- Notices when Caps Lock or Num Lock changes, and when the CPU or RAM stays nearly
  full, and when a download finishes. Click that one to see the file.
- Weather on the home page, once you choose a city in the right-click menu. It comes
  from [Open-Meteo](https://open-meteo.com/), which only gets the place of that
  city. Rain, snow and stars move behind the page when it is like that outside.
- Month calendar in the open island.
- Timer. While it runs, a line along the bottom of the clock shows what is left.
- The last five copied texts, one click away. They are only kept in memory, and what
  password managers mark as private is left out.
- Lock, sleep and restart buttons. Restart asks first.
- A frosted fir branch with warm lights for Christmas, a golden firework for New Year
  and a thin new moon for Eid.
- Music pauses when the computer is locked.
- A soft chime every hour.
- A short greeting after you sign in to Windows.
- A quote for every day on the home page.
- CPU, GPU and heat in a small bar during full screen games. Clicks go through it.
- Notifications from other apps, as long as Windows allows it. A click opens the app.
- Calls that ring in a Windows notification can be answered or declined from the
  island.
- Click the cover in the player to open the app that is playing.
- When the song changes, the pill grows for a moment to show the new title, artist
  and cover.
- A thin line along the bottom of the music pill shows how far the song is.
- Scroll on the island to change the volume, or drag the volume bar.

### Changed

- The clock always shows 12 hours.
- New look: dark polished glass with gold details. The light inside it follows the time
  of day, and takes the colour of the album cover while music plays.
- Larger artwork and controls, and calmer motion.
- CPU and RAM are rings on the home page, which turn orange when nearly full.
- The player and dashboard open and close as one movement: the clock or song title
  grows into place, the cover comes out of the pill, and the rest follows in turn.
- While a song is paused, the player shows the time where the sound bars were. The
  clock glides there when the player opens.
- Numbers count and bars glide to new values instead of jumping.
- The clock, song titles, icons and buttons fade into their next state. When the
  minute changes, only the digits that differ move.
- Slides in from the top edge and back out for full-screen apps, instead of
  appearing and vanishing.
- Song titles too long for the player scroll while it is open.
- Long song titles fade out at the edge instead of ending in dots.
- The cover and sound bars glide from the small pill into the player.
- Covers and their colours fade into each other when the song changes.
- Charging and low battery show the charge as a line of light along the lower edge.
- *Start with Windows* moved from the right-click menu to the installer.

### Fixed

- The island no longer freezes half open while the right-click menu is showing.
- Changing between the clock and the music pill is animated instead of jumping.
- The installer and the app show their version in the file details.

## [0.1.0] - 2026-12-25

First version.

### Added

- Clock pill, with battery level on laptops.
- Now-playing pill and expanded player with cover art, seeking and controls.
- Volume, charging and low-battery notices.
- Dashboard with date, CPU and RAM.
- Hides while a full-screen app is in front.
- *Start with Windows* and *Quit* in the right-click menu.

[Unreleased]: https://github.com/Exentas97/Mochipill/compare/v0.4.0...main
[0.4.0]: https://github.com/Exentas97/Mochipill/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Exentas97/Mochipill/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Exentas97/Mochipill/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Exentas97/Mochipill/releases/tag/v0.1.0
