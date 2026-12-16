<p align="center"><img src="icon/esys-max-logo.png" alt="E-Sys MAX" width="360"></p>

# MAX Screen for NBT by E-Sys MAX - works with Apple CarPlay

A free Windows installer by E-Sys MAX ([esysmax.com](https://esysmax.com)) that puts CarPlay / Android Auto on BMW NBT
(iDrive 4) head units. It installs the nbt-android-auto package
([official release](https://github.com/JayJay3071/nbt-android-auto/releases/tag/v2026.12.14)).

Free for everyone: no licence, no account, and no E-Sys MAX needed.

## What it does

- It finds the head unit on the ENET cable by itself (ports 22 and 31).
- It logs in as root. It tries the password you type, then `password.txt` / `known-passwords.txt` next to
  the exe, then the public default.
- It gets the official CarPlay release zip:
  - It uses a copy already on this PC (next to the exe or in Downloads) when that copy's sha256 matches the
    release.
  - Otherwise it downloads the zip from the project's GitHub release and checks the sha256.
  - It installs it exactly as released into the free A/B slot. Nothing else is written to the car.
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

1. The customer installs AnyDesk ([anydesk.com/download](https://anydesk.com/download)) and sends you the AnyDesk
   number. You connect. (The window's "Before you start" part has a "Remote help: get AnyDesk" button.)
2. Copy `MAX-Screen-for-NBT.exe` to the customer's laptop.
3. Open it: green "Head unit connected" -> **Check** -> **Install CarPlay**. Nothing to type. Read the "Before you
   start" list above to the customer first.
4. The laptop does not sleep or lock during a job. If your remote link drops, the job keeps running on their laptop:
   reconnect and look at the result, or click "Open history" (every job is in `nbt-aa-history.txt`).
5. If the ENET link drops mid-install, click **Install CarPlay** again: it carries on. The running system is never
   touched.
6. After the restart: ignition on 2 minutes, stick out, iPhone in, Trust. A problem: **Check**, then **Save logs**.

## Build

Rust stable (MSVC). From this folder: `cargo build --release`. The exe icon and version details need the
Windows SDK's rc.exe; without it, the exe builds without them.

## Credits and licences

This installer is GPL-3.0-only ([LICENSE](LICENSE)). It is based on nbt-android-auto by JayJay3071, Valentin Radu and
nanaisu. The CarPlay package is not part of this program and stays under its own licences. The upstream notices, the
licences and how the package is checked are in [NOTICE.md](NOTICE.md).
