//! Make SD card: the Radxa's system onto the SD card in this laptop, without another program.
//!   radxa-make  (the window, no special rights): finds the one card, gets and checks the image, starts sd-write as
//!               administrator (Windows asks), then puts the home Wi-Fi on the card like radxa-sd
//!   sd-write    (as administrator): looks at the card again, writes the image, reads every byte back
//! It erases a whole disk, so only a removable USB / SD disk counts as a card, never one Windows or this app runs from,
//! and only when there is exactly one.
use crate::{system_cmd, test_hook, Opts, R};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FILE: &str = "radxa-zero3_bookworm_kde_b1.output_512.img.xz";
const SHA256: &str = "47b70ec81377f618505951fc9b4c40784e983c7fdff9706fdf79c13b6cd20730"; // as GitHub lists it for the release
const XZ_BYTES: u64 = 1_454_086_428;
const BYTES: u64 = 8_074_665_984; // unpacked, in whole 4096-byte blocks
const LARGEST: u64 = 600_000_000_000; // a "card" bigger than this is more likely somebody's backup disk
const CHUNK: usize = 4 << 20;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    disk: u32,
    name: String,
    bytes: u64,
}

impl Card {
    fn text(&self) -> String {
        format!("{} ({:.0} GB)", self.name, self.bytes as f64 / 1e9)
    }
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn sizes() -> (String, u64, u64) {
    let n = |k: &str, d: u64| test_hook(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    (test_hook("NBT_TEST_SD_SHA256").unwrap_or_else(|| SHA256.into()), n("NBT_TEST_SD_XZ", XZ_BYTES), n("NBT_TEST_SD_BYTES", BYTES))
}

/// may this disk be erased as a card? Everything must fit; anything unknown is a no.
fn is_card(removable: bool, bus: u32, bytes: u64, runs_from_it: bool, need: u64) -> bool {
    const USB: u32 = 7;
    const SD: u32 = 12;
    const MMC: u32 = 13;
    removable && matches!(bus, USB | SD | MMC) && !runs_from_it && bytes >= need && bytes <= LARGEST
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    #[link(name = "kernel32")]
    extern "system" {
        fn DeviceIoControl(h: *mut core::ffi::c_void, code: u32, i: *const u8, il: u32, o: *mut u8, ol: u32, got: *mut u32, ov: *mut core::ffi::c_void) -> i32;
    }
    fn ioctl(f: &File, code: u32, input: &[u8], out: &mut [u8]) -> Option<usize> {
        let mut got = 0u32;
        let ok = unsafe { DeviceIoControl(f.as_raw_handle() as _, code, input.as_ptr(), input.len() as u32, out.as_mut_ptr(), out.len() as u32, &mut got, std::ptr::null_mut()) };
        (ok != 0).then_some(got as usize)
    }
    fn u32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }
    /// only looks: no right to read or write
    fn look(path: &str) -> Option<File> {
        std::fs::OpenOptions::new().access_mode(0).share_mode(3).open(path).ok()
    }
    /// the disk a drive letter is on
    fn disk_of(letter: char) -> Option<u32> {
        let mut b = [0u8; 12];
        ioctl(&look(&format!(r"\\.\{letter}:"))?, 0x2D1080, &[], &mut b)?; // IOCTL_STORAGE_GET_DEVICE_NUMBER
        Some(u32_at(&b, 4))
    }
    fn letters() -> impl Iterator<Item = char> {
        'A'..='Z'
    }

    pub fn cards(need: u64) -> Vec<Card> {
        let letter = |p: Option<String>| p.and_then(|p| p.chars().next()).filter(char::is_ascii_alphabetic);
        let windows = letter(std::env::var("SystemRoot").ok());
        let app = letter(std::env::current_exe().ok().map(|p| p.display().to_string()));
        // which disk Windows runs from must be known, else nothing here is safe to erase
        let Some(system) = windows.and_then(disk_of) else { return vec![] };
        let mine = app.and_then(disk_of);
        (0..64).filter_map(|disk| {
            let f = look(&format!(r"\\.\PhysicalDrive{disk}"))?;
            let mut d = [0u8; 1024];
            let got = ioctl(&f, 0x2D1400, &[0; 12], &mut d)?; // IOCTL_STORAGE_QUERY_PROPERTY: STORAGE_DEVICE_DESCRIPTOR
            let mut g = [0u8; 256];
            ioctl(&f, 0x700A0, &[], &mut g)?; // IOCTL_DISK_GET_DRIVE_GEOMETRY_EX; an empty reader fails here
            let bytes = u64::from_le_bytes(g[24..32].try_into().unwrap());
            if got < 32 || !is_card(d[10] != 0, u32_at(&d, 28), bytes, disk == system || Some(disk) == mine, need) {
                return None;
            }
            let part = |at: usize| {
                let o = u32_at(&d, at) as usize;
                if o == 0 || o >= got { return String::new() }
                String::from_utf8_lossy(d[o..got].split(|&b| b == 0).next().unwrap_or(&[])).trim().to_string()
            };
            let name = format!("{} {}", part(12), part(16)).trim().to_string();
            Some(Card { disk, name: if name.is_empty() { "SD card".into() } else { name }, bytes })
        }).collect()
    }

    /// the card, open to write: its drive letters closed for everyone else first (kept so while the second value lives)
    pub fn open(card: &Card) -> R<(File, Vec<File>)> {
        let mut held = Vec::new();
        for l in letters().filter(|&l| disk_of(l) == Some(card.disk)) {
            let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).open(format!(r"\\.\{l}:")).map_err(|e| format!("SD card: cannot open {l}: ({e})."))?;
            let locked = (0..20).any(|i| {
                if i > 0 { std::thread::sleep(Duration::from_millis(500)) }
                ioctl(&f, 0x90018, &[], &mut []).is_some() // FSCTL_LOCK_VOLUME
            });
            if !locked {
                return Err(format!("SD card: another program uses drive {l}:. Close its Explorer window, then click again. Nothing was erased."));
            }
            let _ = ioctl(&f, 0x90020, &[], &mut []); // FSCTL_DISMOUNT_VOLUME
            held.push(f);
        }
        // straight to the card, nothing kept back in memory: FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH
        let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).custom_flags(0xA000_0000)
            .open(format!(r"\\.\PhysicalDrive{}", card.disk)).map_err(|e| format!("SD card: Windows did not open it for writing ({e}). Is its little lock switch on? Nothing was erased."))?;
        let _ = ioctl(&f, 0x7C100, &[], &mut []); // IOCTL_DISK_DELETE_DRIVE_LAYOUT: its old partitions no longer guard their places
        Ok((f, held))
    }

    /// Windows looks at the new partitions, so the card's Wi-Fi drive comes up
    pub fn seen_again(f: &File) {
        let _ = ioctl(f, 0x70140, &[], &mut []); // IOCTL_DISK_UPDATE_PROPERTIES
    }
}

fn cards(need: u64) -> Vec<Card> {
    if let Some(p) = test_hook("NBT_TEST_SD_FILE") {
        return p.split(';').enumerate().map(|(i, p)| Card { disk: i as u32, name: p.into(), bytes: need }).collect(); // tests: a file is the card
    }
    #[cfg(windows)]
    return win::cards(need);
    #[cfg(not(windows))]
    vec![]
}

/// the one card in this laptop; the window shows its name before the erasing click
pub(crate) fn the_card() -> R<Card> {
    let all = cards(sizes().2);
    match all.as_slice() {
        [c] => Ok(c.clone()),
        [] => Err("SD card: none found. Put the card (16 GB or more) into this laptop with a card reader, then click again. Nothing was erased.".into()),
        _ => Err(format!("SD card: more than one card or USB stick is in ({}). Leave only the Radxa's card in, then click again. Nothing was erased.",
            all.iter().map(Card::text).collect::<Vec<_>>().join(", "))),
    }
}

pub(crate) fn card_name() -> R<String> {
    the_card().map(|c| c.text())
}

/// a buffer at an address the card can take directly (whole 4096-byte blocks)
struct Block(Vec<u8>, usize);
impl Block {
    fn new() -> Self {
        let v = vec![0u8; CHUNK + 4096];
        let at = v.as_ptr().align_offset(4096);
        Block(v, at)
    }
    fn all(&mut self) -> &mut [u8] {
        &mut self.0[self.1..self.1 + CHUNK]
    }
}

/// fill the buffer as far as there is something; what is left of the last 4096-byte block becomes zeros
fn fill(from: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match from.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    let whole = n.next_multiple_of(4096).min(buf.len());
    buf[n..whole].fill(0);
    Ok(whole)
}

/// The unpacked image onto the card, then every byte read back. The first piece (the partition table) goes last: a card
/// pulled out half way is an empty card, not one that looks finished.
fn write_card<C: Read + Write + Seek>(image: &mut impl Read, card: &mut C, total: u64, mut say: impl FnMut(&str, u64)) -> R<()> {
    let bad = |e: std::io::Error| format!("SD card: writing stopped ({e}). Card out and in again and click again; the same again: use another card.");
    let (mut buf, mut first) = (Block::new(), Block::new());
    let n0 = fill(image, first.all()).map_err(|e| format!("Payload damaged: the Radxa system does not unpack ({e})"))?;
    let mut sum = Sha256::new();
    sum.update(&first.all()[..n0]);
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.write_all(&buf.all()[..n0]).map_err(bad)?; // zeros
    let mut done = n0 as u64;
    loop {
        let n = fill(image, buf.all()).map_err(|e| format!("Payload damaged: the Radxa system does not unpack ({e})"))?;
        if n == 0 {
            break;
        }
        if done + n as u64 > total {
            return Err("Payload damaged: the Radxa system is bigger than it should be".into());
        }
        sum.update(&buf.all()[..n]);
        card.write_all(&buf.all()[..n]).map_err(bad)?;
        done += n as u64;
        say("Writing", done);
    }
    if done != total {
        return Err("Payload damaged: the Radxa system is shorter than it should be".into());
    }
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.write_all(&first.all()[..n0]).map_err(bad)?;
    card.flush().map_err(bad)?;
    let want = sum.finalize();
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    let (mut back, mut left) = (Sha256::new(), total);
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        card.read_exact(&mut buf.all()[..n]).map_err(bad)?;
        back.update(&buf.all()[..n]);
        left -= n as u64;
        say("Checking", total - left);
    }
    if back.finalize() != want {
        return Err("SD card: it does not hold what was written to it (worn out or fake). Use another card.".into());
    }
    Ok(())
}

/// passes bytes on and adds them up
struct Summed<R>(R, Sha256);
impl<R: Read> Read for Summed<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
}

fn file_sum(p: &Path) -> Option<String> {
    let mut s = Summed(File::open(p).ok()?, Sha256::new());
    std::io::copy(&mut s, &mut std::io::sink()).ok()?;
    Some(hex(&s.1.finalize()))
}

/// sd-write <disk> <bytes> <image> <notes file>: the part Windows asks for. Its words go to the notes file.
pub(crate) fn elevated(args: &[String]) -> i32 {
    let [disk, bytes, image, notes] = args else { return 2 };
    let Ok(mut out) = std::fs::OpenOptions::new().append(true).open(notes) else { return 2 };
    let r = (|| {
        let (sha, _, total) = sizes();
        // looked at again here: the card may have been changed while Windows asked
        let card = the_card()?;
        if card.disk.to_string() != *disk || card.bytes.to_string() != *bytes {
            return Err("SD card: another card is in than before. Click again. Nothing was erased.".to_string());
        }
        let xz = File::open(image).map_err(|e| format!("cannot read {image}: {e}"))?;
        let mut packed = Summed(std::io::BufReader::with_capacity(1 << 20, xz), Sha256::new());
        let mut last = String::new();
        let say = |what: &str, done: u64| {
            let l = format!("  card {what} {}%", done * 100 / total);
            if l != last {
                let _ = writeln!(out, "{l}");
                last = l;
            }
        };
        let test = test_hook("NBT_TEST_SD_FILE").is_some();
        #[cfg(windows)]
        let (mut f, held) = if test { (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]) } else { win::open(&card)? };
        #[cfg(not(windows))]
        let (mut f, held): (File, Vec<File>) = (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]);
        write_card(&mut lzma_rust2::XzReader::new(&mut packed, false), &mut f, total, say)?;
        std::io::copy(&mut packed, &mut std::io::sink()).map_err(|e| format!("cannot read {image}: {e}"))?;
        if hex(&packed.1.finalize()) != sha {
            return Err("Payload damaged: the Radxa system changed while it was written".into());
        }
        drop(held);
        #[cfg(windows)]
        if !test {
            win::seen_again(&f);
        }
        Ok(())
    })();
    match r {
        Ok(()) => 0,
        Err(e) => {
            let _ = std::fs::OpenOptions::new().append(true).open(notes).and_then(|mut f| writeln!(f, "FAILED {e}"));
            1
        }
    }
}

/// the image: one on this PC that is the release's, else downloaded (goes on where it stopped)
fn image(exe_dir: &Path) -> R<PathBuf> {
    let (sha, size, _) = sizes();
    let downloads = test_hook("NBT_DOWNLOADS").map(PathBuf::from).or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Downloads")));
    for d in [exe_dir.to_path_buf(), exe_dir.join("packages")].into_iter().chain(downloads) {
        let p = d.join(FILE);
        if p.metadata().is_ok_and(|m| m.len() == size) && file_sum(&p).as_deref() == Some(&sha) {
            println!("Radxa system: on this laptop already, checked.");
            return Ok(p);
        }
    }
    let (dest, part) = (exe_dir.join(FILE), exe_dir.join(format!("{FILE}.part")));
    println!("Downloading the Radxa system (1.4 GB) from Radxa's GitHub release. This is needed once.");
    let from = test_hook("NBT_SD_URL").unwrap_or_else(|| crate::radxa::IMAGE.into());
    let mut curl = system_cmd(r"System32\curl.exe").args(["-fsSL", "--retry", "5", "--connect-timeout", "20", "-C", "-", "-o"]).arg(&part).arg(&from)
        .stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("Payload missing: the Radxa system could not be downloaded ({e})"))?;
    let mut last = 101;
    let ok = loop {
        if let Ok(Some(s)) = curl.try_wait() {
            break s.success();
        }
        let now = part.metadata().map(|m| m.len()).unwrap_or(0) * 100 / size;
        if now != last {
            println!("  card Downloading {}%", now.min(100));
            last = now;
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    // a whole file from an earlier try makes curl fail ("nothing left to get"): the sum decides
    if file_sum(&part).as_deref() != Some(&sha) {
        if ok || part.metadata().is_ok_and(|m| m.len() >= size) {
            let _ = std::fs::remove_file(&part);
            return Err("Payload damaged: the downloaded Radxa system is not the official release (sha256 differs). Nothing was erased.".into());
        }
        return Err("Payload missing: the Radxa system could not be downloaded (internet on? 1.4 GB free?). Click again: it goes on where it stopped. Nothing was erased.".into());
    }
    std::fs::rename(&part, &dest).map_err(|e| format!("cannot save {}: {e}", dest.display()))?;
    println!("Downloaded and checked: sha256 {sha}");
    Ok(dest)
}

/// everything up to the card that only needs its Wi-Fi
pub(crate) fn make(o: &Opts) -> R<()> {
    let card = the_card()?;
    if !o.format {
        return Err(format!("SD card: {} would be erased. Add --format to do it. Nothing was erased.", card.text()));
    }
    println!("SD card: {}", card.text());
    let image = image(&o.exe_dir)?;
    if the_card()? != card {
        return Err("SD card: another card is in than before. Click again. Nothing was erased.".into());
    }
    let notes = std::env::temp_dir().join(format!("nbt-sd-{}.txt", std::process::id()));
    std::fs::write(&notes, "").map_err(|e| format!("cannot write {}: {e}", notes.display()))?;
    println!("Writing it to the card. Windows asks to let this app make changes: Yes.");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (disk, bytes) = (card.disk.to_string(), card.bytes.to_string());
    let mut job = if test_hook("NBT_TEST_SD_FILE").is_some() {
        let mut c = std::process::Command::new(&exe);
        c.args(["sd-write", &disk, &bytes]).arg(&image).arg(&notes);
        c
    } else {
        let q = |p: &Path| p.display().to_string().replace('\'', "''"); // a Windows path has no double quote in it
        let ps = format!("$p = Start-Process -FilePath '{}' -ArgumentList 'sd-write {disk} {bytes} \"{}\" \"{}\"' -Verb RunAs -WindowStyle Hidden -PassThru -Wait -ErrorAction Stop; exit $p.ExitCode",
            q(&exe), q(&image), q(&notes));
        let mut c = system_cmd(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        c.args(["-NoProfile", "-Command", &ps]).stderr(std::process::Stdio::null());
        c
    };
    let mut job = job.stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("could not open the card writer: {e}"))?;
    let (mut shown, mut failed, mut started) = (0, None, false);
    let code = loop {
        let end = job.try_wait().ok().flatten();
        let text = std::fs::read_to_string(&notes).unwrap_or_default();
        let whole = text.rfind('\n').map_or(0, |i| i + 1);
        for l in text[shown..whole].lines() {
            started = true;
            match l.strip_prefix("FAILED ") {
                Some(e) => failed = Some(e.to_string()),
                None => println!("{l}"),
            }
        }
        shown = whole;
        if let Some(s) = end {
            break s.code().unwrap_or(1);
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    let _ = std::fs::remove_file(&notes);
    if let Some(e) = failed {
        return Err(e);
    }
    if code != 0 {
        return Err(if started { "SD card: writing stopped before the end. Click again.".into() } else {
            "SD card: Windows asked to let the app make changes and got No. Click again and answer Yes. Nothing was erased.".to_string() });
    }
    println!("Written, and every byte read back: the same.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn only_a_removable_usb_or_sd_disk_is_a_card() {
        let gb = 1_000_000_000;
        assert!(is_card(true, 7, 32 * gb, false, BYTES) && is_card(true, 12, 16 * gb, false, BYTES) && is_card(true, 13, 16 * gb, false, BYTES));
        assert!(!is_card(false, 7, 32 * gb, false, BYTES)); // a USB hard disk
        assert!(!is_card(true, 11, 32 * gb, false, BYTES) && !is_card(true, 17, 32 * gb, false, BYTES)); // SATA, NVMe
        assert!(!is_card(true, 7, 32 * gb, true, BYTES)); // Windows or this app runs from it
        assert!(!is_card(true, 7, 4 * gb, false, BYTES) && !is_card(true, 7, 2000 * gb, false, BYTES)); // too small, a backup disk
    }

    #[test]
    fn writes_whole_blocks_and_checks_them() {
        let data: Vec<u8> = (0..CHUNK * 2 + 4096 * 3 + 512).map(|i| (i % 251) as u8).collect();
        let total = data.len().next_multiple_of(4096) as u64;
        let mut card = Cursor::new(vec![0xAA; total as usize + 4096]);
        write_card(&mut &data[..], &mut card, total, |_, _| {}).unwrap();
        let c = card.into_inner();
        assert!(c[..data.len()] == data[..] && c[data.len()..total as usize].iter().all(|b| *b == 0) && c[total as usize..].iter().all(|b| *b == 0xAA));
        // a short image leaves no partition table: the card does not look finished
        let mut card = Cursor::new(vec![0xAA; total as usize]);
        assert!(write_card(&mut &data[..CHUNK + 4096], &mut card, total, |_, _| {}).unwrap_err().contains("shorter"));
        assert!(card.into_inner()[..CHUNK].iter().all(|b| *b == 0));
        // a card that forgets what it was given
        struct Bad(Cursor<Vec<u8>>);
        impl Read for Bad { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.0.read(b)?; if n > 0 { b[0] ^= 1 } Ok(n) } }
        impl Write for Bad { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.write(b) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
        impl Seek for Bad { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { self.0.seek(p) } }
        assert!(write_card(&mut &data[..], &mut Bad(Cursor::new(vec![0; total as usize])), total, |_, _| {}).unwrap_err().contains("another card"));
    }
}
