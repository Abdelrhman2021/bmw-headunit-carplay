# NBT CarPlay - free CarPlay installer for BMW NBT (iDrive 4)

A free one-click Windows installer that puts CarPlay / Android Auto on BMW NBT (iDrive 4) head units, from the
ENET cable or remotely. **[Download the latest version](../../releases/latest)**

Free for everyone: no licence, no account.

| | |
|---|---|
| ![The window](docs/screenshot.png) | ![An install in progress](docs/screenshot-install.png) |
| ![Remote install with the car link code](docs/screenshot-remote.png) | ![Check telling what to fix](docs/screenshot-check.png) |

## Why NBT CarPlay

- One Rust exe: nothing else to install, and it opens at once.
- It finds the head unit on the cable by itself and shows a progress bar while it installs.
- Every file is checked on the head unit as it is written, and files already there are not sent again: an install
  that was cut off carries on where it stopped.
- It installs into the free A/B slot, so the running system is never touched.
- **Check** says what to fix: the cable, the 500 mA setting, tapping Trust, Screen Time.
- Remote install with car-link, when the car is somewhere else.
- Free.

## What it does

- It finds the head unit on the ENET cable by itself (ports 22 and 31).
- It logs in as root. It tries the password you type, then `password.txt` / `known-passwords.txt` next to
  the exe, then the public default.
- It gets the official release zip of the open-source nbt-android-auto CarPlay package
  ([release](https://github.com/JayJay3071/nbt-android-auto/releases/tag/v2026.12.14)):
  - It uses a copy already on this PC (next to the exe or in Downloads) when that copy's sha256 matches the
    release.
  - Otherwise it downloads the zip from the project's GitHub release and checks the sha256.
  - It installs it exactly as released into the free A/B slot. Nothing else is written to the car.
- **Check** says what to fix. **Save logs** collects the head unit's logs into a zip. **Reboot** and
  **Uninstall** each need a second click.
- **Wireless (Radxa)** prepares and sets up a Radxa ZERO 3W bridge for wireless CarPlay.

Experimental: use at your own risk. Keep the car parked and a charger on the battery.

## Use

Double-click `NBT-CarPlay.exe`. The same actions work from a command prompt:

```
NBT-CarPlay install|check|logs|reboot|uninstall|radxa-sd|radxa-setup|radxa-check
    [--host IP] [--port N] [--user U] [--password PW] [--slot a|b] [--force] [--payload DIR] [--gateway IP] [--wifi SSID] [--code CARLINK-CODE] [--yes]
```

### Before you start

1. Windows laptop on its charger, ENET cable from the laptop to the car's OBD port.
2. Car battery good (or a charger on it), ignition ON, iDrive fully started.
3. HU Tool USB stick in the NBT's USB port (armrest): it stays in until the install is done.
4. Coding: REMOTE_HMI and TERMINAL_UI on in HU_NBT (E-Sys).
5. Click **Check** first, then **Install CarPlay**. Keep the ignition on 2 minutes after the restart.
6. Stick out, iPhone in (unlocked), tap Trust. The first connection takes up to 3 minutes.

## Remote install

You are at home; the customer is at the car with their own laptop.

- The customer needs: a Windows laptop on its charger, an ENET cable (OBD to laptop), a good car battery, the ignition
  on, the HU Tool SSH stick in the NBT's USB port, and REMOTE_HMI + TERMINAL_UI coded on (you can code that remotely).

### Way A: the installer stays on your PC

The customer gets only `car-link.exe`, a small link program (about 280 KB) with no installer inside.

1. Both laptops on the same VPN (any VPN app; free ones are fine). The customer: ENET cable in, ignition on.
2. Send the customer `car-link.exe`. They run it: it finds the head unit and shows a 6-digit code and the laptop's
   addresses. They read you the code and their VPN address. (Windows may ask about network access: Allow.)
3. On your PC: open "Remote install" in the window, type the address and the code. The status turns green ->
   **Check** -> **Install CarPlay**. The package (about 10 MB) goes over the internet.
4. The code works only for that session: closing car-link ends it, 10 wrong codes stop it, and it ends by itself
   after 3 hours. If the link drops mid-install, click **Install CarPlay** again: it carries on.

### Way B: remote desktop

Use any remote-desktop app the customer already has or likes: they share the code, you connect. The customer accepts
only the session you arranged, and closes the app when the install is done.

1. Copy `NBT-CarPlay.exe` to the customer's laptop.
2. Open it: green "Head unit connected" -> **Check** -> **Install CarPlay**. Nothing to type. Read the "Before you
   start" list above to the customer first.
3. The laptop does not sleep or lock during a job. If your remote link drops, the job keeps running on their laptop:
   reconnect and look at the result, or click "Open history" (every job is in `nbt-aa-history.txt`).
4. If the ENET link drops mid-install, click **Install CarPlay** again: it carries on. The running system is never
   touched.

After the restart (both ways): ignition on 2 minutes, stick out, iPhone in, Trust. A problem: **Check**, then
**Save logs**.

## Build

Rust stable (MSVC). From this folder: `cargo build --release`, and for the link program
`cargo build --release --manifest-path car-link/Cargo.toml` (standard library only). The exe icon and version details need the
Windows SDK's rc.exe; without it, the exe builds without them.

## Credits and licences

This installer is GPL-3.0-only ([LICENSE](LICENSE)), based on the open-source nbt-android-auto project. The CarPlay
package is not part of this program and stays under its own licences. The upstream notices, the licences and how the
package is checked are in [NOTICE.md](NOTICE.md) and on the app's About tab.

---

Made by [esysmax.com](https://esysmax.com)
