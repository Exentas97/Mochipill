# Security

Please do not open a public issue for a security problem. Report it privately
through the repository's [Security tab](https://github.com/Exentas97/Mochipill/security).

Fixes are made for the latest release only.

## What the app can access

- It reads the current media session, volume, battery, CPU and memory use from Windows.
- It collects no data. The only network use is asking GitHub for a newer release
  and downloading it. The file must match the checksum published with it.
- It writes one registry value, under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and only when you turn on
  startup in the installer. Uninstalling removes the value.
