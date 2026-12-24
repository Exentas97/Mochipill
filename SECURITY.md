# Security

Please do not open a public issue for a security problem. Report it privately
through the repository's [Security tab](https://github.com/Exentas97/Dynamic-window-Island/security).

Fixes are made for the latest release only.

## What the app can access

- It reads the current media session, volume, battery, CPU and memory use from Windows.
- It makes no network requests and collects no data.
- It writes one registry value, under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and only when you turn on
  *Start with Windows*. Turning it off removes the value.
