//! Opening SSH on an original NBT (iDrive 4) the public way (Bimmerfest "Enable SSH", tested by its author on NBT ID4,
//! I-level F025-17-03-510; same sysetshell lines as upstream docs/SSH-ACCESS-SERIAL.md):
//! 1. ssh-stick: the user's own unlock file (HU Tool > Patching > NBT-SSH > Generate; this app neither contains nor
//!    makes it) goes alone onto an empty FAT32 USB stick as UPD12345.bin, read back.
//! 2. In the car: stick in, iDrive > Settings > Software update > Update software. It ends with an error (normal);
//!    SSH then answers on port 31 (root, the public NBT password), which the app finds by itself.
//! 3. ssh-open, on port 31: sysetshell, connect, login Diagnose, getk / setk SYS_DEBUG=0x01 / getk, store. After the
//!    car has slept, SSH answers on port 22 without the stick. Nothing is stored unless every answer was clean and
//!    the value read back (when the unit shows one) is 1.
use crate::{Nbt, Opts, R, LINK};
use russh::ChannelMsg;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// the name the guide gives the file on the stick (any five digits)
const STICK_NAME: &str = "UPD12345.bin";

/// sha256 of the HU Tool NBT-SSH file seen so far (a tar that adds a start-up plugin: firewall off, sshd on port 31)
const KNOWN_NBT_SSH: &str = "7cb83e5524aa8921fa698e1cd21b4bac23c3110324196171866dfa1f6799d711";

/// words in an answer that mean the line did not work
const BAD: [&str; 10] = ["not found", "error", "denied", "invalid", "unknown", "fail", "incorrect", "no such", "not allowed", "refused"];

// ------------------------------------------------------------------------------------------------- the USB stick

/// the removable drives of this laptop: root ("E:\") and file system ("FAT32")
fn removable_drives() -> Vec<(String, String)> {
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
    Vec::new()
}

/// format a removable drive as FAT32 (erases it). Only ever called on a drive `removable_drives()` returned,
/// so it can never touch a laptop disk. shortcut: Windows Format-Volume refuses FAT32 over 32 GB; a bigger stick
/// falls back to the "format it yourself" message. Upgrade to diskpart only if users ask for huge sticks.
#[cfg(windows)]
fn format_fat32(root: &str) -> R<()> {
    if let Some(dir) = crate::test_hook("NBT_TEST_STICK") {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(e.path()); // tests run on a folder: empty it to stand in for a format
        }
        return Ok(());
    }
    let letter = root.chars().next().ok_or("bad drive")?;
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            &format!("Format-Volume -DriveLetter {letter} -FileSystem FAT32 -NewFileSystemLabel NBTSSH -Force -Confirm:$false -ErrorAction Stop")])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| format!("Could not format {root}: {e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        let over32 = msg.contains("size") || msg.contains("32");
        return Err(format!(
            "Could not format {root} as FAT32{}. Format it yourself (right-click the drive > Format > FAT32), then click Prepare USB stick again.",
            if over32 { " (Windows formats FAT32 only up to 32 GB: use a smaller stick)" } else { "" }));
    }
    Ok(())
}
#[cfg(not(windows))]
fn format_fat32(_root: &str) -> R<()> {
    Ok(())
}

/// the unlock file, whatever its name: the known NBT-SSH file first (by content), else the newest .bin named like one
/// (ssh / upd), in Downloads, Desktop, the OneDrive Desktop and Downloads, or the app's folder
pub(crate) fn find_unlock_file(exe_dir: &Path) -> Option<PathBuf> {
    let home = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let dirs = match crate::test_hook("NBT_DOWNLOADS") {
        Some(d) => vec![PathBuf::from(d), exe_dir.to_path_buf()],
        None => vec![home.join("Downloads"), home.join("Desktop"), home.join("OneDrive").join("Desktop"), home.join("OneDrive").join("Downloads"), exe_dir.to_path_buf()],
    };
    let bins: Vec<_> = dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".bin") && e.metadata().is_ok_and(|m| m.is_file() && m.len() <= 1 << 20))
        .collect();
    let newest = |v: Vec<&std::fs::DirEntry>| v.into_iter().max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok()).map(|e| e.path());
    // the known file under any name (234.bin, upd00234.bin...): read only small .bin files, never run
    newest(bins.iter().filter(|e| std::fs::read(e.path()).is_ok_and(|d| crate::sha256_hex(&d) == KNOWN_NBT_SSH)).collect())
        .or_else(|| newest(bins.iter().filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            (n.contains("ssh") || n.starts_with("upd")) && std::fs::read(e.path()).is_ok_and(|d| looks_like_unlock(&d))
        }).collect()))
}

/// a software-update file is a tar archive ("ustar" at byte 257); anything else is not the unlock file
fn looks_like_unlock(data: &[u8]) -> bool {
    data.len() >= 512 && data.len() <= 1 << 20 && data.get(257..262) == Some(b"ustar")
}

pub(crate) fn stick(o: &Opts) -> R<()> {
    let file = o.file.clone().or_else(|| find_unlock_file(&o.exe_dir)).ok_or(
        "No unlock file. Make it with HU Tool (Patching > NBT-SSH > Generate) and put the .bin in Downloads, \
         or drop it on this window. This app does not include or make it.",
    )?;
    let data = std::fs::read(&file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    if !looks_like_unlock(&data) {
        return Err(format!("{} is not an NBT software-update file (HU Tool > Patching > NBT-SSH > Generate makes one). Nothing was copied.", file.display()));
    }
    let sha = crate::sha256_hex(&data);
    println!("Unlock file {} ({} bytes, sha256 {sha})", file.display(), data.len());
    if sha == KNOWN_NBT_SSH {
        println!("Known NBT-SSH unlock file: it opens SSH on port 31.");
    } else if !data.windows(4).any(|w| w == b"sshd") {
        println!("Note: this file does not mention sshd. If SSH does not open on port 31 after the update step, make it again with HU Tool (Patching > NBT-SSH > Generate).");
    }
    let drives = removable_drives();
    let (root, fs) = match &o.drive {
        Some(d) => {
            let want = d.trim_end_matches(['\\', '/']).to_uppercase();
            drives.iter().find(|(r, _)| r.trim_end_matches(['\\', '/']).to_uppercase() == want).cloned()
                .ok_or(format!("{d} is not a USB stick on this laptop"))?
        }
        None => match &drives[..] {
            [one] => one.clone(),
            [] => return Err("No USB stick in this laptop. Put in an empty USB stick formatted FAT32, then try again.".into()),
            many => {
                let fat: Vec<_> = many.iter().filter(|(_, f)| f.eq_ignore_ascii_case("FAT32")).collect();
                match &fat[..] {
                    [one] => (*one).clone(),
                    _ => return Err(format!("More than one USB stick ({}): leave only the one for the car in.", many.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
        },
    };
    // with --format the app makes the stick ready itself (erases it, FAT32); the GUI gets a second click first.
    // the drive is one removable_drives() returned (DRIVE_REMOVABLE), never a laptop disk.
    let empty = |root: &str| -> R<Vec<String>> {
        Ok(std::fs::read_dir(root)
            .map_err(|e| format!("Cannot open the stick {root}: {e}"))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.eq_ignore_ascii_case("System Volume Information"))
            .collect())
    };
    if o.format && (!fs.eq_ignore_ascii_case("FAT32") || !empty(&root)?.is_empty()) {
        println!("Formatting the stick {root} as FAT32 (this erases it)...");
        format_fat32(&root)?;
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

/// the answer without the echoed line (a terminal repeats what it was sent)
fn answer_part<'a>(out: &'a str, cmd: &str) -> &'a str {
    out.rfind(cmd).map(|i| &out[i + cmd.len()..]).unwrap_or(out)
}

/// the value in the answer to "getk SYS_DEBUG": the first number after the echo (0x01, 1, 0x00000001)
fn parse_value(out: &str) -> Option<u32> {
    answer_part(out, "getk SYS_DEBUG").split(|c: char| !c.is_ascii_alphanumeric()).find_map(|t| match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => t.parse().ok(),
    })
}

/// the answer ends in a prompt ("syset:> ", "# ", "$ ")
fn prompt_at_end(s: &str) -> bool {
    s.trim_end_matches(' ').ends_with(['>', '#', '$'])
}

impl<'a> Console<'a> {
    fn open(nbt: &'a Nbt) -> R<Self> {
        let ch = nbt.rt.block_on(async {
            let link = |what: &str, e: russh::Error| format!("{LINK} ({what}: {e})");
            let ch = nbt.h.channel_open_session().await.map_err(|e| link("open", e))?;
            ch.request_pty(false, "dumb", 120, 40, 0, 0, &[]).await.map_err(|e| link("terminal", e))?;
            ch.exec(true, "PATH=/bin:/usr/bin:/sbin:/usr/sbin:/proc/boot:$PATH; export PATH; sh").await.map_err(|e| link("exec", e))?;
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
        let out = self.read(Duration::from_secs(2), Duration::from_secs(if line == "store" { 60 } else { 30 }))?;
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

/// true: stored, false: was already 1
fn steps(c: &mut Console) -> R<bool> {
    let nothing = |e: String| format!("{e}. Nothing was written.");
    // the guide runs sysetshell where the stick's SSH lands; the serial guide reaches it on the Intel board
    if let Err(e) = c.send("sysetshell") {
        if !e.contains("not found") {
            return Err(nothing(e));
        }
        println!("    (not on this board: trying the Intel board)");
        c.send("on -f hu-intel sysetshell").map_err(nothing)?;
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
    fn answers_read() {
        assert_eq!(parse_value("getk SYS_DEBUG\nSYS_DEBUG = 0x00000001\nsyset:> "), Some(1));
        assert_eq!(parse_value("getk SYS_DEBUG\n0\n"), Some(0));
        assert_eq!(parse_value("getk SYS_DEBUG\nno such key\n"), None);
        assert!(prompt_at_end("connected\nsyset:> "));
        assert!(!prompt_at_end("connecting..."));
        assert_eq!(answer_part("login Diagnose\nlogin denied\n", "login Diagnose"), "\nlogin denied\n");
        let mut tar = vec![0u8; 1024];
        tar[257..262].copy_from_slice(b"ustar");
        assert!(looks_like_unlock(&tar));
        assert!(!looks_like_unlock(b"MZ not a tar"));
    }
}
