# NOTICE

**NBT CarPlay** is published by esysmax.com (<https://esysmax.com>) as a free installer. It is based on nbt-android-auto by JayJay3071, Valentin Radu, nanaisu: <https://github.com/JayJay3071/nbt-android-auto>.

## This installer

- It is a Rust rewrite of the Python installer of nbt-android-auto. That installer is GPL-3.0-only. This
  program is therefore licensed under the GNU General Public License version 3 only (GPL-3.0-only); see
  [LICENSE](LICENSE). Its complete source is published with every copy of the program.
- `radxa/` (embedded into the program for the wireless bridge set-up), except `nbt-light.sh`, is Valentin Radu's GPL-3.0-only code
  from nbt-android-auto. Each file keeps its own copyright and SPDX header.
- `radxa/nbt-light.sh` is not Valentin Radu's: esysmax.com wrote it for this installer (GPL-3.0-only, see its header).
- `car-link/` (`car-link.exe`, the customer's side of a remote install) is esysmax.com's own code for this installer,
  GPL-3.0-only, using only Rust's standard library.
- The only mark of the publisher is the small esysmax.com link at the bottom of the window. The installer is free for
  everyone and has no licence check. Its icon (`icon/nbt-carplay.ico`, `icon/icon-64.rgba`) was drawn for it and is
  GPL-3.0-only like the rest.

## The NBT-SSH unlock file (built in, not GPL)

`unlock/NBT_SSH.BIN` is HU Tool's NBT-SSH unlock file, built into the program unchanged for the Open SSH tab. Its
author gave permission to share and include it: [notices/PERMISSION-hutool-nbt-ssh.txt](notices/PERMISSION-hutool-nbt-ssh.txt).
It is not covered by this program's GPL-3.0 licence and stays its author's work.

## The CarPlay package (not part of this program)

This program does not contain the CarPlay / Android Auto package. When the package is not on the PC yet, the
installer downloads the official release zip of nbt-android-auto from its GitHub release:

- release: <https://github.com/JayJay3071/nbt-android-auto/releases/tag/v2026.12.14>
- file: `NBT-AndroidAuto-Python-2026.12.14.zip`
- sha256: `8d73e42c5c69e4403a22ba83c05d0fe87f92498b71c0b85ef2bce10c5dd96aea` (as listed in that release's
  SHA256SUMS.txt)

The installer refuses any other file. It installs the package byte for byte as released, unmodified and
unencrypted, with its About page and notices unchanged. The package is under its own licences: the PolyForm
Noncommercial License 1.0.0 for the binary release, with Valentin Radu's GPL-3.0-only programs under his
Additional Permission for Binary Releases. Its `nbt_carplay` (with FAAD2) is GPL-3.0. See the package's
LICENSE.md and NOTICE.md.

## nbt-wireless (not part of this program)

For wireless CarPlay and Android Auto on the original NBT the installer puts nbt-wireless by aurimelisprojects on it
(<https://github.com/aurimelisprojects/nbt-wireless>). It is not part of this program: the installer takes the
project's official release zip (from its packages folder, or downloaded) and refuses any other file.

- release: <https://github.com/aurimelisprojects/nbt-wireless/releases/tag/v2026.12.20.3>
- file: `nbt-wireless-v2026.12.20.3.zip`
- sha256: `8f33504e380f480ca00e93f622b2c9fd2c09808c669b6d3918cbcee98f852fab`

Its files are sent unchanged. `src/wireless.rs` puts them on the head unit: written in Rust for this program, with the same
places, settings and safety order as the project's `install.py`, which is not included. nbt-wireless is licensed under the PolyForm Noncommercial License 1.0.0
(<https://polyformproject.org/licenses/noncommercial/1.0.0>), some of its parts under the GNU General Public License v3.0
(listed in its NOTICE): any noncommercial use; selling it, or a product or service that contains or installs it, needs its
author's written permission.

## The EntryNav2 Android Auto package (not part of this program)

On an EntryNav2 head unit the installer puts EntryNav2-Android-Auto by Jiraiya43 on it
(<https://github.com/Jiraiya43/EntryNav2-Android-Auto>). It is not part of this program: the installer downloads the
project's official release archive when it is not on the PC yet and refuses any other file.

- release: <https://github.com/Jiraiya43/EntryNav2-Android-Auto/releases/tag/v1.1.0>
- file: `entrynav2-android-auto-1.1.0-armhf.tar`
- sha256: `9711337d4fc6f60d81ceabf694b79ee559fe421959bcdba47de6998c62ce0145` (as published next to it)

It is installed exactly as released, with the project's own install steps. It is licensed under the PolyForm
Noncommercial License 1.0.0, © 2026 Jiraiya43: any noncommercial use, commercial use not allowed. See the
LICENSE.md in that archive.

## The EntryNav2 Apple CarPlay package (not part of this program)

When Apple CarPlay is picked for an EntryNav2 head unit, the installer puts EntryNav2-CarPlay by Oğuz Karcan on it
(<https://github.com/oguzkarcan/EntryNav2-CarPlay>). It is not part of this program: the installer downloads the
project's official release archive when it is not on the PC yet and refuses any other file.

- release: <https://github.com/oguzkarcan/EntryNav2-CarPlay/releases/tag/v0.4.2>
- file: `entrynav2-carplay-v0.4.2-armhf.tar.gz`
- sha256: `c22a8905ce1ba46e983d211b6f8d1eedf1d7d93eb779f74c6d2e6318706bfcb8` (as published in the release's SHA256SUMS)

It is sent unchanged and its own installer and uninstaller do the work. It is licensed under the GNU General Public
License v3.0 or later, except platform files derived from EntryNav2-Android-Auto, which stay under the PolyForm
Noncommercial License 1.0.0: not for commercial use as a whole. See LICENSE and THIRD_PARTY_NOTICES.md in that project.

> Required Notice: Copyright (c) 2026 Oğuz Karcan - EntryNav2-CarPlay
>
> Required Notice: Copyright (c) 2026 Jiraiya43 - EntryNav2 (EntryEvo) Android Auto

## The NBT EVO CarPlay Advanced Settings package (not part of this program)

On an NBT EVO head unit the installer puts CarPlay Advanced Settings by st1ng on it
(<https://github.com/st1ng/nbtevo-carplay-advanced>). It is not part of this program: the installer downloads the
project's official release zip when it is not on the PC yet and refuses any other file.

- release: <https://github.com/st1ng/nbtevo-carplay-advanced/releases/tag/v1.5.3>
- file: `nbtevo-carplay-advanced.zip`
- sha256: `3089b0a1e01ea14cfd2c3a678832042264180eac784efb360662fa062adcfd6c`

Its installer and plugin files are sent unchanged and its own installer does the install. It is licensed under the
PolyForm Noncommercial License 1.0.0 (Required Notice: Copyright 2026 nbtevo-carplay-advanced contributors; parts
Copyright (c) 2026 nanaisu - NBT-AAD): any noncommercial use, commercial use not allowed. See LICENSE and NOTICE in
that zip.

## The NBT EVO Android Auto package (not part of this program)

When Android Auto is picked for an NBT EVO head unit, the installer puts NBT-AAD by nanaisu on it
(<https://github.com/Sq00ky/Supra-iDrive6-Android-Auto>). It is not part of this program: the installer downloads the project's official release package when it is not on the PC yet and refuses any other file.

- release: <https://github.com/Sq00ky/Supra-iDrive6-Android-Auto/releases/tag/v1.9.133>
- file: `com.github.sq00ky.android-auto-1.9.133.nbtpkg`
- sha256: `fc05a3f82f47a9d0bfc5ea250b109be3385dc29988781837cd7dc2047f1b56d9`

Its files are sent unchanged. NBT-AAD is free of charge and licensed under the PolyForm Noncommercial License 1.0.0
(<https://polyformproject.org/licenses/noncommercial/1.0.0>): any noncommercial use; selling it, or bundling it with
anything sold, is not permitted.

> Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)

## The CIC Android Auto package (not part of this program)

The CIC tab puts AAPlugin by josemalm32 on a USB stick (<https://github.com/josemalm32/bmw-cic-androidauto>). It is not
part of this program and not in its release zip: the installer downloads the project's official release when the stick
is made and refuses any other file.

- release: <https://github.com/josemalm32/bmw-cic-androidauto/releases/tag/1.1.2>
- file: `AAPlugin-1.1.2-usb.zip`
- sha256: `a313910725e2f279836c92a078ebedb55bd27a686c1a494a8ebc86f9ba64c9bc`

Its files are copied unchanged, licence files included. The certificate and key in that zip (`AAHU.CRT`, `AAHU.KEY`)
are not covered by its licence (its NOTICE says no head-unit certificate is included): they are never copied, kept
or used; each user adds their own. AAPlugin is licensed under the PolyForm Noncommercial License 1.0.0: any
noncommercial use; selling it, or devices or installation services that include it, needs josemalm32's written
permission. It includes mbed TLS 3.6.7 (Apache License 2.0).

> Required Notice: Copyright (c) 2026 josemalm32 (https://github.com/josemalm32)

## The CIC CarPlay package (not part of this program)

With Apple CarPlay picked, the CIC tab puts CarPlay from bmw-cic-mmi on the USB stick
(<https://github.com/wdijahah/bmw-cic-mmi>). It is not part of this program and not in its release zip: the installer
downloads the project's official release when the stick is made and refuses any other file.

- release: <https://github.com/wdijahah/bmw-cic-mmi/releases/tag/2026.12.16>
- file: `cic_install-2026.12.16.zip`
- sha256: `6199277b1ae6190f34f132b78c424fb382edde3bd5d58c75f1a4b37ddf956a34`
- Remove CarPlay: `cic_cpl-recovery.zip` of release 2026.12.15,
  sha256 `c6a4d290e61107c18681a9841e371773d49c28a1c8f2bf2184162ee658a45be0`

Its files are copied unchanged, licence files included. No MFi identity is in that zip or in this program; each user
adds their own. CPPlugin, libcicplay and the c64avc decoder are licensed under the GNU General Public License v3.0;
its `cicaalive` and `dspload` come from AAPlugin and stay under the PolyForm Noncommercial License 1.0.0
(Required Notice: Copyright (c) 2026 josemalm32). Its install menu (`INSTMENU`) is under the same PolyForm license
(Required Notice: Install menu by jmalm and scrypt_tokens). Its NOTICE file lists mbed TLS, lwIP and its other parts.

> Copyright (C) 2026 CPL-CIC_Plugin contributors

## More apps from other authors (not part of this program)

Each is its project's official release, checked against its sha256 and never changed:

- HUD Plus by LeongKY (<https://github.com/LeongKY/HUD-Plus>), release v1.0.9, `HUD-Plus-v1.0.9-Windows.zip`,
  sha256 `5ece1e36d96655446b741fc7f219297c07b601b48f5c482a5954f19a7f5f2cbb`. Installed by the release's own head-unit
  script (the part `scripts/Install-F15HudPlus.ps1` sends to the car), filled in as that script fills it. MIT License;
  its menu plugin (`src/hudplus_plugin.cpp`, `libHUDPlus.so`) is under the PolyForm Noncommercial License 1.0.0.
  Required Notice: Copyright 2026 nbtevo-carplay-advanced contributors.
  Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto).
- BoostDeck, ShiftDeck and Engine Fault Codes from EntryNav-Apps by CallMeLewis
  (<https://github.com/CallMeLewis/EntryNav-Apps>), release v0.1.3, each its own `*-0.1.3-armhf.tar`, installed by its
  own `setup.sh`. MIT License (Copyright (c) 2026 ID6 Apps contributors; full text in `packages/README.txt`).
- myNBT Apps Manager by Kammelleon (<https://github.com/Kammelleon/myNBT-iD4-Apps>), release v1.2.0,
  `myNBT-Apps-Manager-1.2.0.exe`, sha256 `6e615a2c52822186f06a5af3f4d56ef019253598fb0b9d30e18cf804440de093`.
  Not in the release zip: downloaded when its button is clicked and opened unchanged; it installs the apps itself.
  GPL-3.0-only with an author attribution term; its readers contain a PolyForm Noncommercial 1.0.0 part, so a release
  as a whole is for noncommercial use only.
  Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto).
- ID6 Apps by CalgonDD (<https://github.com/CalgonDD/Custom-ID6-Apps>), release v2.1.0,
  `ID6-App-Installer-Windows-x64.zip`, sha256 `f3ca45dc924315bbf607910a0224c7122cffc31a5fee3b9f9169b3c8586f81f8`.
  Not in the release zip: downloaded when its button is clicked, unpacked unchanged next to the app and opened; it
  installs the apps itself. PolyForm Strict License 1.0.0 (free for personal use; not sold, copied on or installed for
  payment); its third-party licences are in its folder.
  Required Notice: Copyright (c) 2026 CalgonDD (https://github.com/CalgonDD/Custom-ID6-Apps).

- mgu Store by Robert Nisipeanu and IterioDev (<https://github.com/robertnisipeanu/mgu-store>), its Windows installer
  `mgu-install-windows-x64.exe.gz` from the release named `installer` (published 2026-11-01), sha256
  `ef2bd527c00336b33fc78b82ecb3d2605a77e8fbc8bfebb6cfe613109c147d3f`. Not in the release zip: downloaded when its
  button is clicked, unpacked unchanged next to the app and opened in a window of its own; it installs the Store, and
  the Store installs every app on the car from its authors' own sources. GPL-3.0-or-later; its third-party parts are
  listed in its `THIRD_PARTY_NOTICES.md`.

- NBT-Evo SSH Unlocker by Xayanix (<https://github.com/Xayanix/nbt-evo-ssh-unlocker>), commit `1791228bb5d8`, its
  three files each checked by sha256 (`notices/PERMISSION-xayanix-nbt-evo-ssh-unlocker.txt`). Used with the author's
  permission; not in the release zip: downloaded when its button is clicked and opened unchanged with its own launcher.
- MGU-SSH by cauliflowermossgrape (<https://github.com/cauliflowermossgrape/idrive7-8-ssh-root>), release v1.4.0,
  `MGU-SSH-windows.zip`, sha256 `68452a4389617fefc851ed435ef789353f15a38505b18230ed9db561359c3fe5`. Not in the release
  zip: downloaded when its button is clicked, unpacked unchanged next to the app and opened; it turns root SSH on
  itself, and the keys it saves stay in its own folder. The Unlicense (public domain).

## The packages folder of the release zip

The release zip also carries the NBT, nbt-wireless, NBT EVO (two) and EntryNav2 (two) packages above and the three
EntryNav-Apps archives in a folder of their own (`packages`), each the official
release byte for byte, unchanged, with its sha256 checked by the app, so every Install works in the car without
internet. They are not part of this program and not under its GPL licence: they are passed on free of charge, for
noncommercial use, as their licences allow, with every Required Notice; `packages/README.txt` lists each one with
its project, licence and notices. Do not sell them or bundle them with anything sold.

## Upstream notices (reproduced in full and unmodified; also shown on the installer's About tab)

Required Notice: Copyright (c) 2026 the NBT Android Auto contributors

Required Notice: Copyright (c) 2026 Valentin Radu <valentin.radu@valinet.ro>

Required Notice: Copyright (c) 2026 JayJay3071 and the NBT Android Auto contributors

Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)

Source of the GPL-3.0-only contributions: <https://github.com/JayJay3071/nbt-android-auto>

The full text of Valentin Radu's Additional Permission for Binary Releases is in
[notices/PERMISSION-valinet-binary-releases.txt](notices/PERMISSION-valinet-binary-releases.txt), unmodified.
