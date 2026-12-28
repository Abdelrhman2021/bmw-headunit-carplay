//! Opening SSH on an original NBT (iDrive 4) the public way (Bimmerfest "Enable SSH", tested by its author on NBT ID4,
//! I-level F025-17-03-510; same sysetshell lines as upstream docs/SSH-ACCESS-SERIAL.md):
//! 1. ssh-stick: HU Tool's NBT-SSH unlock file (built in, shared with its author's permission; or the user's own file)
//!    goes alone onto an empty FAT32 USB stick as UPD12345.bin, read back.
//! 2. In the car: stick in, iDrive > Settings > Software update > Update software. It ends with an error (normal);
//!    SSH then answers on port 31 (root, the public NBT password), which the app finds by itself.
//! 3. ssh-open, on port 31: sysetshell, connect, login Diagnose, getk / setk SYS_DEBUG=0x01 / getk, store. After the
//!    car has slept, SSH answers on port 22 without the stick. Nothing is stored unless every answer was clean and
//!    the value read back (when the unit shows one) is 1.
use crate::{Nbt, Opts, R, LINK};
use russh::ChannelMsg;
use std::path::Path;
use std::time::{Duration, Instant};

/// the name the guide gives the file on the stick (any five digits)
const STICK_NAME: &str = "UPD12345.bin";

/// sha256 of the HU Tool NBT-SSH file (a tar that adds a start-up plugin: firewall off, sshd on port 31)
const KNOWN_NBT_SSH: &str = "7cb83e5524aa8921fa698e1cd21b4bac23c3110324196171866dfa1f6799d711";

/// that file, built in: HU Tool's author allowed sharing it with this app (notices/PERMISSION-hutool-nbt-ssh.txt)
const BUILT_IN: &[u8] = include_bytes!("../unlock/NBT_SSH.BIN");

/// the start of the error when no way started sysetshell (main.rs then restarts the head unit and tries once more)
pub(crate) const NOT_STARTED: &str = "sysetshell could not be started on this head unit";

/// words in an answer that mean the line did not work
const BAD: [&str; 10] = ["not found", "error", "denied", "invalid", "unknown", "fail", "incorrect", "no such", "not allowed", "refused"];

// ------------------------------------------------------------------------------------------------- the USB stick

/// the removable drives of this laptop: root ("E:\") and file system ("FAT32")
pub(crate) fn removable_drives() -> Vec<(String, String)> {
    if let Some(dir) = crate::test_hook("NBT_TEST_STICK") {
        return vec![(dir, crate::test_hook("NBT_TEST_STICK_FS").unwrap_or_else(|| "FAT32".into()))];
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(root: *const u16) -> u32;
            fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, max_len: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> i32;
        }
        let mut v = Vec::new();
        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26u8 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i) as char);
            let w: Vec<u16> = root.encode_utf16().chain([0]).collect();
            if unsafe { GetDriveTypeW(w.as_ptr()) } != 2 {
                continue; // DRIVE_REMOVABLE only: never a laptop disk
            }
            let mut fs = [0u16; 32];
            let (mut a, mut b, mut c) = (0u32, 0u32, 0u32);
            let ok = unsafe { GetVolumeInformationW(w.as_ptr(), std::ptr::null_mut(), 0, &mut a, &mut b, &mut c, fs.as_mut_ptr(), fs.len() as u32) };
            let fs = if ok != 0 { String::from_utf16_lossy(&fs[..fs.iter().position(|&x| x == 0).unwrap_or(0)]) } else { "not ready".into() };
            v.push((root, fs));
        }
        v
    }
    #[cfg(not(windows))]
    {
        // `list` names the volumes but not their file system, `info` tells the rest
        mounted_volumes(&diskutil(&["list", "-plist", "external", "physical"])).iter()
            .filter_map(|m| stick_volume(&diskutil(&["info", "-plist", m]))).collect()
    }
}

/// what a diskutil command prints; empty when it fails
#[cfg(not(windows))]
fn diskutil(args: &[&str]) -> String {
    std::process::Command::new("diskutil").args(args).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// the innermost <dict>s of a plist: in `diskutil list` the partitions, and a disk without any
#[cfg(not(windows))]
fn leaf_dicts(xml: &str) -> Vec<&str> {
    xml.split("<dict>").skip(1).filter_map(|d| d.split_once("</dict>").map(|(leaf, _)| leaf)).collect()
}

/// the mount points in `diskutil list -plist`
#[cfg(not(windows))]
fn mounted_volumes(xml: &str) -> Vec<String> {
    leaf_dicts(xml).into_iter().map(|d| plist_string(d, "MountPoint")).filter(|m| !m.is_empty()).collect()
}

/// mount point and file system from `diskutil info -plist`, only for removable media: the same rule as Windows'
/// DRIVE_REMOVABLE, so an external hard disk or SSD is never taken for a stick
#[cfg(not(windows))]
fn stick_volume(xml: &str) -> Option<(String, String)> {
    let mount = plist_string(xml, "MountPoint");
    if mount.is_empty() || !plist_bool(xml, "RemovableMedia")? || plist_bool(xml, "Internal")? {
        return None;
    }
    let name = plist_string(xml, "FilesystemName"); // "MS-DOS FAT32", "ExFAT"
    let fs = if name.to_uppercase().contains("FAT32") { "FAT32".into() } else if name.is_empty() { "unknown".into() } else { name };
    Some((mount, fs))
}

/// the partitions of one disk in `diskutil list -plist diskN`, without the small EFI one macOS adds by itself
#[cfg(not(windows))]
fn data_partitions(xml: &str, disk: &str) -> usize {
    leaf_dicts(xml).into_iter().filter(|d| {
        let id = plist_string(d, "DeviceIdentifier");
        !id.is_empty() && id != disk && plist_string(d, "Content") != "EFI"
    }).count()
}

/// read a <true/> or <false/> after a <key>name</key> in plist XML
#[cfg(not(windows))]
fn plist_bool(xml: &str, key: &str) -> Option<bool> {
    let after = xml.split_once(&format!("<key>{key}</key>"))?.1.trim_start();
    if after.starts_with("<true/>") { Some(true) } else if after.starts_with("<false/>") { Some(false) } else { None }
}

/// read a <string> value after a <key>name</key> in plist XML
#[cfg(not(windows))]
fn plist_string(xml: &str, key: &str) -> String {
    let needle = format!("<key>{key}</key>");
    let Some(ki) = xml.find(&needle) else { return String::new() };
    let after = &xml[ki + needle.len()..];
    let Some(si) = after.find("<string>") else { return String::new() };
    let val_start = si + 8;
    let Some(ei) = after[val_start..].find("</string>") else { return String::new() };
    after[val_start..val_start + ei].replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// read an <integer> value after a <key>name</key> in plist XML
#[cfg(not(windows))]
fn plist_integer(xml: &str, key: &str) -> Option<u64> {
    let needle = format!("<key>{key}</key>");
    let ki = xml.find(&needle)?;
    let after = &xml[ki + needle.len()..];
    let si = after.find("<integer>")?;
    let val_start = si + 9;
    let ei = after[val_start..].find("</integer>")?;
    after[val_start..val_start + ei].trim().parse().ok()
}

/// format a removable drive as FAT32 (erases it). Only ever called on a drive `removable_drives()` returned,
/// so it can never touch a laptop disk. shortcut: Windows Format-Volume refuses FAT32 over 32 GB; a bigger stick
/// falls back to the "format it yourself" message. Returns where the empty stick is now (macOS names the folder after it). Upgrade to diskpart only if users ask for huge sticks.
#[cfg(windows)]
pub(crate) fn format_fat32(root: &str) -> R<String> {
    if let Some(dir) = crate::test_hook("NBT_TEST_STICK") {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(e.path()); // tests run on a folder: empty it to stand in for a format
        }
        return Ok(dir);
    }
    let letter = root.chars().next().ok_or("bad drive")?;
    // Windows makes FAT32 only up to 32 GB: say so before trying (the error text always contains "FAT32", so it cannot tell)
    if drive_bytes(root).is_some_and(|b| b > 32 * 1024 * 1024 * 1024) {
        return Err(format!("{root} is bigger than 32 GB: Windows cannot format it as FAT32. Use a USB stick of 32 GB or less. Nothing was erased."));
    }
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            &format!("Format-Volume -DriveLetter {letter} -FileSystem FAT32 -NewFileSystemLabel NBTSSH -Force -Confirm:$false -ErrorAction Stop")])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("Could not format {root}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Could not format {root} as FAT32. Format it yourself (right-click the drive > Format > FAT32), then click Prepare USB stick again."));
    }
    Ok(root.to_string())
}

/// the drive's whole size in bytes, None when Windows cannot say
#[cfg(windows)]
fn drive_bytes(root: &str) -> Option<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(root: *const u16, free: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
    }
    let w: Vec<u16> = root.encode_utf16().chain([0]).collect();
    let (mut a, mut total, mut c) = (0u64, 0u64, 0u64);
    (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut a, &mut total, &mut c) } != 0).then_some(total)
}

#[cfg(not(windows))]
pub(crate) fn format_fat32(root: &str) -> R<String> {
    if let Some(dir) = crate::test_hook("NBT_TEST_STICK") {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(e.path());
        }
        return Ok(dir);
    }
    // looked at again right before erasing: eraseDisk takes the whole disk, not only this volume
    let info = diskutil(&["info", "-plist", root]);
    let disk = plist_string(&info, "ParentWholeDisk");
    if stick_volume(&info).is_none_or(|(m, _)| m != root) || disk.is_empty() {
        return Err(format!("Could not format {root}: it is not a USB stick, or it is no longer in this laptop. Nothing was erased."));
    }
    match plist_integer(&diskutil(&["info", "-plist", &disk]), "Size") {
        Some(b) if b <= 32 * 1024 * 1024 * 1024 => {}
        Some(_) => return Err(format!("{root} is bigger than 32 GB. Use a USB stick of 32 GB or less. Nothing was erased.")),
        None => return Err(format!("Could not format {root}: macOS does not say how big it is. Nothing was erased.")),
    }
    let list = diskutil(&["list", "-plist", &disk]);
    if list.is_empty() || data_partitions(&list, &disk) > 1 {
        return Err(format!("Could not format {root}: there is more than one partition on this stick, and all of them would be erased. \
            Use another stick, or erase it yourself (Disk Utility > View > Show All Devices). Nothing was erased."));
    }
    // MBR: macOS would make a GUID partition map by itself, sticks for a car have the old one
    let out = std::process::Command::new("diskutil").args(["eraseDisk", "FAT32", "NBTSSH", "MBRFormat", &disk]).output()
        .map_err(|e| format!("Could not format {root}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Could not format {root} as FAT32: {}\nFormat it yourself (Disk Utility > Erase > MS-DOS (FAT), Master Boot Record), then click Prepare USB stick again.",
            String::from_utf8_lossy(&out.stderr).trim()));
    }
    // the folder has the new name now, "NBTSSH 1" when that one was taken
    for _ in 0..20 {
        if let Some(m) = mounted_volumes(&diskutil(&["list", "-plist", &disk])).into_iter().next() {
            return Ok(m);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("USB stick: it is formatted, but macOS does not show it yet. Take it out, put it in again, then click again.".into())
}

/// a software-update file is a tar archive ("ustar" at byte 257); anything else is not the unlock file
fn looks_like_unlock(data: &[u8]) -> bool {
    data.len() >= 512 && data.len() <= 1 << 20 && data.get(257..262) == Some(b"ustar")
}

/// the one USB stick to use: --drive, or the only removable drive (or the only FAT32 one)
pub(crate) fn pick_stick(o: &Opts) -> R<(String, String)> {
    // an empty card-reader slot is a removable drive with no media: never a choice, never "more than one stick"
    let look = || -> Vec<_> { removable_drives().into_iter().filter(|(_, f)| f != "not ready").collect() };
    let mut drives = look();
    // a stick with the Radxa's system on it has no drive letter: with the "erases it" click it becomes a normal one again
    if drives.is_empty() && o.format && crate::sdcard::free_stick()? {
        for _ in 0..30 {
            drives = look();
            if !drives.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if drives.is_empty() {
            return Err("USB stick: Windows made it empty but does not show it yet. Take it out, put it in again, then click again.".into());
        }
    }
    Ok(match &o.drive {
        Some(d) => {
            let want = d.trim_end_matches(['\\', '/']).to_uppercase();
            drives.iter().find(|(r, _)| r.trim_end_matches(['\\', '/']).to_uppercase() == want).cloned()
                .ok_or(format!("{d} is not a USB stick on this laptop"))?
        }
        None => match &drives[..] {
            [one] => one.clone(),
            [] if cfg!(not(windows)) => return Err("No USB stick in this laptop that this app can use (external hard disks and SSDs do not count). One is in? Erase it in Disk Utility as MS-DOS (FAT), Master Boot Record, then try again.".into()),
            [] => return Err("No USB stick in this laptop that Windows can read. One is in? Menu on the left > NBT Wireless (Radxa) > Make it normal again, then try again.".into()),
            // formatting erases: with two drives in (a camera SD card, a second stick) it never guesses which
            many if o.format => return Err(format!("More than one USB stick or memory card in this laptop ({}): take out all but the one for the car, then try again. Nothing was erased.", many.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>().join(", "))),
            many => {
                let fat: Vec<_> = many.iter().filter(|(_, f)| f.eq_ignore_ascii_case("FAT32")).collect();
                match &fat[..] {
                    [one] => (*one).clone(),
                    _ => return Err(format!("More than one USB stick ({}): leave only the one for the car in.", many.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
        },
    })
}

/// the one stick an erase button would erase, by name, and what tells it from another one (looked at on both clicks)
pub(crate) fn stick_now() -> (String, u32) {
    let drives: Vec<_> = removable_drives().into_iter().filter(|(_, f)| f != "not ready").collect();
    let [(root, _)] = &drives[..] else { return ("the stick".into(), 0) }; // none or several: the job says what to do
    #[allow(unused_mut)]
    let (mut label, mut serial) = ([0u16; 34], 0u32);
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, max_len: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> i32;
        }
        let w: Vec<u16> = root.encode_utf16().chain([0]).collect();
        let none = std::ptr::null_mut;
        unsafe { GetVolumeInformationW(w.as_ptr(), label.as_mut_ptr(), label.len() as u32, &mut serial, none(), none(), std::ptr::null_mut(), 0) };
    }
    #[cfg(not(windows))]
    {
        // the volume's id and size: another stick with the same name is another stick
        use std::hash::{Hash, Hasher};
        let info = diskutil(&["info", "-plist", root]);
        let bytes = plist_integer(&info, "TotalSize").unwrap_or(0);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (plist_string(&info, "ParentWholeDisk"), plist_string(&info, "VolumeUUID"), plist_string(&info, "DiskUUID"), bytes).hash(&mut h);
        serial = h.finish() as u32;
        for (to, c) in label.iter_mut().zip(format!("({:.1} GB)", bytes as f64 / 1e9).encode_utf16()) {
            *to = c;
        }
    }
    let label = String::from_utf16_lossy(&label[..label.iter().position(|&c| c == 0).unwrap_or(0)]);
    (format!("{} {label}", root.trim_end_matches('\\')).trim_end().to_string(), serial)
}

/// the files on the stick (OS metadata directories left out)
pub(crate) fn stick_files(root: &str) -> R<Vec<String>> {
    const SKIP: &[&str] = &["System Volume Information", ".fseventsd", ".Spotlight-V100", ".Trashes", ".DS_Store"];
    Ok(std::fs::read_dir(root)
        .map_err(|e| format!("Cannot open the stick {root}: {e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !SKIP.iter().any(|s| n.eq_ignore_ascii_case(s)))
        .collect())
}

/// macOS puts a hidden "._name" file next to what it writes on a FAT stick; the unlock file must be alone, and the car
/// has no use for it. Only the one of this path, and only when it really is such a file.
pub(crate) fn no_mac_double(path: &Path) {
    #[cfg(not(windows))]
    if let Some(name) = path.file_name() {
        let double = path.with_file_name(format!("._{}", name.to_string_lossy()));
        if std::fs::read(&double).is_ok_and(|d| d.starts_with(&[0, 5, 0x16, 7])) {
            let _ = std::fs::remove_file(&double);
        }
    }
    #[cfg(windows)]
    let _ = path;
}

/// The CarPlay package's own way out (its loader looks for this file name only): while the stick is in, nothing of it is loaded.
pub(crate) fn off_stick(o: &Opts) -> R<()> {
    let (root, fs) = pick_stick(o)?;
    if !fs.eq_ignore_ascii_case("FAT32") {
        return Err(format!("The stick {root} is {fs}: the NBT reads only FAT32. Use another USB stick, or format this one as FAT32 (that erases it)."));
    }
    let target = Path::new(&root).join("disable_aacp.txt");
    // never cuts an existing file: only the name counts
    std::fs::OpenOptions::new().append(true).create(true).open(&target).and_then(|f| f.sync_all()).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
    no_mac_double(&target);
    println!("Emergency stick ready: {} (nothing else on the stick was changed). Eject it.", target.display());
    println!("In the car: phone out, this stick into the NBT's USB port, then restart it: click Reboot head unit (ENET cable in, needs no SSH), or hold the volume knob until iDrive goes off and starts again.");
    println!("{}", crate::NO_REACTION);
    println!("While the stick is in, iDrive starts without CarPlay. Then click Remove, or Install again. Stick out and restart: CarPlay starts as before.");
    Ok(())
}

pub(crate) fn stick(o: &Opts) -> R<()> {
    // the user's own file when given, else the built-in one
    let (name, data) = match &o.file {
        Some(file) => (file.display().to_string(), std::fs::read(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?),
        None => ("built in (HU Tool NBT-SSH)".to_string(), BUILT_IN.to_vec()),
    };
    if !looks_like_unlock(&data) {
        return Err(format!("{name} is not an NBT software-update file. Leave the file box empty to use the built-in one. Nothing was copied."));
    }
    let sha = crate::sha256_hex(&data);
    println!("Unlock file {name} ({} bytes, sha256 {sha})", data.len());
    if sha == KNOWN_NBT_SSH {
        println!("Known NBT-SSH unlock file: it opens SSH on port 31.");
    } else if !data.windows(4).any(|w| w == b"sshd") {
        println!("Note: this file does not mention sshd. If SSH does not open on port 31 after the update step, make it again with HU Tool (Patching > NBT-SSH > Generate).");
    }
    let (mut root, fs) = pick_stick(o)?;
    // with --format the app makes the stick ready itself (erases it, FAT32); the GUI gets a second click first.
    // the drive is one removable_drives() returned (DRIVE_REMOVABLE), never a laptop disk.
    let empty = stick_files;
    if o.format && (!fs.eq_ignore_ascii_case("FAT32") || !empty(&root)?.is_empty()) {
        println!("Formatting the stick {root} as FAT32 (this erases it)...");
        root = format_fat32(&root)?;
        println!("Formatted {root} (FAT32, empty).");
    } else if !fs.eq_ignore_ascii_case("FAT32") {
        return Err(format!("The stick {root} is {fs}: the NBT reads only FAT32. Click Prepare USB stick (it formats it for you), or format it yourself as FAT32."));
    }
    let others = empty(&root)?;
    if !others.is_empty() {
        return Err(format!("The stick {root} is not empty ({}). The unlock file must be alone on it: use an empty stick, or let Prepare USB stick format it. Nothing was deleted.", others.join(", ")));
    }
    let target = Path::new(&root).join(STICK_NAME);
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
        f.write_all(&data).and_then(|_| f.sync_all()).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
    }
    if std::fs::read(&target).ok().as_deref() != Some(&data[..]) {
        return Err(format!("The copy on the stick ({}) is not the same as the file: try another stick.", target.display()));
    }
    no_mac_double(&target);
    println!("Stick ready: {} (read back, same bytes). Take it out the safe way (Eject).", target.display());
    println!("In the car: ignition on, ENET cable in, stick into the NBT's USB port, iDrive > Settings > Software update >");
    println!("Update software. It ends with an error: that is normal. Leave the stick in: SSH then opens on port 31.");
    println!("Then click Make SSH permanent (or Install right away, with the stick still in).");
    Ok(())
}

// ------------------------------------------------------------------------------------------------- sysetshell

/// an interactive session on the head unit: lines in, answers out (a terminal, like the guide's SSH client)
struct Console<'a> {
    nbt: &'a Nbt,
    ch: russh::Channel<russh::client::Msg>,
}

/// the answer without the echoed line (a terminal repeats what it was sent). The first match is the echo: the
/// answer itself may repeat the command ("sysetshell: cannot execute ..."), and that part must stay in the answer.
fn answer_part<'a>(out: &'a str, cmd: &str) -> &'a str {
    out.find(cmd).map(|i| &out[i + cmd.len()..]).unwrap_or(out)
}

/// the value in the answer to "getk SYS_DEBUG": the first number after the echo (0x01, 1, 0x00000001)
fn parse_value(out: &str) -> Option<u32> {
    let ans = answer_part(out, "getk SYS_DEBUG");
    // a real F10 NBT (12-18) answers NAME/TYPE/ID/MODIF/RGHTS/SIZE/VALUE lines: only VALUE counts
    // (the first number was ID 0xf0004109, odd, so it read as "already 1" and nothing was stored)
    let ans = ans.lines().find_map(|l| l.trim().strip_prefix("VALUE:")).unwrap_or(ans);
    ans.split(|c: char| !c.is_ascii_alphanumeric()).find_map(|t| match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => t.parse().ok(),
    })
}

/// the answer ends in a prompt ("syset:> ", "# ", "$ "): only the last line counts, and only a short one. The echo
/// of a line comes in pieces, and a piece may end in '$' ("...:$LD_LIBRARY_PATH sysetshell" cut after the '$'):
/// that is not a prompt, the answer is still on its way.
fn prompt_at_end(s: &str) -> bool {
    let last = last_line(s);
    !last.is_empty() && last.ends_with(['>', '#', '$']) && (last.len() <= 16 || login_prompt(last))
}

/// the last line, without the spaces and CR around it
fn last_line(s: &str) -> &str {
    s.rsplit('\n').next().unwrap_or(s).trim_matches([' ', '\r'])
}

/// the unit's own login prompt (its /etc/profile: PS1='$HOSTNAME:$PWD> ', "hu-intel:/dev/shmem>"): one word with a path
fn login_prompt(l: &str) -> bool {
    l.ends_with('>') && l.contains(":/") && !l.contains(char::is_whitespace)
}

/// the answer ends back in a plain shell ("# ", "$ ", or the login prompt): the program did not start, or it ended at once
fn shell_prompt_at_end(s: &str) -> bool {
    let last = last_line(s);
    matches!(last, "#" | "$") || login_prompt(last)
}

/// how long a quiet head unit may still be busy with the line: starting sysetshell, its connect and its store
/// can take seconds before they answer, and an answer that comes late would be read as the next line's
fn quiet_for(line: &str) -> Duration {
    if line.contains("sysetshell") || matches!(line, "connect" | "store") { Duration::from_secs(6) } else { Duration::from_secs(2) }
}

impl<'a> Console<'a> {
    fn open(nbt: &'a Nbt) -> R<Self> {
        let ch = nbt.rt.block_on(async {
            let link = |what: &str, e: russh::Error| format!("{LINK} ({what}: {e})");
            let ch = nbt.h.channel_open_session().await.map_err(|e| link("open", e))?;
            ch.request_pty(false, "dumb", 120, 40, 0, 0, &[]).await.map_err(|e| link("terminal", e))?;
            // the stick's SSH has PATH=/usr/bin:/bin:/usr/sbin:/sbin and no LD_LIBRARY_PATH; the unit's own login
            // (/etc/profile on a real F10 NBT) adds /boot/bin, /opt/sys/bin (sysetshell) and the library folders
            ch.exec(true, "PATH=/bin:/usr/bin:/sbin:/usr/sbin:/proc/boot:$PATH:/boot/bin:/opt/sys/bin:/opt/car/bin; \
                LD_LIBRARY_PATH=/boot/lib:/lib:/usr/lib:/opt/sys/lib; export PATH LD_LIBRARY_PATH; sh").await.map_err(|e| link("exec", e))?;
            Ok::<_, String>(ch)
        })?;
        let mut c = Console { nbt, ch };
        c.read(Duration::from_millis(1500), Duration::from_secs(5))?;
        Ok(c)
    }

    /// what the unit sends until a prompt ends it, or it has been quiet for `quiet` (at most `max`)
    fn read(&mut self, quiet: Duration, max: Duration) -> R<String> {
        let (ch, start) = (&mut self.ch, Instant::now());
        let out = self.nbt.rt.block_on(async {
            let mut out = Vec::new();
            loop {
                let left = max.saturating_sub(start.elapsed());
                let wait = if out.is_empty() { left } else { quiet.min(left) };
                match tokio::time::timeout(wait, ch.wait()).await {
                    Ok(Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. })) => {
                        out.extend_from_slice(&data);
                        if prompt_at_end(&String::from_utf8_lossy(&out)) {
                            break;
                        }
                    }
                    Ok(Some(ChannelMsg::Eof | ChannelMsg::Close)) | Ok(None) => break,
                    Ok(Some(_)) => {}
                    Err(_) => break,
                }
                if start.elapsed() >= max {
                    break;
                }
            }
            out
        });
        Ok(String::from_utf8_lossy(&out).replace('\r', ""))
    }

    /// one line: its answer, shown indented; an answer with a BAD word is an error
    fn send(&mut self, line: &str) -> R<String> {
        let ch = &self.ch;
        self.nbt.rt.block_on(ch.data(format!("{line}\n").as_bytes())).map_err(|e| format!("{LINK} (send: {e})"))?;
        let out = self.read(quiet_for(line), Duration::from_secs(if line == "store" { 60 } else { 30 }))?;
        println!("  > {line}");
        let answer = answer_part(&out, line);
        for l in answer.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
            println!("      {l}");
        }
        let low = answer.to_lowercase();
        if let Some(w) = BAD.iter().find(|w| low.contains(*w)) {
            return Err(format!("\"{line}\" did not work (the head unit said \"{w}\")"));
        }
        Ok(out)
    }

    fn leave(&mut self) {
        for l in ["exit", "exit"] {
            let _ = self.nbt.rt.block_on(self.ch.data(format!("{l}\n").as_bytes()));
            let _ = self.read(Duration::from_millis(800), Duration::from_secs(3));
        }
        let _ = self.nbt.rt.block_on(self.ch.close());
    }
}

/// SYS_DEBUG=0x01 stored: SSH on port 22 from the next start, without the stick
pub(crate) fn make_permanent(nbt: &Nbt, host: &str, port: u16) -> R<()> {
    if port != 31 && crate::test_hook("NBT_TEST_STICK_SSH").is_none() {
        return Err(if port == 22 {
            "SSH already answers on port 22: it is permanent already. Nothing to do: click Install.".to_string()
        } else {
            format!("This step works on the unlock stick's SSH (port 31); the head unit answers on port {port}.")
        });
    }
    if crate::ssh_answers(host, 22) {
        println!("SSH already answers on port 22: it is permanent already. Nothing to do.");
        return Ok(());
    }
    println!("Making SSH permanent (the guide's sysetshell lines; nothing is stored unless every answer is clean):");
    let mut c = Console::open(nbt)?;
    let r = steps(&mut c);
    c.leave();
    let stored = r?;
    if stored {
        println!("\nStored: SYS_DEBUG = 1.");
    } else {
        println!("\nSYS_DEBUG is already 1 on this head unit: nothing to write.");
    }
    println!("Next: Install now if you like (the stick stays in). Afterwards: stick out, cables off, lock the car and let it");
    println!("sleep (about 15 minutes). From the next start SSH answers on port 22 without the stick, same password.");
    println!("BMW's dealer diagnostic may list a fault that the head unit was accessed: normal.");
    Ok(())
}

/// The unlock file's start-up entry on the head unit. It stays there after the stick is out, and every 15 s its libsrm.so
/// runs `pfctl -d` (and sshd on port 31). BMW's own online connection (nat_NAD) lives in that packet filter, so with it off
/// My BMW, remote lock, BMW Online and the automatic clock stop. Found and fixed by owners (nbt-android-auto issues #179
/// and #195, NBT_O16255A): srm.cfg out of the way + a restart, with SSH on port 22; undone by putting the name back.
const SRM: &str = "/var/opt/sys/srm.cfg";
const SRM_OFF: &str = "/var/opt/sys/srm.cfg.off";

/// the start of every refusal of the online fix (main.rs explains them)
pub(crate) const ONLINE: &str = "BMW online fix";

/// srm.cfg is the unlock file's own: BMW's or another tool's start-up entry is never touched
fn unlock_entry(cfg: &str) -> bool {
    cfg.contains("<SRM-config>") && cfg.contains("/../var/opt/sys/libsrm<")
}

/// the unlock file's start-up entry is active on this head unit (reads only)
pub(crate) fn online_blocked(nbt: &Nbt) -> R<bool> {
    Ok(unlock_entry(&nbt.read(&format!("cat {SRM} 2>/dev/null"))?))
}

/// Moves the entry aside (undo: back). true = changed, restart next. `on_stick`: this login runs on port 31, which the fix
/// closes, so it is refused there: SSH must have proven itself on port 22 first.
pub(crate) fn online_fix(nbt: &Nbt, undo: bool, on_stick: bool) -> R<bool> {
    let (from, to) = if undo { (SRM_OFF, SRM) } else { (SRM, SRM_OFF) };
    let has = |p: &str| -> R<String> { nbt.read(&format!("cat {p} 2>/dev/null")) };
    let cfg = has(from)?;
    if cfg.trim().is_empty() {
        println!("{}", if undo { "The BMW online fix is not on this head unit: nothing to undo." }
            else { "The SSH unlock file is not active on this head unit: this fix is not needed. Nothing was changed." });
        return Ok(false);
    }
    if !unlock_entry(&cfg) {
        return Err(format!("{ONLINE}: {from} is not the unlock file's own entry. Nothing was changed."));
    }
    if !undo && on_stick {
        return Err(format!("{ONLINE}: SSH answers only on port 31, and this fix closes port 31. Nothing was changed."));
    }
    if undo && !has(SRM)?.trim().is_empty() {
        return Err(format!("{ONLINE}: the unlock file is active already. Nothing was changed."));
    }
    nbt.run(&format!("mv {from} {to}"), b"", true)?;
    if has(to)? != cfg || !has(from)?.is_empty() {
        return Err(format!("{ONLINE}: the head unit did not take the change. Click the button again."));
    }
    println!("{}", if undo { "BMW online fix undone: the unlock file starts again with the head unit (SSH also on port 31)." }
        else { "BMW online fix done: the unlock file no longer starts with the head unit. From now on SSH answers on port 22 only." });
    Ok(true)
}

/// true: stored, false: was already 1
fn steps(c: &mut Console) -> R<bool> {
    let nothing = |e: String| format!("{e}. Nothing was written.");
    // the guide runs sysetshell from a full login on the Intel board. The stick's SSH has a bare environment
    // (PATH=/usr/bin:/bin:/usr/sbin:/sbin): on a real F10 NBT (12-17) sysetshell is /opt/sys/bin/sysetshell, not in
    // that PATH, and QNX's sh says "cannot execute - No such file or directory" for a program it cannot find. By its
    // full path, with the unit's library folders (its /etc/profile), it starts. So: full path first, then by name.
    let mut started = false;
    for (how, line) in [("", "/opt/sys/bin/sysetshell"),
        ("with the head unit's library folders", "LD_LIBRARY_PATH=/boot/lib:/lib:/usr/lib:/opt/sys/lib /opt/sys/bin/sysetshell"),
        ("by name", "sysetshell"),
        // in a sub-shell: the profile's prompt and settings end with it, this shell stays as it was
        ("with the head unit's login settings", "(. /etc/profile 2>/dev/null; exec sysetshell)"),
        ("on the Intel board", "on -f hu-intel /opt/sys/bin/sysetshell")] {
        if !how.is_empty() {
            println!("    (trying {how})");
        }
        match c.send(line) {
            // started only when its own prompt answers: back at "# " means it did not start, whatever it printed
            Ok(out) if shell_prompt_at_end(&out) => println!("    (\"{line}\" did not start: the plain shell answered)"),
            Ok(_) => { started = true; break; }
            // starting it writes nothing: whatever the answer, the next way is tried
            Err(e) => println!("    ({e})"),
        }
    }
    if !started {
        // read-only: where sysetshell is and what this shell sees, so the Details show the way to reach it
        println!("    (where is sysetshell? read-only)");
        let _ = c.send("uname -n; echo PATH=$PATH; echo LD_LIBRARY_PATH=$LD_LIBRARY_PATH; for d in /bin /usr/bin /sbin /usr/sbin /proc/boot /opt/sys/bin /opt/sys/sbin /usr/local/bin; do ls -lL $d/syset* 2>/dev/null; done; ls /net");
        return Err(nothing(format!("{NOT_STARTED} (the answers are in Details)")));
    }
    c.send("connect").map_err(nothing)?;
    c.send("login Diagnose").map_err(nothing)?;
    // the read-back of the serial guide; a unit that does not show it gets the Bimmerfest steps as they are
    let before = c.send("getk SYS_DEBUG").ok().and_then(|o| parse_value(&o));
    if before.is_some_and(|v| v & 1 == 1) {
        return Ok(false);
    }
    c.send("setk SYS_DEBUG=0x01").map_err(|e| format!("{e}. NOT stored: the head unit keeps its setting."))?;
    let after = c.send("getk SYS_DEBUG").ok().and_then(|o| parse_value(&o));
    if before.is_some() && after != Some(1) {
        return Err(format!("The head unit reads {after:?} after the write, not 1. NOT stored: it keeps its setting."));
    }
    c.send("store").map_err(|e| format!("{e}. Maybe not stored: click Make SSH permanent again."))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unlock_entry_is_the_built_in_files_own() {
        let at = BUILT_IN.windows(12).position(|w| w == b"<SRM-config>").unwrap();
        let cfg = String::from_utf8_lossy(&BUILT_IN[at..at + 267]).into_owned();
        assert!(unlock_entry(&cfg));
        assert!(!unlock_entry(""));
        assert!(!unlock_entry(&cfg.replace("/../var/opt/sys/libsrm", "libother")));
    }

    #[test]
    fn answers_read() {
        assert_eq!(parse_value("getk SYS_DEBUG\nSYS_DEBUG = 0x00000001\nsyset:> "), Some(1));
        assert_eq!(parse_value("getk SYS_DEBUG\n0\n"), Some(0));
        assert_eq!(parse_value("getk SYS_DEBUG\nno such key\n"), None);
        let f10 = "getk SYS_DEBUG\n NAME: SYS_DEBUG\n TYPE: bool\n   ID: 0xf0004109\nMODIF: MODIFIER_SYSCTRL\nRGHTS: READ|WRITE\n SIZE: 0x1\nVALUE: 0x00\nsyset:Diagnose> ";
        assert_eq!(parse_value(f10), Some(0));
        assert_eq!(parse_value(&f10.replace("VALUE: 0x00", "VALUE: 0x01")), Some(1));
        assert!(prompt_at_end("connected\nsyset:> "));
        assert!(!prompt_at_end("connecting..."));
        assert!(prompt_at_end("# "));
        assert!(prompt_at_end("sysetshell: cannot execute - No such file or directory\n# "));
        // a real F10 NBT (12-17): the echo came in pieces, the first ending in '$'; that is not a prompt
        assert!(!prompt_at_end("LD_LIBRARY_PATH=/opt/sys/lib:/lib:/usr/lib:/proc/boot:$"));
        assert!(shell_prompt_at_end("sysetshell\nsysetshell: cannot execute - No such file or directory\n# "));
        assert!(!shell_prompt_at_end("connected\nsyset:> "));
        // the unit's /etc/profile prompt is a shell prompt too, even though it is long
        assert!(prompt_at_end("sysetshell: cannot execute - No such file or directory\nhu-intel:/dev/shmem> "));
        assert!(shell_prompt_at_end("x\nhu-intel:/dev/shmem> "));
        assert!(!prompt_at_end(". /etc/profile 2>"));
        assert!(!prompt_at_end("for d in /bin /usr/bin; do ls -lL $d/syset* 2>"));
        assert_eq!(quiet_for("connect"), Duration::from_secs(6));
        assert_eq!(quiet_for("/opt/sys/bin/sysetshell"), Duration::from_secs(6));
        assert_eq!(quiet_for("login Diagnose"), Duration::from_secs(2));
        assert_eq!(answer_part("sysetshell\nsysetshell: cannot execute\n# ", "sysetshell"), "\nsysetshell: cannot execute\n# ");
        assert_eq!(answer_part("login Diagnose\nlogin denied\n", "login Diagnose"), "\nlogin denied\n");
        let mut tar = vec![0u8; 1024];
        tar[257..262].copy_from_slice(b"ustar");
        assert!(looks_like_unlock(&tar));
        assert!(!looks_like_unlock(b"MZ not a tar"));
    }

    #[cfg(not(windows))]
    #[test]
    fn volumes_and_partitions_from_diskutil_list() {
        let part = |id: &str, content: &str, mount: &str| format!("<dict><key>Content</key><string>{content}</string><key>DeviceIdentifier</key><string>{id}</string>{}</dict>",
            if mount.is_empty() { String::new() } else { format!("<key>MountPoint</key><string>{mount}</string>") });
        let disk = |parts: &[String]| format!("<plist><dict><key>AllDisksAndPartitions</key><array><dict><key>Content</key><string>FDisk_partition_scheme</string>\
            <key>DeviceIdentifier</key><string>disk4</string><key>Partitions</key><array>{}</array><key>Size</key><integer>1</integer></dict></array></dict></plist>", parts.concat());
        let one = disk(&[part("disk4s1", "EFI", ""), part("disk4s2", "DOS_FAT_32", "/Volumes/A &amp; B")]);
        assert_eq!(super::mounted_volumes(&one), vec!["/Volumes/A & B"]);
        assert_eq!(super::data_partitions(&one, "disk4"), 1);
        // a partition macOS cannot show counts too: it would be erased as well
        let two = disk(&[part("disk4s1", "DOS_FAT_32", "/Volumes/A"), part("disk4s2", "Linux", "")]);
        assert_eq!(super::mounted_volumes(&two).len(), 1);
        assert_eq!(super::data_partitions(&two, "disk4"), 2);
        assert!(super::mounted_volumes("").is_empty());
    }

    #[cfg(not(windows))]
    #[test]
    fn only_removable_media_is_a_stick() {
        let info = |fs: &str, removable: bool, internal: bool| format!("<dict><key>FilesystemName</key><string>{fs}</string><key>Internal</key>\n\t<{internal}/>\
            <key>MountPoint</key><string>/Volumes/X</string><key>RemovableMedia</key>\n\t<{removable}/><key>RemovableMediaOrExternalDevice</key><true/></dict>");
        let stick = |fs: &str| Some(("/Volumes/X".to_string(), fs.to_string()));
        assert_eq!(super::stick_volume(&info("MS-DOS FAT32", true, false)), stick("FAT32"));
        assert_eq!(super::stick_volume(&info("MS-DOS FAT16", true, false)), stick("MS-DOS FAT16"));
        assert_eq!(super::stick_volume(&info("ExFAT", true, false)), stick("ExFAT"));
        assert_eq!(super::stick_volume(&info("ExFAT", false, false)), None); // an external hard disk or SSD
        assert_eq!(super::stick_volume(&info("APFS", true, true)), None);
        assert_eq!(super::stick_volume(""), None);
    }

    /// Real formatting, on disk images only: cargo test formats_disk_images -- --ignored
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn formats_disk_images() {
        struct Image(std::path::PathBuf, String);
        impl Drop for Image {
            fn drop(&mut self) {
                let _ = std::process::Command::new("hdiutil").args(["detach", "-quiet", &self.1]).status();
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let run = |cmd: &str, args: &[&str]| {
            let o = std::process::Command::new(cmd).args(args).output().unwrap();
            assert!(o.status.success(), "{cmd} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).into_owned()
        };
        let image = |name: &str, size: &str| {
            let path = std::env::temp_dir().join(format!("nbt-{name}-{}.sparseimage", std::process::id()));
            let p = path.to_str().unwrap();
            run("hdiutil", &["create", "-quiet", "-type", "SPARSE", "-size", size, "-layout", "NONE", p]);
            let out = run("hdiutil", &["attach", "-nomount", p]);
            let dev = out.split_whitespace().next().unwrap().trim_start_matches("/dev/").to_string();
            let i = Image(path, dev);
            assert!(run("diskutil", &["info", &i.1]).contains("Disk Image"), "not a disk image: {}", i.1);
            i
        };
        let mount = |i: &Image| super::mounted_volumes(&super::diskutil(&["list", "-plist", &i.1])).remove(0);

        let small = image("small", "300m");
        run("diskutil", &["eraseDisk", "ExFAT", "NBTT1", "GPT", &small.1]);
        let old = mount(&small);
        std::fs::write(format!("{old}/photo.jpg"), b"x").unwrap();
        let new = super::format_fat32(&old).unwrap();
        assert_ne!(old, new);
        assert_eq!(super::stick_volume(&super::diskutil(&["info", "-plist", &new])), Some((new.clone(), "FAT32".into())));
        assert!(super::diskutil(&["list", "-plist", &small.1]).contains("FDisk_partition_scheme"));
        assert!(super::stick_files(&new).unwrap().is_empty());
        std::fs::write(format!("{new}/{}", super::STICK_NAME), b"x").unwrap();
        super::no_mac_double(&std::path::Path::new(&new).join(super::STICK_NAME));
        assert_eq!(super::stick_files(&new).unwrap(), vec![super::STICK_NAME]);
        assert!(super::format_fat32(&old).unwrap_err().contains("Nothing was erased")); // the old folder is gone

        let big = image("big", "40g");
        run("diskutil", &["eraseDisk", "ExFAT", "NBTT2", "MBR", &big.1]);
        let root = mount(&big);
        std::fs::write(format!("{root}/keep"), b"x").unwrap();
        assert!(super::format_fat32(&root).unwrap_err().contains("bigger than 32 GB"));
        assert!(std::path::Path::new(&root).join("keep").exists());

        let two = image("two", "600m");
        run("diskutil", &["partitionDisk", &two.1, "MBR", "ExFAT", "NBTT3", "50%", "ExFAT", "NBTT4", "R"]);
        let root = mount(&two);
        std::fs::write(format!("{root}/keep"), b"x").unwrap();
        assert!(super::format_fat32(&root).unwrap_err().contains("more than one partition"));
        assert!(std::path::Path::new(&root).join("keep").exists());

        assert!(super::format_fat32("/").unwrap_err().contains("Nothing was erased"));
    }

    #[cfg(not(windows))]
    #[test]
    fn plist_string_basic() {
        let xml = r#"<dict><key>Name</key><string>hello</string></dict>"#;
        assert_eq!(super::plist_string(xml, "Name"), "hello");
        assert_eq!(super::plist_string(xml, "Missing"), "");
    }

    #[cfg(not(windows))]
    #[test]
    fn plist_integer_basic() {
        let xml = r#"<dict><key>TotalSize</key><integer>16000000000</integer></dict>"#;
        assert_eq!(super::plist_integer(xml, "TotalSize"), Some(16_000_000_000u64));
        assert_eq!(super::plist_integer(xml, "Missing"), None);
    }
}
