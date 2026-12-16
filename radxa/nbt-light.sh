#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 E-Sys MAX (esysmax.com)
#
# Makes the Radxa ZERO 3W light, fast and car-proof (on top of upstream docs/WIRELESS-BRIDGE.md "headless mode"):
# no desktop, no printing/samba/updates/time sync, logs in RAM (the car cuts power without warning), no U-Boot wait.
# Keeps everything CarPlay needs: NetworkManager, wpa_supplicant, avahi, bluetooth, rsetup*, ssh, nbt-*.
# Safe to run again. Changes take effect at the next boot (nothing is stopped now, so an SSH session survives).
set -u
[ "$(id -u)" = 0 ] || { echo "nbt-light: run it with sudo"; exit 1; }
systemctl set-default multi-user.target
for s in NetworkManager-wait-online.service samba-ad-dc.service smbd.service nmbd.service cups.service \
    cups-browsed.service accounts-daemon.service udisks2.service upower.service rtkit-daemon.service \
    rockchip-chromium-x11-utils.service e2scrub_reap.service systemd-boot-update.service zramswap.service \
    gdm.service sddm.service lightdm.service haveged.service lm-sensors.service rkaiq_3A.service \
    rknpu2.service systemd-pstore.service systemd-sysext.service systemd-timesyncd.service \
    ModemManager.service unattended-upgrades.service packagekit.service \
    apt-daily.timer apt-daily-upgrade.timer man-db.timer; do
    systemctl disable "$s" >/dev/null 2>&1 && echo "nbt-light: off  $s"
done
for s in plymouth-start.service plymouth-quit-wait.service plymouth-read-write.service systemd-boot-update.service; do
    systemctl mask "$s" >/dev/null 2>&1
done
# logs in RAM: no SD writes while driving (journald), 16 MB at most
J=/etc/systemd/journald.conf
if [ -f "$J" ]; then
    sed -i 's/^#*Storage=.*/Storage=volatile/; s/^#*RuntimeMaxUse=.*/RuntimeMaxUse=16M/' "$J"
    grep -q '^Storage=volatile' "$J" || printf '[Journal]\nStorage=volatile\nRuntimeMaxUse=16M\n' >> "$J"
fi
# no 1 s U-Boot menu
U=/etc/default/u-boot
if [ -f "$U" ]; then
    sed -i 's/^#*U_BOOT_TIMEOUT=.*/U_BOOT_TIMEOUT="0"/; s/^#*U_BOOT_PROMPT=.*/U_BOOT_PROMPT="0"/' "$U"
    command -v u-boot-update >/dev/null 2>&1 && u-boot-update >/dev/null 2>&1 && echo "nbt-light: U-Boot wait off"
fi
# the iPhone shows the Bluetooth name = host name
hostnamectl hostname BMW-CarPlay 2>/dev/null || echo BMW-CarPlay > /etc/hostname
echo "nbt-light: done"
