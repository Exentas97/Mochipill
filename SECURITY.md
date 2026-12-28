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
- On Windows, the installer adds two more things in places only administrators can
  change. Windows asks first, and the rest works without them:
  - PawnIO, a signed driver, exactly as its author publishes it. The build checks its
    SHA-256.
  - The service `MochipillHeat`. It runs as the system account, because the driver only
    listens to administrators, but without most of that account's rights. It has no
    network code. It reads the temperature of the processor and of the board's sensor
    chip. To reach the sensors it selects them on the chip, and on some chips it switches
    monitoring on first. It never changes fans, voltages or speeds. Other programs of
    people at the computer can read these temperatures too, and ask for new ones,
    nothing else.
- On Windows, while the pill is open, it asks LibreHardwareMonitor on your own computer
  (`127.0.0.1:8085`) for temperatures, and looks for the shared memory of HWiNFO, Core
  Temp, AIDA64 and MSI Afterburner. It only reads, and nothing is sent anywhere.
- On Windows, it writes one registry value, under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and only when you turn on
  startup in the installer. Uninstalling removes the value.
- On Linux, the package adds `/etc/xdg/autostart/mochipill.desktop`, so it starts when
  you sign in. It listens on your own session bus for notifications and media players.
