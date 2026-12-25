# Security

Please do not open a public issue for a security problem. Report it privately
through the repository's [Security tab](https://github.com/Exentas97/Mochipill/security).

Fixes are made for the latest release only.

## What the app can access

- It reads what is playing, the volume, battery, CPU, memory and other sensors, the
  titles of open windows, notifications of other apps, the last five copied texts and
  the names of finished downloads. All of it stays on your computer, and copied texts
  and notifications are only kept in memory.
- It collects no data. It uses the network for three things:
  - On Windows, it asks GitHub for a newer release and downloads it. The file must
    match the checksum published with it.
  - Once you choose a city, it asks Open-Meteo for the weather there.
  - On Linux, some players give a web address for the album cover, which it loads.
- On Windows, it writes one registry value, under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and only when you turn on
  startup in the installer. Uninstalling removes the value.
- On Linux, the package adds `/etc/xdg/autostart/mochipill.desktop`, so it starts when
  you sign in. It listens on your own session bus for notifications and media players.
