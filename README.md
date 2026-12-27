# NBT CarPlay - free CarPlay installer for BMW NBT (iDrive 4)

**By [esysmax](https://esysmax.com)**

A free one-click Windows installer that puts CarPlay / Android Auto on BMW NBT (iDrive 4) head units, CarPlay
Advanced Settings on NBT EVO (iDrive 5 / 6: it improves CarPlay that already works, it does not activate it) and Android Auto or Apple CarPlay on EntryNav2 head units, from the ENET cable or remotely. **[Download the latest version](../../releases/latest)**

**New: Apple CarPlay on CIC (iDrive 3, BMW 2009-2013)**, from a USB stick, no cable and no SSH:
[CIC steps and the 3 checks](#carplay-on-cic). **New: more apps** (myNBT Apps, HUD Plus, ID6 Apps, BoostDeck, ShiftDeck, Engine
Fault Codes, and the mgu Store with every iDrive 7 / 8 app): [see the list](#more-apps-hud-plus-id6-apps-boostdeck-shiftdeck-engine-fault-codes-idrive-78).

Free for everyone: no licence, no account.

> **New in 1.3.0:** the newest CarPlay + Android Auto for the original NBT (2026.12.25.154, by valinet, JayJay3071 and nanaisu).
> - **Wireless is built in**, for iPhone and Android, with four USB Wi-Fi sticks: [which ones and how](#wireless-on-the-original-nbt-experimental). The old wireless add-on comes off by itself.
> - **iPhone on the cable:** the package's authors fixed iPhones that dropped off before "Trust".
> - **After the update tick your phone once** in the car: [how](#carplay-stays-away-after-an-update-nbt). Your settings stay, and the version before stays next to the new one.
> - **By esysmax:** Check says when no phone is ticked or the Wi-Fi stick is not a supported one, an emergency USB stick for an [NBT that restarts again and again](#the-nbt-restarts-again-and-again), and the wireless logs in Save logs.
> - **Save logs is safer to share:** street names, phone names and numbers, positions, the VIN, Wi-Fi names and passwords are taken out where the app knows them. Still look through the zip before you post it.
> - **Install stopped at the same file again and again** ([#64](../../issues/64)): after a lost link big files now go in small pieces.
> - **Restarting:** some cars do not react to the volume knob. The app now says what to do then.
> - **Check** no longer says "All good" when the CarPlay service is not running. It says what to do.
>
> **Not fixed yet in 1.3.0:**
> - **HUD arrow cut off at the bottom** ([#67](../../issues/67)) and **no sound with some 2012 / 2013 NBT software:** the CarPlay authors have newer
>   versions for these, still in testing. We add them when they are ready.
> - **Wireless drops, or does not come back after you change a setting** ([#61](../../issues/61), [#69](../../issues/69)): the new CarPlay version may help, nobody has confirmed it.
> - **iPhone keeps dropping on the cable:** the steps under **Fixes** help some cars, not all.
> - **CarPlay does not show up after the install** ([#71](../../issues/71), [#73](../../issues/73)): often the coding, Check tells you which. Some cars are still unsolved.
> - **CIC: CarPlay stops after 40 to 60 minutes** ([#74](../../issues/74)). **MINI F56: "No signal" for some seconds at the start** ([#65](../../issues/65)).
> - **EntryNav2 with full storage** ([#35](../../issues/35), [#72](../../issues/72)). **SSH that no unlock opens** ([#76](../../issues/76)).
> - **Never tried in a real car yet:** this version was tested on simulated head units only.
>
> **From 1.2.6** (fixes by esysmax):
> - **Wireless on the original NBT installs again.** 1.2.4 and 1.2.5 stopped with E38 "Android Auto is running" although it was not.
> - **iPhone keeps connecting and dropping on the cable:** what helped other owners, [here](#iphone-keeps-connecting-and-dropping-nbt-cable) and in the app under **Fixes**.
> - **mgu Store (iDrive 7 / 8):** works with its author's new installer.
> - **Newer versions:** myNBT Apps 1.3.3, ID6 Apps 2.1.2, Android Auto for NBT EVO 1.9.134 and MGU-SSH 1.4.1.
>
> **From 1.2.5:**
> - **Open SSH with the USB stick:** the steps now say 10 minutes and then a restart, with a **Reboot head unit** button right there.
> - **No sound in CarPlay or Android Auto (NBT):** what to change in the car, [here](#no-sound-in-carplay-or-android-auto-nbt) and in the app under **Fixes**.
>
> **From 1.2.4:** four newer apps, and fixes.
> - **Wireless on the original NBT, nbt-wireless 2026.12.25:** Android phones that were on the car's Bluetooth but never started
>   wireless Android Auto are now woken up by the NBT itself. Wireless CarPlay also works without the `BTAS_IAP` coding. It works
>   only with the CarPlay version this app installs, so the app now checks that first and changes nothing when it does not fit.
> - **Apple CarPlay on EntryNav2 0.4.3:** no more head unit restart when CarPlay starts with *Car speakers* on while Bluetooth music
>   plays; the car's Bluetooth stays connected; the telephone key on the wheel hangs up.
> - **myNBT Apps 1.3.0:** new Temperatures, Tuning Health, Fault Memory and xDrive apps, four dashboard styles, mph and °F.
> - **ID6 Apps 2.1.1:** new MDrive app (power, G-force, tyres, drive recording) and 24 new looks.
> - **Fixes by esysmax:** wireless reads the CarPlay version before it writes anything; Start with car refuses when it would stay
>   silent; big app downloads are unpacked piece by piece; a PC keeps its internet while the Radxa is plugged into it.
>
> **From 1.2.3:** wireless on the original NBT installs without the false "Read-back mismatch" error, and Android Auto on CIC can also be the newest AAPlugin 1.1.3, for many more CIC versions. From 1.2.2: on the Radxa page you pick your home Wi-Fi from a list, **Make it normal again** brings back a USB stick or SD card, and **Stop** ends the writing. From 1.2.1: **Make SD card** puts your Wi-Fi on the Radxa's card also when Windows shows no drive for it. From 1.2.0: a new window with a menu on the left (your car, then the tools), a link when a newer version is out, and **Save logs** says what is wrong and what to do.
>
> **Since 1.1.3:** every error has a [code](#error-codes) and says what to do, and the app finds out by itself why no head unit answers.
>
> **Since 1.1.2:** copy and paste, a Show button for passwords, links that open, and the right SD card image for the Radxa.
>
> **Since 1.1.1: wireless CarPlay and Android Auto on the original NBT**, with one small USB Wi-Fi adapter
> ([how](#wireless-on-the-original-nbt-experimental)). It is **experimental**: its author counts more than 10 cars where it works,
> we have not tried it in ours yet. Get the cable CarPlay working first. Also new: myNBT Apps, CIC CarPlay 2026.12.16, ID6 Apps 2.1.0.

> **Early access: not yet tested on iDrive 6/7** (NBT EVO, EntryNav2, iDrive 7 / 8). Every app for those head units is its author's
> official release, but this app's steps for them were never proven on a real car of that kind. Only the original NBT
> (iDrive 4) rows are not early access.

### Quick start

1. Open SSH on the head unit once (see the box below), plug the ENET cable into the car, ignition on, wait until iDrive
   has started.
2. Open `NBT-CarPlay.exe`. When it says **Head unit connected**, click **Check** (the head unit's default password is
   tried by itself; if your unlock set another root password, type it).
3. Under **Apps**, every add-on is listed under the head unit it is for (after Check, yours comes first). Click
   **Install** on the one you want; **Remove** takes it off again (second click to confirm). Something wrong? Every
   error says what to do.

> **No internet in the car? Fine.** The release zip carries the apps' official packages (folder `packages`, each
> unchanged, under its own licence, see `packages/README.txt`), and the app checks each one: Install works in the
> car without internet. Only the app without that folder? Open it once with internet: it gets them by itself. The Apps
> list says "Ready for the car without internet" when all are there. Only HUD Plus, the **Open** buttons (other
> authors' own programs) and the CIC stick download the first time: click them once at home. (Command line: `NBT-CarPlay.exe prefetch`.)

> **The window (1.2.0):** a menu on the left. Under **Your car**: NBT, NBT EVO, EntryNav2, iDrive 7 / 8 and CIC, each
> with only its own apps; a green dot marks the one on the cable. Under **Tools**: NBT Open SSH, NBT Wireless (Radxa) and
> Install for someone. **Save logs** now also says what is wrong and what to do.

> **Updates:** the app looks on GitHub at start and shows a link when a newer version is out (also **About** >
> **Check for updates**). Nothing about your PC or car is sent, and nothing is installed by itself.

> **SSH closed? Just click Install.** A stock NBT has SSH closed. On an original NBT, **Install** then opens the
> **NBT Open SSH** page with the steps: the app puts the built-in HU Tool unlock file on a USB stick, you start Software update
> in iDrive with the stick in, and as soon as the head unit answers the app makes SSH permanent and installs by itself.
> (NBT EVO / EntryNav2: their own SSH unlock, or FeatureInstaller with a feature code.) Not sure what is missing? Click
> **Save logs**: it saves a report that says so.

> **NBT EVO, another free way to open SSH:** [Bavarian SSH Client](https://ssh.bavarian-aa.uk/) (Windows, macOS,
> Linux, Android) opens SSH over the ENET cable until the next restart, no Python needed. In NBT CarPlay: NBT EVO >
> **Turn SSH on (until restart)** > **Open SSH client** downloads it from its author's page, checks it against the
> SHA-256 shown there and opens it unchanged. It is a separate free tool by its own author, not in our zip. If anyone
> sells it to you, it is a scam.

### Open SSH (original NBT)

![The NBT Open SSH page](docs/screenshot-openssh.png)

This is the known, public way, in the **NBT Open SSH** page. The commands it sends are the standard NBT ones that enable SSH
and Telnet (`sysetshell` > `connect` > `login Diagnose` > `setk SYS_DEBUG=0x01` > `store`) — the same ones used over the
debug serial port; here they run over the SSH the HU Tool stick opens, so no serial adapter and no opening the unit:

1. The unlock file is **built in**: HU Tool's NBT-SSH file, shared with its author's permission
   ([notices/PERMISSION-hutool-nbt-ssh.txt](notices/PERMISSION-hutool-nbt-ssh.txt)). Nothing to download. To use your
   own file instead, drop it on the window.
2. **Prepare USB stick**: put one USB stick in. The button asks once more (it erases the stick), then formats it FAT32,
   copies the file onto it as `UPD12345.bin` and reads it back. Leave only that one stick in. It only ever touches a
   removable USB drive, never a disk in the laptop. A stick already empty and FAT32 is not reformatted.
3. In the car: ignition on, ENET cable in, stick into the NBT's USB port, iDrive > Settings > Software update >
   Update software. iDrive then says "Operation currently not available" (or another error): normal. Leave the stick
   in for 10 minutes, ignition on. Then click **Reboot head unit** (same page; or hold the volume knob about 30 seconds, some cars do not react to that), stick still in. About 2 minutes later
   SSH answers on port 31 and the app finds it. No green light after 5 minutes: do this step again. Still nothing: leave the stick in with the ignition on for 30 minutes, no restart (one
   owner's NBT needed that).
4. **Make SSH permanent**: the app types the guide's lines in `sysetshell` (`connect`, `login Diagnose`,
   `setk SYS_DEBUG=0x01`, `store`), reads the value back and stores only if every answer was clean. Then Install.
   Afterwards: stick out, lock the car and let it sleep; from then on SSH answers on port 22 without the stick.

**Who does what.** The unlock itself is done by the head unit, not by this app:

| Step | Who | What happens |
|---|---|---|
| Unlock file | HU Tool (built in, with its author's permission) | A small update file for the NBT. |
| USB stick | This app | Formats the stick FAT32 (after a second click; removable USB only), copies the file as `UPD12345.bin`, reads it back. |
| Software update | The head unit | iDrive reads the stick, the file starts SSH on port 31 (and turns the head unit's firewall off). The file stays on the head unit after the stick is out: see *BMW online services* below. iDrive shows "Operation currently not available" or another error: normal, nothing was flashed. |
| Connect | This app | Finds the head unit on port 31 and logs in with the head unit's default password by itself. Check and Install already work now, while the stick is in ("USB mode"). |
| Make permanent | This app | Sets `SYS_DEBUG` to 1 so SSH stays on port 22 after the car sleeps, without the stick. A refused step stops before anything is saved ("Nothing was written"): you stay in USB mode and can still install. |

**Which head units:** the original NBT (iDrive 4). Not NBT EVO (iDrive 5 / 6) and not EntryNav2: their SSH is opened
another way (their rows in the Apps list say how). If the head unit gives no port 31 after the update, the stick or the file is
the problem: the stick must hold only that one file, FAT32, and the update must be started from iDrive's menu.

**My BMW, remote lock, BMW Online or the automatic clock stopped after the unlock?** The unlock file keeps starting with the
head unit and switches off the filter BMW's own online connection runs through. Apps > NBT > **BMW online services** >
**Fix** moves the file's start entry (`/var/opt/sys/srm.cfg`) aside and restarts the head unit; CarPlay stays. It needs SSH
on port 22 (step 4 done, car slept once) and changes nothing without it. **Undo** puts the entry back. Found by owners of
the [nbt-android-auto](https://github.com/JayJay3071/nbt-android-auto/issues/195) project, who got their services back this
way; not tried on a car by us. SSH gone afterwards? The stick opens it again. Command line: `online-fix`, `online-undo`.

At your own risk. BMW's dealer diagnostic may then list a fault that the head unit was accessed. Command line:
`NBT-CarPlay ssh-stick [--file X.bin] [--drive E:]` and `NBT-CarPlay ssh-open`.

It finds the car on any ENET setup: a plain ENET cable (169.254 addresses) or an adapter or router that hands out other
addresses. It asks the same way E-Sys does (BMW's vehicle discovery) and only ever looks at a network where a BMW
gateway answered, never at your home network. Every error comes with a plain "What to do" line.

### iDrive controller does nothing in CarPlay (NBT)

CarPlay starts and the phone connects, but the iDrive controller does nothing in it, and CarPlay is missing from the
audio sources? On older NBT software the CarPlay package cannot reach the controller (the head unit's control link is an
older version than the package asks for; nbt-android-auto issues
[#93](https://github.com/JayJay3071/nbt-android-auto/issues/93) and
[#203](https://github.com/JayJay3071/nbt-android-auto/issues/203)). **Check** says so; then click **Fix iDrive
controller**: it adds one setting line (`NBT_MOST_MINOR=3`) to the package's start file, only when the head unit's
controller log shows exactly this problem, and restarts the head unit. **Undo controller fix** takes the line out again.
After a CarPlay update, click it again. This fixes the controller; media audio on those head units is not solved yet.

### iPhone keeps connecting and dropping (NBT, cable)

CarPlay goes round and round: switching the iPhone, connecting, checking, starting again. Other owners' tests in
[#157](https://github.com/JayJay3071/nbt-android-auto/issues/157) and
[#245](https://github.com/JayJay3071/nbt-android-auto/issues/245) of the CarPlay package point to the USB link. In this order:

1. **Update the iPhone.** Several reports are from iOS 27.2.1; for one of those owners iOS 27.3 ended it, for another it did not.
2. **A very short data cable** (about 20 cm), straight into the armrest USB port, no hub, no extension. This helped most often.
3. On the car's screen hold **BACK**, press **OPTION**, **Settings** > **Connections** > **Wired** > tick **Limit supplied power for connected device**, plug in again.

Still? Try once more, click **Check**, then **Save logs**, and attach the file to an issue here.

### No sound in CarPlay or Android Auto (NBT)

On the car's screen hold **BACK**, press **OPTION**, then **Settings** > **Sound** > **Playback method**: choose **Legacy (F6)**, then
**Reboot head unit**. This helped owners in [#44](../../issues/44) and [#43](../../issues/43). On some older NBT software it does not
([#21](../../issues/21)), and there is no fix for that yet.

### CarPlay stays away after an update (NBT)

Since 1.3.0 the NBT uses only phones you ticked. Do it once per phone: phone in, hold **BACK**, press **OPTION**, then
**Settings** > **Connections** > **Wired** (or **Wireless**) and tick it. The Radxa board counts as a phone on the cable: tick it too.

### The NBT restarts again and again

1. Phone and Wi-Fi stick out of the USB port. Most owners' restarts came only with a phone in.
2. Still restarting? In the app: **Fixes** > *NBT restarts again and again* > **Make emergency stick**. It puts one small file
   (`disable_aacp.txt`) on a FAT32 USB stick. Stick into the NBT, then click **Reboot head unit**
   (ENET cable in, needs no SSH) or hold the volume knob until iDrive goes off and starts again. Some cars do not react to the
   knob: lock the car, keep the key away for 10 to 30 minutes, then ignition on. With the
   stick in, it starts without CarPlay. Then click **Remove**. The CarPlay authors have not tried this stick in a car yet.
3. A new version that crashes in its first 2 minutes is not started again by itself: the NBT goes back to the version before.

Until 1.2.6 the package also stopped by itself after three quick restarts with a phone in. The new package does not have that any
more, so step 1 and 2 are what to do.

### Side view or top view camera restarts the NBT

A known problem of the CarPlay package up to app version 1.2.6 (nbt-android-auto issues
[#168](https://github.com/JayJay3071/nbt-android-auto/issues/168) and
[#204](https://github.com/JayJay3071/nbt-android-auto/issues/204)). The package in 1.3.0 takes CarPlay's picture off when the side
view opens, which its authors made for this. We have not tried it in a car with those cameras: test it parked first. It still
restarts? Leave the side view button alone while CarPlay is installed, or **Remove** it. Nothing is damaged by such a restart.

▶ **[Watch the video on YouTube](https://youtu.be/piITFvpaNPk)** · Follow on [Instagram @esysmax](https://www.instagram.com/esysmax/)

**Thanks to the people who made this possible.** NBT CarPlay only installs their work, unchanged; all the credit for
what runs in the car goes to them:

- **JayJay3071, Valentin Radu (valinet) and nanaisu**: [nbt-android-auto](https://github.com/JayJay3071/nbt-android-auto),
  CarPlay and Android Auto on NBT
- **Jiraiya43**: [EntryNav2-Android-Auto](https://github.com/Jiraiya43/EntryNav2-Android-Auto), Android Auto on EntryNav2
- **Oğuz Karcan (oguzkarcan)**: [EntryNav2-CarPlay](https://github.com/oguzkarcan/EntryNav2-CarPlay), Apple CarPlay
  on EntryNav2
- **st1ng**: [CarPlay Advanced Settings](https://github.com/st1ng/nbtevo-carplay-advanced), full-screen CarPlay, knob
  and HUD directions on NBT EVO
- **nanaisu**: [NBT-AAD](https://github.com/Sq00ky/Supra-iDrive6-Android-Auto), Android Auto on NBT EVO
- **josemalm32**: [AAPlugin](https://github.com/josemalm32/bmw-cic-androidauto), Android Auto on CIC HIGH
- **bmw-cic-mmi contributors**: [CPPlugin](https://github.com/wdijahah/bmw-cic-mmi), Apple CarPlay on CIC HIGH
- **HU Tool's author**: the NBT-SSH unlock file built into the NBT Open SSH page, shared with permission

If it helps you, give their projects a star on GitHub.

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
- **Check** says what to fix: the cable, the power limit, ticking the phone, tapping Trust, Screen Time.
- Remote install with car-link, when the car is somewhere else.
- Free.

## What it does

- It finds the head unit on the ENET cable by itself (ports 22 and 31).
- It logs in as root. It tries the password you type, then `password.txt` / `known-passwords.txt` next to
  the exe, then the public defaults (NBT's, then EntryNav2's).
- It shows the head unit's SSH key (SHA256) in every job. Give it back with `--host-key SHA256:...` (or in the Remote
  install section of the window) and the app logs in only to that head unit: a different one is refused before the
  password is sent. A restart through the gateway is only done for a car on this laptop's own cable, never over a
  remote link.
- It gets the official release zip of the open-source CarPlay package nbt-aacp (nbt-android-auto)
  ([release](https://github.com/valinet/nbt-aacp/releases/tag/v2026.12.25.154-0d6c4616)):
  - It uses a copy already on this PC (next to the exe or in Downloads) when that copy's sha256 matches the
    release.
  - Otherwise it downloads the zip from the project's GitHub release and checks the sha256.
  - It installs it exactly as released into the free A/B slot. Nothing else is written to the car.
- **Apps**: each add-on has its own row with **Install** and **Remove**, grouped by head unit (NBT, NBT EVO,
  EntryNav2, iDrive 7 / 8). An app only installs on the head unit it is listed under: on another kind the job stops before
  anything is sent (command line: `--for nbt|evo|entrynav2`). Every app is its author's official release,
  downloaded on click and checked by sha256; nothing is copied into this app.
- **Check** says what to fix. **Save logs** collects the head unit's logs into a zip. **Reboot** and **Remove**
  each need a second click.
- **Wireless CarPlay + Android Auto** (experimental) needs no extra board, only one USB Wi-Fi stick: see
  [Wireless on the original NBT](#wireless-on-the-original-nbt-experimental).
- **Wireless (Radxa)** prepares and sets up a Radxa ZERO 3W bridge for wireless CarPlay. Flash exactly
  [radxa-zero3_bookworm_kde_b1](https://github.com/radxa-build/radxa-zero3/releases/download/rsdk-b1/radxa-zero3_bookworm_kde_b1.output_512.img.xz)
  onto the SD card (the older bullseye images cannot work), then **Prepare SD card** before the Radxa's first start:
  [every step](#wireless-with-a-radxa-zero-3w-step-by-step).

Experimental: use at your own risk. Keep the car parked and a charger on the battery.

## Use

Double-click `NBT-CarPlay.exe`. The same actions work from a command prompt:

```
NBT-CarPlay install|check|logs|reboot|uninstall|radxa-sd|radxa-setup|radxa-check
    |off-stick|wireless-remove
    [--host IP] [--port N] [--user U] [--host-key SHA256:FINGERPRINT] [--password PW] [--slot a|b] [--force] [--payload DIR] [--gateway IP] [--wifi SSID] [--code CARLINK-CODE] [--yes]
```

### Before you start

1. Windows laptop on its charger, ENET cable from the laptop to the car's OBD port.
2. Car battery good (or a charger on it), ignition ON, iDrive fully started.
3. SSH open on the NBT. A stock NBT has it closed: open it once with the **NBT Open SSH** page (HU Tool unlock file on a USB stick in the NBT's USB port, armrest), or with FeatureInstaller and a feature code (FC). Not sure? Click **Save logs**: with no head unit it saves a connection report that says what is missing.
4. Coding: REMOTE_HMI on in HU_NBT (E-Sys; save the old coding first). TERMINAL_UI too if your NBT has it: some don't, and CarPlay works there with REMOTE_HMI alone. If your tool refuses TERMINAL_UI, leave it: never force it.
5. Click **Check** first, then **Install** on your app in the Apps list. Keep the ignition on 2 minutes after the restart.
6. Stick out, iPhone in (unlocked), tap Trust. The first connection takes up to 3 minutes.

## Wireless on the original NBT (experimental)

> **New.** Owners report it working with the four sticks below; we have not tried it in our own car yet. Car parked while you set it up.

Since 1.3.0 wireless CarPlay and Android Auto are part of **CarPlay + Android Auto** itself: no second Install. The phone finds the
car over the NBT's own Bluetooth, then picture and sound go over a small USB Wi-Fi stick.

**You need one of these four sticks.** The NBT knows them by their USB ID, so a look-alike does not work:

| Stick | USB ID |
|---|---|
| [TP-Link Archer T3U Nano](https://www.tp-link.com/us/home-networking/usb-adapter/archer-t3u-nano/) (AC1300) | `2357:012e` |
| TP-Link Archer T3U (AC1300) | `2357:012d` |
| Mercusys MA30N (AC1300 Nano) | `2c4e:010a` |
| TP-Link Archer T2U Nano (AC600): slower, enough for CarPlay | `2357:011e` |

**Not:** Archer T2U, T2U v3, T2U Plus, T3U Plus, T2UB Nano (that one is for a CIC), TX10UB Nano, T600UB Nano, TL-WN823N, TX1U.
(T2U Plus and T2U v3: a later CarPlay version will take them; its authors are still testing it.) Boxes sold as
"wireless CarPlay" do not work with an iPhone in the NBT either. Not sure what you have? Stick into a Windows PC > Device Manager > its
Properties > Details > Hardware Ids.

Steps:

1. SSH must work **without the unlock stick** (NBT Open SSH page > **Make SSH permanent**, stick out, let the car sleep): the Wi-Fi
   stick needs that USB port.
2. **Install** at *CarPlay + Android Auto*. Ignition on for 2 minutes after the restart.
3. Wi-Fi stick straight into the armrest USB port, no hub. It stays there.
4. Pair the phone with the car's Bluetooth, as for calls. Bluetooth and Wi-Fi stay on in the phone.
5. In the car hold **BACK**, press **OPTION**, then **Settings** > **Connections** > **Wireless** and tick the phone.
6. Wait about half a minute. The phone joins by itself; say yes if it asks. From then on it connects when you start the car.

No stick in? Then the NBT tries its own Wi-Fi. That needs a Wi-Fi antenna, which many cars do not have. `BTAS_IAP` coding is not
needed any more.

It does not connect? **Check** says what is missing (no phone ticked, no supported stick), **Save logs** has the wireless logs, without
passwords and whole Bluetooth addresses.

**The old wireless add-on (nbt-wireless, app versions up to 1.2.6)** works only with the CarPlay version before this one. Install takes it off by itself.
If the car asks again, pair the phone once more.

| | This (USB stick) | Radxa board |
|---|---|---|
| Extra parts | one small Wi-Fi stick | Radxa ZERO 3W, SD card, cable |
| Android Auto | yes | no, CarPlay only |
| Runs on | the NBT itself | its own board, so the NBT has less to do |
| Setting up | plug in, tick the phone | SD card, then setup over Wi-Fi |

## Wireless with a Radxa ZERO 3W, step by step

A small board in the car's USB port takes the place of the iPhone's cable. **It works in our own car (original NBT, iPhone, first test December 2026).** Still new: one car is not every car, so keep the cable at hand.

**You need**
- a Radxa ZERO **3W** (the one with Wi-Fi), an SD card (microSD, 16 GB or more), an SD card reader and a USB-C **data** cable
- a Windows laptop with this app, and your home Wi-Fi: name and password without spaces
- CarPlay already working in the car **with the iPhone's cable** (Install at CarPlay + Android Auto). Do that first.

**At home, once** (app: the **NBT Wireless (Radxa)** page)
1. Put the SD card into the **laptop**, not into the Radxa. Other USB sticks out. An empty card in the Radxa does nothing.
2. **Use this laptop's Wi-Fi** is ticked: the app fills in your home Wi-Fi. On a network cable, or another Wi-Fi wanted? Pick it from **Saved on this laptop**: the password comes with it (from 1.2.2). It must be your real home Wi-Fi: with a made-up one the Radxa is not found in step 5.
3. Click **Make SD card**. The button then shows the card it found: click again to erase it. Windows asks to allow the app: **Yes**.
   The app downloads Radxa's own system (1.4 GB, once), checks it, writes it, reads it all back and puts your Wi-Fi on it.
   Only memory cards and USB sticks are ever offered, never the laptop's own disk. Windows asks to format the card? Click **Cancel**.
   Writing worked on a real USB stick; the Wi-Fi step is not yet tried by us on a real card: check the name on the button before the second click.
4. Card into the Radxa. Cable into its USB-C port marked **OTG**, the other end into the laptop or a phone charger. Wait 3 minutes.
5. Click **Set up Radxa** and wait until the app says it is set up. It then restarts by itself: wait 2 minutes.
6. Radxa on the laptop's USB (OTG port), click **Check Radxa**. It must say **All good**.

Flashed the card yourself ([this image](https://github.com/radxa-build/radxa-zero3/releases/download/rsdk-b1/radxa-zero3_bookworm_kde_b1.output_512.img.xz),
with any flashing program)? Before its first start click **Only add the Wi-Fi** in place of Make SD card.
Want the card or a USB stick back for normal files, or Windows does not show it any more? **Make it normal again**, next to Make SD card (from 1.2.2; erases it).
Version 1.1.4 and 1.2.0 write the card but cannot put the Wi-Fi on it (Windows shows no drive for it): fixed in 1.2.1.
Version 1.1.3 and older have no Make SD card yet: flash the image yourself, then **Prepare SD card**.

**In the car**
1. Unplug the iPhone's cable. Radxa into the **same USB port**, cable into its OTG port. Ignition on, wait 1 minute.
2. iPhone: **Settings > Bluetooth > BMW-CarPlay > Pair**, allow CarPlay if it asks, leave Wi-Fi on. Once only.
3. CarPlay opens on the BMW's screen. Leave the Radxa plugged in: next time the iPhone connects by itself.

**It does not work?**
- "No Radxa found" (E60): the Wi-Fi was not on the card before the first start, or the laptop is on another network. Do it again from step 1.
- "Wrong Radxa OS image" (E61): another system is on the card. Do it again from step 1.
- No BMW-CarPlay in the iPhone's Bluetooth list: check the OTG port and the cable, then Check Radxa on the laptop.
- Paired, but no CarPlay: test with the iPhone's cable. If that does not work either, the problem is the CarPlay on the head unit, not the Radxa.

## EntryNav2 head units: Android Auto

> **Early access: not yet tested on iDrive 6/7**.

Cars with the **EntryNav2** head unit (iDrive 6 "Entry", called EntryEvo inside; many F and G series BMW and MINI)
get Android Auto, wireless or over USB, from the open-source
[EntryNav2-Android-Auto](https://github.com/Jiraiya43/EntryNav2-Android-Auto) project by Jiraiya43. The same buttons
do it: **Install** on **Android Auto** in the EntryNav2 group of the Apps list. **Apple CarPlay** (next section) is its
own app there; both can be on the same car.
- Its SSH must already be open. The app logs in by itself with EntryNav2's public default password; if your head unit has another one (from BMW or your SSH unlock), type it in the app.
- Install follows the project's own guide, step by step: the official release archive (version 1.1.0, sha256
  checked) is copied to the head unit's memory, every file is checked with its MD5SUMS, the car's loader checks every
  library, and the package's own compatibility check runs. One blocking point and nothing is installed. Only then are
  its two folders copied (the system is writable only for that copy), read back, and the head unit restarts.
- If Android Auto is running, stop it first in iDrive (Media > Android Auto > Stop Android Auto).
- After the restart: iDrive > Media > Android Auto > Start Android Auto. A car without the Wi-Fi it needs: tick
  "USB cable instead of wireless" in that menu (the app says so when the check finds it).
- **Check**, **Save logs**, **Reboot** and **Uninstall** work there too.
- [Compatibility list](https://github.com/Jiraiya43/EntryNav2-Android-Auto/blob/v1.1.0/docs/COMPATIBILITY.md)
  (cars where it was tried).

## EntryNav2 head units: Apple CarPlay

> **Early access: not yet tested on iDrive 6/7**.

Click **Install** on **Apple CarPlay** in the EntryNav2 group of the Apps list (command line: `--carplay`) and an EntryNav2 gets Apple CarPlay, over
USB (wireless is still being tested), from the open-source
[EntryNav2-CarPlay](https://github.com/oguzkarcan/EntryNav2-CarPlay) project by Oğuz Karcan. It opens from iDrive
Media > Apple CarPlay and sits next to Android Auto. **New and still being tested:** some cars restarted by themselves
with it ([issue #11](https://github.com/oguzkarcan/EntryNav2-CarPlay/issues/11)); if yours keeps restarting, click
Uninstall.
- Its SSH must already be open. The app logs in by itself with EntryNav2's public default password; if your head unit has another one (from BMW or your SSH unlock), type it in the app.
- Install runs the project's own steps, the ones its README and its own iPhone installer use: the official release
  archive (version 0.4.3, sha256 checked) goes to the head unit's memory and is unpacked there, the package's
  compatibility check runs (one blocking point and nothing is installed), its installer rehearses, then installs in
  safe mode. That installer backs up every file it changes. The files are read back and the head unit restarts (the
  screen can stay black about 3 minutes).
- After the restart: pair the iPhone with the car by Bluetooth (for sound), iDrive > Media > Apple CarPlay, turn on
  "USB cable instead of wireless", plug in the iPhone, choose Start Apple CarPlay.
- **Uninstall** runs the package's own uninstaller: every file it changed is put back, then the head unit restarts.
  Another version already on the car: Uninstall first, then Install.
- **Check**, **Save logs** (its logs only, not its settings) and **Reboot** work there too.
- Its author's page: [EntryNav2-CarPlay](https://github.com/oguzkarcan/EntryNav2-CarPlay).

## NBT EVO head units (iDrive 5 / 6): CarPlay Advanced Settings

> **Early access: not yet tested on iDrive 6/7**.

**This does not activate CarPlay.** It is only for NBT EVO cars where CarPlay already works (activated by BMW or a
dealer); it adds to it. The open-source
[CarPlay Advanced Settings](https://github.com/st1ng/nbtevo-carplay-advanced) project by st1ng adds to it: full-screen
CarPlay, the iDrive knob and touchpad in CarPlay, and CarPlay's turn-by-turn directions in the cluster and the HUD.
The same buttons do it; the app sees which head unit is on the cable.

![The NBT EVO page](docs/screenshot-nbtevo.png)

- **iDrive 5 or 6 software only.** An NBT EVO with iDrive 4 (software 001.xxx) is recognised, and the app says that nothing
  here is for it yet. **Save logs** works there and says which software it has.
- Its SSH must already be open, and CarPlay must already work (and the car be coded for apps for its menu). Type the root
  password of your SSH access when asked (none is built in).
- The app reads the head unit's software and finds it by hash in the project's own list, as the project's installer
  does on a computer. A listed iDrive 5 software gets the full install; iDrive 6, and iDrive 5 software not on the
  list yet, get the directions only, which change nothing in the HMI program (the project's installer from a Mac or
  Linux computer can scan an unlisted software for the full install).
- The official release (version 1.5.3, sha256 checked) is sent to the head unit and read back, then the project's own
  installer runs there: it checks everything again, backs up every file it replaces, and puts all back if a step
  fails. A copy of the one system file it changes (`/bin/start_screen.sh`, one line) is also kept on the laptop.
- After the restart: Media/Radio > CarPlay Advanced Settings (every option starts off).
- **Check**, **Save logs**, **Reboot** and **Uninstall** work there too; Uninstall puts the head unit back as it was.

## NBT EVO head units (iDrive 5 / 6): Android Auto

> **Early access: not yet tested on iDrive 6/7**.

New in 1.0.6. Click **Install** on **Android Auto** in the NBT EVO group of the Apps list. It installs
[NBT-AAD](https://github.com/Sq00ky/Supra-iDrive6-Android-Auto) by nanaisu: Android Auto in iDrive (Media/Radio >
Android Auto), with directions in the cluster and the HUD.

- **CarPlay must already work in the car**: Android Auto uses CarPlay's Wi-Fi. This does not activate CarPlay; on a
  head unit whose software has no CarPlay part it refuses. Its SSH must already be open.
- **One of the two at a time.** CarPlay Advanced Settings and Android Auto both use the cluster and the HUD and were
  never tested together, so each install refuses while the other is on the head unit. To change, pick the one that is on,
  click Uninstall, then install the other. Check shows both.
- The official release package (1.9.134, sha256 checked, and every file against the package's own list) is sent and
  read back. Then, with the author's install steps: Android Auto is stopped, the system partition is writable only
  during the install, the old files are moved aside (never overwritten while in use) and kept as the undo, and the
  daemon's own firewall tool adds the Android Auto rules (without them it switches the firewall off while it runs).
  A step that fails puts the old files back.
- After the restart: Media/Radio > Android Auto > Start. On the phone: Bluetooth Audio on, Apps off; pair it again if
  it does not connect.
- **Uninstall** puts the firewall back as it was and removes it. NBT-AAD is free of charge and under the PolyForm
  Noncommercial License 1.0.0: never sold or bundled with anything sold.

## More apps: HUD Plus, ID6 Apps, BoostDeck, ShiftDeck, Engine Fault Codes, iDrive 7/8

> **Early access: not yet tested on iDrive 6/7**.

Apps by other authors, in the Apps list: pick your head unit at the top of the list (after a **Check** the app picks
it for you). Every row says in one line what the app does; **In the car** under it says where it shows up, what it
changes on the head unit and how it comes off. Same rules as the rest: each is the author's official
release, checked and never changed; **Install** puts it on, **Remove** takes it off (second click to confirm).

| App | Head unit | What it does | After install |
|---|---|---|---|
| [myNBT Apps](https://github.com/Kammelleon/myNBT-iD4-Apps) by Kammelleon | NBT (iDrive 4) | Performance dashboard, acceleration timer, trip and fuel, G-Force, temperatures, boost and torque, tuning health, fault codes (read and clear), xDrive on / off (parked, in P). Needs `REMOTE_HMI` and `TERMINAL_UI` coded. | **Open app manager** opens its author's own manager (checked, unchanged): Auto-connect, root password, Connect, pick an app, Install, Restart NBT, ignition on for 2 minutes. Then **Vehicle information** in iDrive. Leave its **Android Auto and CarPlay** alone: it would replace the CarPlay installed here. |
| [HUD Plus](https://github.com/LeongKY/HUD-Plus) by LeongKY | NBT EVO with the factory HUD | More head-up display pages: shift light, navigation, driving data. The HUD layout (wide F15 or F30) is found by itself. Tested on X5 F15 and 3 Series F30. | My Vehicle > HUD Plus > tick **HUD+ Enable**. Untick it before you update or remove. |
| [ID6 Apps](https://github.com/CalgonDD/Custom-ID6-Apps) by CalgonDD | NBT EVO, iDrive 6 | 18 apps in 36 looks: boost, shift light, temperatures, tyres, fault codes, service history, 0-100 timer and more. | **Open installer** opens its author's own installer (checked, unchanged): Find car, add your apps, Install, restart iDrive with the volume knob. About 780 MB the first time: click it once at home. Leave **Strobe** (MStrobe) and **MApps** off: they flash the car's outside lights. **xDrive** and **DPF** are test versions that change things on the car (xDrive, particle filter) and were never tried on a car they are made for. |
| [BoostDeck](https://github.com/CallMeLewis/EntryNav-Apps) by CallMeLewis | EntryNav2 | Eight live engine readings (boost, air-fuel ratio, temperatures). Made on a B58. | My Vehicle > BoostDeck |
| [ShiftDeck](https://github.com/CallMeLewis/EntryNav-Apps) | EntryNav2 | Rev bar with shift lights, and road speed. | My Vehicle > ShiftDeck |
| [Engine Fault Codes](https://github.com/CallMeLewis/EntryNav-Apps) | EntryNav2 | Read and clear the engine's fault codes. | My Vehicle > Engine Fault Codes |

- **SSH closed on an NBT EVO?** The first NBT EVO row, **Turn SSH on**, opens
  [NBT-Evo SSH Unlocker](https://github.com/Xayanix/nbt-evo-ssh-unlocker) by Xayanix (used with his permission). The
  app first reads the head unit's software version (read only) and opens it only on **007.xxx**: on other software its
  file would stop the head unit from starting. It needs Python 3 (the app says how to get it). A battery charger on the
  car; afterwards leave Root password empty and click Check. Its **Restore factory (revert)** closes SSH again.
- EntryNav2: SSH must already be open (its own SSH unlock).
- The EntryNav2 apps run their own check first: if it says no (for example "restart the unit first"), nothing is
  installed and the app shows its reason. Remove keeps their settings.
- Not working? Click **Check**, or **Save logs**: the app says what is wrong and what to do.

### iDrive 7 / 8 (MGU head unit, most G series from 2019): the mgu Store

> **Early access: not yet tested on iDrive 6/7**.

| App | What it does |
|---|---|
| 1. Turn SSH on: [MGU-SSH](https://github.com/cauliflowermossgrape/idrive7-8-ssh-root) by cauliflowermossgrape | Turns root SSH on for good over the ENET cable, once per head unit, and saves root's key. |
| 2. [mgu Store](https://github.com/robertnisipeanu/mgu-store) by Robert Nisipeanu and IterioDev | An app store on the car's screen. Every app below is installed, updated and removed there. |
| Redline, G-Force, timers, dyno ([idrive7-apps](https://github.com/cauliflowermossgrape/idrive7-apps)) | Rev bar and shift lights (also on the HUD), G-meter, 0-100 and drag timers, virtual dyno, brake test, oil warm-up. |
| M Vitals, Live Data, Service | Sport gauges, your own gauge screens and trips, the service items, ZF 8HP gearbox data. Read only. |
| eDrive | Plug-in hybrids: real electric range, battery health, charge log. |
| Fault Scanner, Engine Config, Ambient | Fault codes of every control unit (and clearing them), the exhaust flap and the ambient light colour by driving mode. These send commands to the car: read the codes before you clear them; the exhaust flap comes switched off until you arm it. |
| Doom | Freedoom, for when you are parked. |
| Maps on cluster ([idrive-apps](https://github.com/robertnisipeanu/idrive-apps)) | Your phone's CarPlay or Android Auto map on the instrument cluster, and on the HUD (experimental). |
| car-apps, System Monitor | More apps and tools (car-apps mostly iDrive 8). |

1. **Turn SSH on (once per car):** Apps list > **iDrive 7/8** > **Open SSH tool**. Its author's MGU-SSH (checked,
   unchanged) opens as administrator: Windows asks, answer Yes.
   - **Back up the coding first** (its preflight, or E-Sys): the flash clears the head unit's coding and its Digital
     Key pairings. A battery charger on the car, ignition on, ENET cable in. Then its one-click flow.
   - Settings reset afterwards? Recode the head unit from your backup (E-Sys).
   - **Never run the flash again** on that car. SSH stopped answering: its **Enable** (no flash). Stuck on the
     programming screen: its **Recovery > exit-prog**. Never on a head unit that keeps restarting.
2. Laptop with internet, on the car's Wi-Fi hotspot or the ENET cable. Car parked, on a charger or engine running.
3. **mgu Store > Open installer**. Its author's installer (checked, unchanged) opens in a window of its own: it finds
   the head unit, signs in with the key step 1 saved (SSH turned on another way: it asks for your key file), installs
   the Store, and asks to restart the head unit: answer `y`.
4. On the car: **Apps > Store**: tick what you want. **Remove** in our list takes everything the Store put on the
   head unit off again (it asks first).

The Store sends an anonymous usage count once a day; Store > Settings > **Share usage statistics** turns it off.

## CIC head units (iDrive 3): CarPlay and Android Auto

BMW 2009-2013 with **CIC**. No cable to the car and no SSH: the app makes one USB stick and the CIC installs from it
(CarPlay: from a menu on its screen). Open the **CIC** page (or, in the Apps list, **Make USB stick** under CIC) and pick **Apple CarPlay** or
**Android Auto** at the top.

### CarPlay on CIC

[CarPlay](https://github.com/wdijahah/bmw-cic-mmi) from bmw-cic-mmi (release 2026.12.16): CarPlay on the CIC screen
with the car's speakers, the iDrive controller and the steering-wheel buttons. Wireless too, with an RTL8821CU USB
Wi-Fi + Bluetooth stick ([TP-Link Archer T2UB Nano](https://www.tp-link.com/us/home-networking/usb-adapter/archer-t2ub-nano/)); get wired working first. The T2U Nano
without the B has no Bluetooth and does not work on a CIC.

**Before you start: 3 checks**

| | Check | Without it |
|---|---|---|
| 1 | **CIC HIGH**: the wide 8.8" screen with navigation. The small 6.5" screen (CIC Business) does not work. | Nothing can be installed |
| 2 | **Coding, once** (E-Sys on F-series, NCS Expert on E-series, module CIC / HU_CIC): `REMOTE_HMI = aktiv`, `SVS = aktiv`. Save the old coding first. | No CarPlay in the menu; no call or Siri sound |
| 3 | **Your own MFi files**: `certificate.p7b` and `identity.pk8`. Not included in this app, and we can't get them for you. | CarPlay installs, but the iPhone never connects |

**CarPlay is on your CIC already? Update it**

1. CIC page > **Update: CarPlay is on this CIC already**. You need no files: your MFi files and your settings (right-hand
   drive, name, buttons) stay in the car.
2. One USB stick in the laptop (32 GB or less), click **Make update stick**, a second click erases the stick.
3. Car: ignition on, wait 2 minutes. Stick into the **glovebox** USB port, turn the iDrive knob to **Update CarPlay**, press.
   It restarts by itself. Don't pull the stick before. Then stick out, iPhone in as before.

**First install**

1. Drop your `certificate.p7b` and `identity.pk8` on the CIC page. Right-hand drive car? Tick **Right-hand drive car**.
2. One USB stick in the laptop (32 GB or less), click **Prepare CIC stick** (it erases the stick, then copies the
   official release, sha256 checked, every file unchanged, plus your files). Before that the app checks that your two
   files belong together: a mixed-up pair would never connect.
3. In the car: ignition on, wait 2 minutes until the CIC has fully started. Stick into the **glovebox** USB port.
   A menu comes up on the CIC: turn the iDrive knob to **Install CarPlay** (or **Update CarPlay**) and press it. It
   installs and restarts by itself. Don't pull the stick or switch off before.
4. Stick out. **CD/Multimedia > CarPlay > Connect**, iPhone into the glovebox port with a good data cable, unlocked,
   allow CarPlay. The first time takes 1-2 minutes.
5. Not working? Stick back in the laptop, **Read CIC result**: the app reads the CIC's own report and says in one line
   what happened and what to do.

**Common problems**

| Problem | Answer |
|---|---|
| Nothing happens with the stick in | Wait until the CIC has fully started, then plug in. Glovebox port. Make the stick again; try another stick (USB 2, 32 GB or less). |
| The menu says "CIC Unsupported" | With Install CarPlay in the menu: the coding is missing (`REMOTE_HMI = aktiv`). With only Extract FS0 and Close: your CIC software is not known to CarPlay yet. Nothing is changed. |
| CarPlay opens by itself | Stick in again: menu > Config > **Auto-open: OFF**. |
| No CarPlay in CD/Multimedia | Check the coding: `REMOTE_HMI = aktiv`. **Read CIC result** says if the install itself worked. Both fine? On CIC software B1003-500-0947B it is a [known bug of the CarPlay project](https://github.com/wdijahah/bmw-cic-mmi/issues/33), not your car: wait for its next version. |
| CarPlay in the menu, the iPhone does not connect | MFi files missing (Read CIC result says so), iPhone not in the glovebox port, or a charge-only cable. iPhone: Settings > General > CarPlay must be allowed. |
| No sound in calls or Siri | Code `SVS = aktiv`. |
| "This CIC's software is not supported" | CarPlay knows most 2009-2012 CIC software, not all ([list](https://github.com/wdijahah/bmw-cic-mmi/blob/main/cpl/README.md)). Nothing is broken; a newer version of this app may bring yours. |
| Take CarPlay off again | **Remove CarPlay** on the CIC page makes the project's remove stick: it needs no menu and removes by itself. Or choose Uninstall CarPlay in the install stick's menu. Your coding stays. |

The stick's `fs0.img` holds your car's and your own data: never post it.
CPPlugin is GPL-3.0; its `cicaalive` and `dspload` come from AAPlugin, and the install menu is by jmalm and
scrypt_tokens (both PolyForm Noncommercial 1.0.0).

### Android Auto on CIC

[AAPlugin](https://github.com/josemalm32/bmw-cic-androidauto) by josemalm32: wired Android Auto on CIC HIGH with
CIC software **C1A or C16A** (1.1.3: [many more](https://github.com/josemalm32/bmw-cic-androidauto#compatibility)), with the car's speakers and the iDrive controller. Code `REMOTE_HMI = aktiv` first.

- **You need your own Android Auto head-unit certificate** (two PEM files: the certificate and its private key).
  Without it the phone refuses the connection. This app has none and never gives one. The project's release zip
  holds a certificate and key of another company: the app never copies, keeps or uses them, and refuses that
  certificate if it is chosen.
- Drop your two files on the CIC page, put one USB stick in, click **Prepare CIC stick** (it formats the stick FAT32).
  The official release (sha256 checked) is downloaded and every other file copied unchanged, read back.
- **Two versions to choose from:** 1.1.2 (C1A and C16A only), or **Newest: 1.1.3**, which knows many more CIC versions and
  shows 720p, but has known bugs: the picture can stop updating (its author says the next version fixes it), and some owners report
  no Android Auto menu, no sound or no iDrive knob in Android Auto. 1.1.2 works on your CIC? Stay on it.
  To go back, use the project's own `AAPlugin-Uninstaller` stick first.
- In the car: wait until the CIC has fully started, put the stick in, and leave it until the CIC restarts by itself.
  Then: stick out, phone in with a data cable, Multimedia > Android Auto > Conectar Android Auto (1.1.3: Connect).
- Not working? Put the stick back in the laptop and click **Read CIC result**: it shows the CIC's own install report.
  On a CIC software the plugin does not know, it changes nothing and leaves what the project needs in `AADUMP`.
- AAPlugin is free and under the PolyForm Noncommercial License 1.0.0: never sold or bundled with anything sold.
  Help and issues: on [its project page](https://github.com/josemalm32/bmw-cic-androidauto/issues).

## Questions

Ask in our [Telegram group](https://t.me/Esysmaxchat). Say which car and head unit you have, and the error code (**E..**) if there is one.
Never post passwords, your MFi files or a copy of the head unit's software there.

## Error codes

Something went wrong? The window shows a code, what happened and what to do. No head unit found? The app looks at the cable, the
car and SSH by itself and says which one it is (E11 to E15).

| Code | What it means | What to do |
|---|---|---|
| E10 | No head unit answered | ENET cable in, ignition on, wait until iDrive has started |
| E11 | The laptop has no ENET connection | Plug the ENET cable in at both ends, ignition on; try another cable or USB port |
| E12 | Cable is in, the car does not answer | Ignition on; try another ENET cable or USB port |
| E13 | Connected through a Wi-Fi adapter or router | Use a plain ENET cable |
| E14 | The car answers, the head unit does not | Ignition off, wait until the screen is dark, on again, then Check |
| E15 | The head unit is there, SSH is closed | NBT: the NBT Open SSH page. Other head units: their own SSH unlock |
| E16 | Wrong root password | Type the password that came with your SSH unlock |
| E17 | Another head unit than the SSH key given | Clear the SSH key field if the head unit was changed |
| E18 | The connection dropped, or is only now ready | Ignition on, wait until iDrive has started, same button again |
| E19 | The restart did not go through | Hold the head unit's power button about 30 seconds. No reaction? Lock the car, key away, 10 to 30 minutes |
| E20 | This head unit cannot run the NBT package | Click Check and use the apps for your head unit |
| E21 | NBT EVO without iDrive 5 / 6 software | No app here for it |
| E22 | A head unit this app does not know | Wait 2 minutes, Check again; otherwise no app here for it |
| E23 | Too early to tell NBT from NBT EVO | Wait 2 minutes, try again |
| E24 | The app is for another head unit | Click Check, take one from your head unit's list |
| E25 | No working CarPlay in this NBT EVO | Get the car's own CarPlay working first |
| E26 | The app does not fit this software | Pick another app; trying again will not help |
| E27 | The head unit gave no answer to a check | Reboot head unit, then again |
| E28 | The cable dropped, the head unit still installs by itself | **Do not restart it.** Ignition on, wait 2 minutes, click Check |
| E29 | The app did not arrive whole | Do what the message says, mostly: same button again |
| E30 | The head unit did not take a write | Same button again; then Reboot head unit and once more |
| E31 | No room on the head unit | Reboot head unit; remove an add-on you do not use |
| E32 | The app's installer stopped | Reboot head unit, Check, then Install only if it is not installed |
| E33 | The package is missing or damaged | Laptop on the internet, same button again |
| E34 | A step of permanent SSH was refused | Stick in, Reboot head unit, Make SSH permanent again |
| E35 | Permanent SSH does not work here | Install with the stick in: it works on port 31 |
| E36 | The BMW online fix was not taken | Make SSH permanent first; otherwise leave it |
| E38 | The old wireless add-on does not come off | Do what the message says |
| E39 | The button does not fit what is wrong | Click Check and follow its To do list |
| E40 | USB stick problem | Do what the message says (FAT32, 32 GB or less, only one stick) |
| E41 | The laptop did not let the app use a file or drive | Stick or card out and in again; unzip the whole download into a normal folder |
| E42 | Windows did not start a program | Unzip the whole download, answer Yes when Windows asks |
| E43 | A tool needs Python on this laptop | Do what the message says |
| E44 | The mgu Store has a newer installer than this app has checked | **Check for updates**, or install it from [its own page](https://github.com/robertnisipeanu/mgu-store) |
| E50 | CIC stick or certificate | Do what the message says; CIC page > Common problems and answers |
| E60 | The Radxa was not found | Wi-Fi onto the card before its first start |
| E61 | Wrong system on the Radxa's card | Make SD card again |
| E62 | Radxa card or setup | Do what the message says |
| E70 | Remote install | Do what the message says |
| E99 | Not known to this app | Same button again; Reboot head unit; newest version of this app |

**The head unit restarts again and again? Install nothing more.** Click Remove on what you installed last.

## Remote install

You are at home; the customer is at the car with their own laptop.

- The customer needs: a Windows laptop on its charger, an ENET cable (OBD to laptop), a good car battery, the ignition
  on, SSH open (FeatureInstaller, or the HU Tool SSH stick in the NBT's USB port), and REMOTE_HMI coded on, TERMINAL_UI too if the NBT has it (you can code that remotely).

### Way A: the installer stays on your PC

The customer gets only `car-link.exe`, a small link program (about 280 KB) with no installer inside.

1. Both laptops on the same VPN (any VPN app; free ones are fine). The customer: ENET cable in, ignition on.
2. Send the customer `car-link.exe`. They run it: it finds the head unit and shows a 6-digit code and the laptop's
   addresses. They read you the code and their VPN address. (Windows may ask about network access: Allow.)
3. On your PC: open **Install for someone** in the menu, type the address and the code. The status turns green ->
   **Check** -> **Install** on your app. The package (about 10 MB) goes over the internet.
4. The code works only for that session: closing car-link ends it, 10 wrong codes stop it, and it ends by itself
   after 3 hours. If the link drops mid-install, click **Install** again: it carries on.

### Way B: remote desktop

Use any remote-desktop app the customer already has or likes: they share the code, you connect. The customer accepts
only the session you arranged, and closes the app when the install is done.

1. Copy `NBT-CarPlay.exe` to the customer's laptop.
2. Open it: green "Head unit connected" -> **Check** -> **Install** on your app. Nothing to type. Read the "Before you
   start" list above to the customer first.
3. The laptop does not sleep or lock during a job. If your remote link drops, the job keeps running on their laptop:
   reconnect and look at the result, or click "Open history" (every job is in `nbt-aa-history.txt`).
4. If the ENET link drops mid-install, click **Install** again: it carries on. The running system is never
   touched.

After the restart (both ways): ignition on 2 minutes, stick out, iPhone in, Trust. A problem: **Check**, then
**Save logs**.

## Build

Rust stable (MSVC). From this folder: `cargo build --release`, and for the link program
`cargo build --release --manifest-path car-link/Cargo.toml` (standard library only). The exe icon and version details need the
Windows SDK's rc.exe; without it, the exe builds without them.

## Fixes and tools by esysmax

| What | Where |
|---|---|
| iDrive controller fix, for older NBT software | NBT > Fixes |
| BMW online services fix (My BMW, remote lock) after opening SSH with the stick | NBT > Fixes |
| Make SD card, Make it normal again, the list of your home Wi-Fis | NBT Wireless (Radxa) |
| A PC keeps its internet while the Radxa is plugged into it | NBT Wireless (Radxa) |
| Wireless checks the CarPlay version before it writes anything | NBT > Wireless CarPlay + Android Auto |
| Check, and a [code](#error-codes) with the next step for every error | every page |
| Install on a car that is somewhere else | [Install for someone](#remote-install) |

Fixes from other people, with thanks: Robert Brown ([#29](../../pull/29)), aurimelisprojects ([#45](../../pull/45),
[#56](../../pull/56)), Oğuz Karcan ([#14](../../pull/14)). The apps themselves are their authors' work: see each table above.

## Credits and licences

This installer is GPL-3.0-only ([LICENSE](LICENSE)), based on the open-source nbt-android-auto project. The CarPlay
package is not part of this program and stays under its own licences. The upstream notices, the licences and how the
package is checked are in [NOTICE.md](NOTICE.md) and on the app's About page.

---

Made by [esysmax](https://esysmax.com)
