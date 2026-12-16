# MAX Screen for NBT by E-Sys MAX - works with Apple CarPlay

A free Windows installer by E-Sys MAX ([esysmax.com](https://esysmax.com)) for the [nbt-android-auto](https://github.com/JayJay3071/nbt-android-auto) CarPlay /
Android Auto package on BMW NBT head units. It is based on nbt-android-auto by JayJay3071, Valentin Radu,
nanaisu.

Free for everyone: no licence, no account, and no E-Sys MAX needed.

## What it does

- It finds the head unit on the ENET cable by itself (ports 22 and 31).
- It logs in as root. It tries the password you type, then `password.txt` / `known-passwords.txt` next to
  the exe, then the public default.
- It gets the official CarPlay release zip:
  - It uses a copy already on this PC (next to the exe or in Downloads) when that copy's sha256 matches the
    release.
  - Otherwise it downloads the zip from the project's GitHub release and checks the sha256.
  - It installs the zip exactly as released into the free A/B slot.
- **Check** says what to fix. **Save logs** collects the head unit's logs into a zip. **Reboot** and
  **Uninstall** each need a second click.
- **Wireless (Radxa)** prepares and sets up a Radxa ZERO 3W bridge for wireless CarPlay.

Experimental: use at your own risk. Keep the car parked and a charger on the battery.

## Use

Double-click `MAX-Screen-for-NBT.exe`. The same actions work from a command prompt:

```
MAX-Screen-for-NBT install|check|logs|reboot|uninstall|radxa-sd|radxa-setup|radxa-check
    [--host IP] [--port N] [--user U] [--password PW] [--slot a|b] [--force] [--payload DIR] [--gateway IP] [--wifi SSID] [--yes]
```

## Build

Rust stable (MSVC). From this folder: `cargo build --release`. The exe icon and version details need the
Windows SDK's rc.exe; without it, the exe builds without them.

## Licence

GPL-3.0-only: see [LICENSE](LICENSE). See [NOTICE.md](NOTICE.md) for:

- the upstream notices;
- the licences of the CarPlay package, which is not part of this program and stays under its own licences;
- how the package is checked.
