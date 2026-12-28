# Notices

## This project

NBT Android Auto is licensed under the PolyForm Noncommercial License 1.0.0 (see [LICENSE](LICENSE),
`SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0`), except the files listed under
[GPLv3 parts](#gplv3-parts), which are licensed under the GNU General Public License version 3.

Required Notice: Copyright (c) 2026 the NBT Android Auto contributors

## NBT-AAD

Parts of this project are taken from or based on NBT-AAD by nanaisu,
<https://github.com/Sq00ky/Supra-iDrive6-Android-Auto>, licensed under the PolyForm Noncommercial License 1.0.0:

- `src/android_auto/knob/ref/` (MOST/DSI client, CCS controller decoding)
- `src/android_auto/aa_cryptor.hpp`, `src/android_auto/aa_cryptor_mbedtls.cpp`
- `src/android_auto/accessory_window.c`, `src/android_auto/oneplus_aoa.c`, `src/android_auto/tls_usb_probe.cpp`
- the Android Auto protocol core (`aa_session`, `sdr_builder`, `audio_acks`, `crash_handler`), which is built from the
  upstream repository at commit `41975f2` plus `scripts/aa_session_overlay.py` and [patches/](patches/) (both are
  modifications of NBT-AAD under the same license) and is contained in the `oneplus_native` binary
- the head-unit TLS identity `cert.pem` / `key.pem` / `ca.pem` shipped in the installer payload (the well-known
  Android Auto head-unit test identity, as embedded in upstream `aa_cryptor.cpp`; it is public and not a secret)

Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)

The license text is also kept next to the code in [src/android_auto/LICENSE.NBT-AAD.md](src/android_auto/LICENSE.NBT-AAD.md).

## Mbed TLS

The QNX binaries are statically linked against Mbed TLS 3.6.7 (<https://github.com/Mbed-TLS/mbedtls>),
Copyright The Mbed TLS Contributors, licensed under the Apache License 2.0
(<https://www.apache.org/licenses/LICENSE-2.0>). Mbed TLS is not included in this repository; the build scripts
download the release archive.

## FFmpeg

`nbt_decoder` is statically linked against FFmpeg 2.8.22 (<https://ffmpeg.org/>, tag `n2.8.22`), built with only the
H.264 decoder and no GPL or non-free parts, licensed under the GNU Lesser General Public License 2.1 or later
(<https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html>). FFmpeg is not included in this repository; the build
scripts download that tag, and [scripts/ffmpeg_qnx.py](scripts/ffmpeg_qnx.py),
[scripts/build_qnx.py](scripts/build_qnx.py) and `src/android_auto/decoder/ffmpeg/` (configuration,
list of files with their SHA-256) rebuild the same libraries, so `nbt_decoder` can be relinked against a modified
FFmpeg. The assembly is built with yasm 1.3.0 (BSD), which is not part of the binaries.

FFmpeg's VDPAU interface is built in (for the car's hardware decoder, `--hw`); it needs libvdpau's header
`vdpau/vdpau.h`, kept in `src/android_auto/decoder/ffmpeg/vdpau/` under its MIT licence (Copyright (c) 2008-2015
NVIDIA Corporation, notice in the file). libvdpau itself is not used.

## Dropbear and OpenSSH's sftp-server

"Enable SSH and SFTP on port 8000" ([docs/REMOTE.md](docs/REMOTE.md)) is served by two programs of others, built
unchanged from their sources: `dropbear`, the SSH server of Dropbear 2026.95
(<https://matt.ucc.asn.au/dropbear/dropbear.html>, tag `DROPBEAR_2026.95`) with the libtomcrypt and libtommath it
carries, and `sftp-server` of OpenSSH 10.6p2 (<https://www.openssh.com>, openssh-portable tag `V_10_6_P2`). Neither
is included in this repository; the build scripts fetch those tags (`scripts/ssh_deps.py`). What is ours in them is in
`src/ssh` (their `config.h` for QNX 6.5, Dropbear's options, the login).

Dropbear: Copyright (c) 2002-2020 Matt Johnston, portions copyright (c) 2004 Mihnea Stoenescu, under the MIT licence;
parts of it come from other authors under their own permissive licences. OpenSSH: BSD and similar licences of its
authors. Their notices in full are Dropbear's `LICENSE` and OpenSSH's `LICENCE`, which the installer package carries
next to the programs as `dropbear.LICENSE` and `sftp-server.LICENCE`.

## lwIP and Monocypher

`nbt_carplay` (wired CarPlay) is statically linked against lwIP 2.2.1 (<https://savannah.nongnu.org/projects/lwip>,
tag `STABLE-2_2_1_RELEASE`) and Monocypher 4.0.2 (<https://monocypher.org>, tag `4.0.2`). Neither is included in this
repository; the build scripts fetch those tags (`scripts/carplay_deps.py`).

lwIP: Copyright (c) 2001, 2002 Swedish Institute of Computer Science. All rights reserved. Redistribution and use in
source and binary forms, with or without modification, are permitted provided that the following conditions are met:
1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following
disclaimer. 2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and
the following disclaimer in the documentation and/or other materials provided with the distribution. 3. The name of
the author may not be used to endorse or promote products derived from this software without specific prior written
permission. THIS SOFTWARE IS PROVIDED BY THE AUTHOR ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT
SHALL THE AUTHOR BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.

Monocypher: dual-licensed, used here under CC0-1.0 (public domain) or, as a fallback, the 2-clause BSD license:
Copyright (c) 2017-2023, Loup Vaillant; Copyright (c) 2017-2019, Michael Savage; Copyright (c) 2017-2023, Fabio
Scotoni. All rights reserved. Redistribution and use in source and binary forms, with or without modification, are
permitted provided that the source code and binary redistributions retain this notice and its disclaimer (THE SOFTWARE
IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND).

## libopus and FAAD2

`nbt_carplay` (wireless CarPlay's audio) is also statically linked against libopus 1.5.2 (<https://opus-codec.org>,
GitHub `xiph/opus`, tag `v1.5.2`) and FAAD2 2.11.2 (<https://github.com/knik0/faad2>, tag `2.11.2`). Neither is
included in this repository; the build scripts fetch those tags (`scripts/carplay_deps.py`).

libopus: Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic, Jean-Marc Valin, Timothy B. Terriberry, CSIRO, Gregory
Maxwell, Mark Borgerding, Erik de Castro Lopo, Mozilla, Amazon. Redistribution and use in source and binary forms,
with or without modification, are permitted provided that the following conditions are met: - Redistributions of
source code must retain the above copyright notice, this list of conditions and the following disclaimer. -
Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following
disclaimer in the documentation and/or other materials provided with the distribution. - Neither the name of Internet
Society, IETF or IETF Trust, nor the names of specific contributors, may be used to endorse or promote products
derived from this software without specific prior written permission. THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT
HOLDERS AND CONTRIBUTORS ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR
BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.

FAAD2: Copyright (C) 2003-2005 M. Bakker, Nero AG, http://www.nero.com, and contributors; GNU General Public License,
version 2 or (at your option) any later version, used here under version 3 with the rest of `nbt_carplay`.

## xcertplay

The CarPlay protocol knowledge in `src/carplay/` (USB, iAP2, AirPlay messages, keys, HID descriptors, audio format
bits) follows xcertplay (<https://github.com/shilapi/xcertplay>, GPL-3.0), which was read as the reference; no Kotlin
code is included.

## ChairPlay, DiPlay, BimmerGestalt

Facts used for the car's position in CarPlay (`src/carplay/cp_location.c`, `cp_iap2.c`), read as documentation; no code was
copied. ChairPlay (GPL-3.0): the form of the location sentences. DiPlay (<https://github.com/shihabal3amri/DiPlay>), pull
request 157: iOS takes an accessory's location on one iAP2 link only. BimmerGestalt
(<https://github.com/BimmerGestalt/AndroidAutoIdrive>): iDrive 4 counts the heading 0 to 255, counter-clockwise.

## DejaVu fonts

`src/android_auto/decoder/nbt_panel_font.h` and `src/android_auto/decoder/nbt_notice.font` hold glyph bitmaps
rendered from DejaVu Sans and DejaVu Sans Bold (<https://dejavu-fonts.github.io/>). Fonts are (c) Bitstream (see below); DejaVu changes are in public domain.
Bitstream Vera Fonts Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is a trademark of
Bitstream, Inc. Permission is hereby granted, free of charge, to any person obtaining a copy of the fonts accompanying
this license ("Fonts") and associated documentation files, to reproduce and distribute the Font Software, including
without limitation the rights to use, copy, merge, publish, distribute, and/or sell copies of the Font Software, and
to permit persons to whom the Font Software is furnished to do so, subject to the conditions of the Bitstream Vera
Fonts license (<https://dejavu-fonts.github.io/License.html>), whose copyright and trademark notices are reproduced
here.

## Roboto

The second set of digit templates in `src/android_auto/decoder/nbt_sli.h` (`kSliTpl[1]`, 8 x 12 ink grids) is
drawn from Roboto Bold (<https://github.com/googlefonts/roboto>), Copyright 2011 Google Inc., licensed under the
Apache License 2.0 (<https://www.apache.org/licenses/LICENSE-2.0>).

## FreeBSD rtwn

`src/wifi/rtwn/` (in `nbt_wifi`) is the RTL8821AU part of FreeBSD's rtwn(4) driver (`sys/dev/rtwn`, freebsd-src
commit `c87fbaa7`, 2026-12-14), ported to a user program: functions extracted unchanged apart from marked lines, a
compatibility header and glue of our own under the same terms. The register, descriptor, firmware and ROM headers it
includes are not in this repository: the build downloads them from that commit (`scripts/wifi_deps.py`) and applies
`patches/freebsd-rtwn-headers.patch` (includes for one folder; in four headers the parts that need FreeBSD's kernel and
net80211 left out). Copyright (c) 2010 Damien Bergamini, (c) 2014 Kevin Lo, (c) 2015-2016 Andriy Voskoboinyk; the
rtl8192c and if_rtwn parts under the ISC license, the others under the BSD 2-Clause license; the full notices are at
the top of each file.

## Linux rtw88

`nbt_wifi` contains Linux's rtw88 driver (`drivers/net/wireless/realtek/rtw88`, Copyright Realtek Corporation),
unmodified: the build downloads it from microsoft/WSL2-Linux-Kernel commit `a989171929be` (Linux 6.18,
`scripts/wifi_deps.py`). It is dual-licensed GPL-2.0 OR BSD-3-Clause and used here under the BSD-3-Clause terms; the
notices are at the top of each file. `src/wifi/rtw88/` (its kernel compatibility header and glue) is under the same
dual license.

## Realtek firmware

The release payload carries Realtek's RTL8821AU firmware `rtl8821aufw.bin`, unmodified, with its licence text
(`wifi-firmware/rtl8821aufw.bin.licence.txt`: redistribution in binary form without modification, with the copyright
notice and disclaimer). It is not in this repository; the build takes it from `local/wifi/`
([docs/WIRELESS-LOCAL-WIFI.md](docs/WIRELESS-LOCAL-WIFI.md#firmware)). The same holds for the RTL8822B firmware
`rtw8822b_fw.bin` (TP-Link Archer T3U) from linux-firmware, under the same licence text
(`wifi-firmware/rtw8822b_fw.bin.licence.txt`), when the build has it.

## Installer

The installer app bundles Python, Tcl/Tk and paramiko (LGPL-2.1, <https://www.paramiko.org/>) with its dependencies
(cryptography, bcrypt, PyNaCl, cffi; Apache-2.0/BSD/MIT), packed with PyInstaller (GPL-2.0 with bootloader
exception). Their licenses ship inside the packaged app; the Python version uses them as installed by `pip`.

## Not included

No BMW, Harman, NVIDIA, Cinemo or QNX software is included in this repository or its releases (Realtek's Wi-Fi
firmware, above, only in the releases). The programs use the
libraries that are already installed on the head unit at run time. Building requires the QNX Software Development
Platform 6.5, which you have to obtain under its own license.

## xterm.js

The Terminal page of `nbt_remote` (`src/remote/wwwroot/static/`) contains xterm.js 6.0.0 (`xterm.js`, `xterm.css`) and its
addon-fit 0.11.0 (`addon-fit.js`), <https://xtermjs.org/>, unchanged but for the reference to a source map at the end.

```
Copyright (c) 2017-2019, The xterm.js authors (https://github.com/xtermjs/xterm.js)
Copyright (c) 2014-2016, SourceLair Private Company (https://www.sourcelair.com)
Copyright (c) 2012-2013, Christopher Jeffrey (https://github.com/chjj/)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

addon-fit:

```
Copyright (c) 2019, The xterm.js authors (https://github.com/xtermjs/xterm.js)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Leaflet

The Route Simulation page of `nbt_remote` (`src/remote/wwwroot/static/leaflet/`) contains Leaflet 1.9.4 (`leaflet.js`,
`leaflet.css`, unchanged, as published at <https://unpkg.com/leaflet@1.9.4/dist/>), <https://leafletjs.com/>. Its maps are
OpenStreetMap's tiles (© OpenStreetMap contributors, ODbL), loaded by the browser.

```
BSD 2-Clause License

Copyright (c) 2010-2023, Volodymyr Agafonkin
Copyright (c) 2010-2011, CloudMade
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Bootstrap, Font Awesome, ReconnectingWebSocket, Apollo

The web page of `nbt_remote` (`src/remote/wwwroot/`) contains Bootstrap 5.3.3 (<https://getbootstrap.com/>, Copyright
2011-2024 The Bootstrap Authors, MIT), Font Awesome Free 6.7.0 (<https://fontawesome.com>, Copyright 2024 Fonticons, Inc.,
fonts SIL OFL 1.1, code MIT, icons CC BY 4.0, see `src/remote/wwwroot/static/fa/LICENSE.txt`) and, in `static/index.js`,
ReconnectingWebSocket (Copyright 2010-2012 Joe Walnes, MIT). The page itself (`default.html`, `static/index.js`,
`static/index.css`, `static/joystick.css`) and its language files come from the Apollo project, given by its author.

## GPLv3 parts

These files are licensed under the GNU General Public License version 3 (see
[LICENSE-GPL-3.0.txt](LICENSE-GPL-3.0.txt), `SPDX-License-Identifier: GPL-3.0-only`), with the additional
permission below. They contain no code from NBT-AAD or the rest of this project:

- the decoder `nbt_decoder`: `src/android_auto/decoder/nbt_decoder.c`, `src/android_auto/decoder/ffmpeg/objects.txt`
  and `src/android_auto/decoder/ffmpeg/sources.txt`, and the FFmpeg build scripts `scripts/ffmpeg_qnx.py` and
  `scripts/build_qnx.py`
- its hardware decoding path: `src/android_auto/decoder/nbt_hwdec.h`
- its trip computer box: the icons in `src/android_auto/decoder/nbt_panel_font.h` (the glyph bitmaps rendered from
  DejaVu Sans stay under the DejaVu / Bitstream Vera font license, see [DejaVu fonts](#dejavu-fonts)) and their
  generator `scripts/gen_panel_font.py`
- its stability notice: `src/android_auto/decoder/nbt_notice.h`, `src/android_auto/decoder/nbt_boot_picture.h`, the
  generator `scripts/gen_notice_font.py` (the glyphs in `nbt_notice.font` stay under the DejaVu / Bitstream Vera
  font license, see [DejaVu fonts](#dejavu-fonts)) and the emulator's `scripts/emulator/notice_emu.c`
- its speed limit sign reader `src/android_auto/decoder/nbt_sli.h`, Copyright (C) 2026 Rainer Tok, who also offers it
  under the MIT license (`GPL-3.0-only OR MIT`); its Roboto digit templates, see [Roboto](#roboto)
- `src/idrive/reboot/nbt_reset.c`, `src/idrive/reboot/hsfz.h`
- the car's position for CarPlay: `src/idrive/vehicle_feed.hpp`, `src/idrive/dr_page.hpp`, `src/android_auto/knob/motion_feed.hpp` and their tests
  (`cp_location.c`, `cp_dr.c`, `cp_loc_feed.c` as all of `src/carplay/`)
- local wireless mode: `src/wifi/` (`nbt_wifi`, its tests and `wifi.conf.default`) except `src/wifi/rtwn/`,
  `patches/freebsd-rtwn-headers.patch` (see [FreeBSD rtwn](#freebsd-rtwn)) and `src/wifi/rtw88/` (see
  [Linux rtw88](#linux-rtw88)), `scripts/wifi_deps.py`, and
  `src/carplay/nbt_iapgate.c`, `cp_wifi.c`, `cp_bt.c`, `cp_mdns.c`,
  `cp_mdns_msg.c` with their tests (as all of `src/carplay/`)
- `src/android_auto/nbt_btlink.c`
- `scripts/nbt-gpu-watch.sh` (records iDrive's graphics hang)
- the CarPlay work: everything in `src/carplay/` (`nbt_carplay`, its parts and host tests, `lwip_port/`, the probe),
  `docs/CARPLAY.md`, `scripts/mbedtls_empty_name.py`, `scripts/carplay_deps.py`, `scripts/carplay_test.py`,
  `scripts/carplay_wireless_test.py`
- the wireless CarPlay bridge board: everything in `radxa/`, `docs/WIRELESS-BRIDGE.md`
- `docs/DECODER.md`, `docs/FORK-CHANGES.md`, `docs/WORKFLOW.md`, `docs/SSH-ACCESS-SERIAL.md`, `docs/WIRELESS.md`

The other files in `src/android_auto/decoder/ffmpeg/` (`config.h`, `config.asm`, `avconfig.h`, `ffversion.h`) are
generated by FFmpeg's configure and stay under FFmpeg's license (LGPL 2.1 or later); `vdpau/vdpau.h` and
`vdpau/vdpau_x11.h` stay under libvdpau's MIT license (see [FFmpeg](#ffmpeg)).

Copyright (C) 2026 Valentin Radu

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public
License as published by the Free Software Foundation, version 3.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied
warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

Additional permission under GNU GPL version 3 section 7: If you modify this program, or any covered work, by linking
or combining it with the libraries of the BMW NBT head unit (its operating system and its NVIDIA multimedia and
window libraries, such as `libnmsdk.so`, `libKD.so` and `libwal_nvidia.so`, and the libraries they use), containing
parts covered by the terms of their own licenses, the licensors of this program grant you additional permission to
convey the resulting work. Corresponding Source for a non-source form of such a combination shall not include the
source code for the parts of those libraries.

## Trademarks

BMW and iDrive are trademarks of BMW AG. Android and Android Auto are trademarks of Google LLC. This project is not
affiliated with or endorsed by them.
