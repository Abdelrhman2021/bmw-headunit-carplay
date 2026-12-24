//! Make SD card: the Radxa's system onto the SD card in this laptop, without another program.
//!   radxa-make  (the window, no special rights): finds the one card, gets and checks the image, starts sd-write as
//!               administrator (Windows asks)
//!   sd-write    (as administrator): looks at the card again, writes the image, reads every byte back, then puts the
//!               home Wi-Fi into its first-boot file. Straight into its FAT16 partition: the image marks that one as a
//!               Linux partition, so Windows gives it no drive letter (owner's stick, 12-23)
//!   sd-wifi     (as administrator): only that last step, on a card made before
//!   sd-clear    (as administrator): such a card back to a normal, empty FAT32 stick for the CIC and Open SSH pages
//!   stick-normal Make it normal: any stick or card back to a normal one, whatever is on it (sd-empty as administrator)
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
        fn FindFirstVolumeW(name: *mut u16, len: u32) -> *mut core::ffi::c_void;
        fn FindNextVolumeW(h: *mut core::ffi::c_void, name: *mut u16, len: u32) -> i32;
        fn FindVolumeClose(h: *mut core::ffi::c_void) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn WaitForSingleObject(h: *mut core::ffi::c_void, ms: u32) -> u32;
    }
    /// says when that program has ended. Not allowed to look: taken as still there.
    pub fn ended(pid: u32) -> impl Fn() -> bool {
        let h = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE; kept until this program ends
        let none = h.is_null() && std::io::Error::last_os_error().raw_os_error() == Some(87); // no such program
        move || none || (!h.is_null() && unsafe { WaitForSingleObject(h, 0) } == 0)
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
        disk_at(&format!(r"\\.\{letter}:"))
    }
    fn disk_at(volume: &str) -> Option<u32> {
        let mut b = [0u8; 12];
        ioctl(&look(volume)?, 0x2D1080, &[], &mut b)?; // IOCTL_STORAGE_GET_DEVICE_NUMBER
        (u32_at(&b, 0) == 7).then(|| u32_at(&b, 4)) // FILE_DEVICE_DISK: CD drives are numbered on their own, from 0 too
    }
    /// every volume Windows knows, with a drive letter or without: \\?\Volume{...}
    fn volumes() -> Vec<String> {
        let (mut b, mut v) = ([0u16; 64], Vec::new());
        unsafe {
            let h = FindFirstVolumeW(b.as_mut_ptr(), b.len() as u32);
            if h as isize == -1 {
                return v;
            }
            loop {
                let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
                v.push(String::from_utf16_lossy(&b[..end]).trim_end_matches('\\').to_string());
                if FindNextVolumeW(h, b.as_mut_ptr(), b.len() as u32) == 0 {
                    break;
                }
            }
            FindVolumeClose(h);
        }
        v
    }
    pub fn has_letter(card: &Card) -> bool {
        ('A'..='Z').any(|l| disk_of(l) == Some(card.disk))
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

    /// the card, open to write: its volumes closed for everyone else first (kept so while the second value lives)
    pub fn open(card: &Card, erase: bool) -> R<(File, Vec<File>)> {
        let mut held = Vec::new();
        for v in volumes().into_iter().filter(|v| disk_at(v) == Some(card.disk)) {
            let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).open(&v).map_err(|e| format!("SD card: Windows did not open it ({e}). Take it out, put it in again, then click again. Nothing was erased."))?;
            let locked = (0..20).any(|i| {
                if i > 0 { std::thread::sleep(Duration::from_millis(500)) }
                ioctl(&f, 0x90018, &[], &mut []).is_some() // FSCTL_LOCK_VOLUME
            });
            if !locked {
                return Err("SD card: another program uses it. Close its Explorer window, then click again. Nothing was erased.".into());
            }
            let _ = ioctl(&f, 0x90020, &[], &mut []); // FSCTL_DISMOUNT_VOLUME
            held.push(f);
        }
        // straight to the card, nothing kept back in memory: FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH
        let f = std::fs::OpenOptions::new().read(true).write(true).share_mode(3).custom_flags(0xA000_0000)
            .open(format!(r"\\.\PhysicalDrive{}", card.disk)).map_err(|e| format!("SD card: Windows did not open it for writing ({e}). Is its little lock switch on? Nothing was erased."))?;
        if erase {
            let _ = ioctl(&f, 0x7C100, &[], &mut []); // IOCTL_DISK_DELETE_DRIVE_LAYOUT: its old partitions no longer guard their places
        }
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
    one(cards(sizes().2))
}
/// the one stick or card to make normal: a small one too
fn the_stick() -> R<Card> {
    one(cards(1)).map_err(|e| e.replace("SD card: none found. Put the card (16 GB or more) into this laptop with a card reader",
        "USB stick: none found. Put it into this laptop").replace("SD card: ", "USB stick: ").replace("the Radxa's card", "the one to make normal"))
}
fn one(all: Vec<Card>) -> R<Card> {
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
pub(crate) fn stick_name() -> R<String> {
    the_stick().map(|c| c.text())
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

const NOT_RADXA: &str = "SD card: this is not a card with the Radxa's system. Click Make SD card first. Nothing was changed.";

/// the Radxa's settings partition ("config", FAT16, partition 1 of the image): where it starts and how long it is
fn config_part<C: Read + Seek>(card: &mut C) -> R<(u64, usize)> {
    let bad = |e: std::io::Error| format!("SD card: cannot read it ({e}). Take it out, put it in again, then click again.");
    let mut b = Block::new();
    card.seek(SeekFrom::Start(0)).map_err(bad)?;
    card.read_exact(&mut b.all()[..4096]).map_err(bad)?;
    let n = |at: usize| u64::from_le_bytes(b.0[b.1 + at..b.1 + at + 8].try_into().unwrap());
    let (gpt, first, last) = (b.0[b.1 + 512..].starts_with(b"EFI PART"), n(1024 + 32), n(1024 + 40));
    let len = last.saturating_sub(first).saturating_add(1).saturating_mul(512);
    if !gpt || first == 0 || first % 8 != 0 || first > 1 << 21 || len % 4096 != 0 || len > 64 << 20 {
        return Err(NOT_RADXA.into());
    }
    card.seek(SeekFrom::Start(first * 512)).map_err(bad)?;
    card.read_exact(&mut b.all()[..4096]).map_err(bad)?;
    let boot = &b.0[b.1..b.1 + 512];
    if &boot[43..54] != b"config     " || &boot[54..59] != b"FAT16" {
        return Err(NOT_RADXA.into());
    }
    Ok((first * 512, len as usize))
}

/// changes before.txt (the Radxa's first-boot file) in place. The file keeps its own blocks: the Wi-Fi lines fit.
fn edit_config<C: Read + Write + Seek>(card: &mut C, edit: impl Fn(&str) -> String) -> R<()> {
    let bad = |e: std::io::Error| format!("SD card: writing the Wi-Fi stopped ({e}). Take it out, put it in again, then click Only add the Wi-Fi.");
    let (at, len) = config_part(card)?;
    let (mut b, mut p) = (Block::new(), Vec::with_capacity(len));
    card.seek(SeekFrom::Start(at)).map_err(bad)?;
    while p.len() < len {
        let n = (len - p.len()).min(CHUNK);
        card.read_exact(&mut b.all()[..n]).map_err(bad)?;
        p.extend_from_slice(&b.all()[..n]);
    }
    let u16_at = |p: &[u8], i: usize| p.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let (sector, cluster, fat) = (u16_at(&p, 11), p[13] as usize * 512, u16_at(&p, 14) * 512);
    let root = fat + p[16] as usize * u16_at(&p, 22) * 512;
    let data = root + u16_at(&p, 17) * 32;
    if sector != 512 || cluster == 0 || data >= len {
        return Err(NOT_RADXA.into());
    }
    let entry = (root..data).step_by(32).take_while(|&e| p[e] != 0).find(|&e| &p[e..e + 11] == b"BEFORE  TXT")
        .ok_or("SD card: it has no before.txt: this card already started once. Click Make SD card.")?;
    let size = u32::from_le_bytes(p[entry + 28..entry + 32].try_into().unwrap()) as usize;
    let (mut c, mut places) = (u16_at(&p, entry + 26), Vec::new());
    while (2..0xFFF8).contains(&c) && data + (c - 1) * cluster <= len && places.len() < 64 {
        places.push(data + (c - 2) * cluster);
        c = u16_at(&p, fat + c * 2);
    }
    let old: Vec<u8> = places.iter().flat_map(|&o| p[o..o + cluster].to_vec()).take(size).collect();
    let mut new = edit(std::str::from_utf8(&old).map_err(|_| NOT_RADXA)?).into_bytes();
    if old.len() != size || new.len() > places.len() * cluster {
        return Err("SD card: its first-boot file is not the Radxa's own. Click Make SD card.".into());
    }
    p[entry + 28..entry + 32].copy_from_slice(&(new.len() as u32).to_le_bytes());
    new.resize(places.len() * cluster, 0);
    for (o, part) in places.iter().zip(new.chunks(cluster)) {
        p[*o..o + cluster].copy_from_slice(part);
    }
    for back in [false, true] {
        card.seek(SeekFrom::Start(at)).map_err(bad)?;
        for part in p.chunks(CHUNK) {
            let to = &mut b.all()[..part.len()];
            if back {
                card.read_exact(to).map_err(bad)?;
                if to != part {
                    return Err("SD card: it does not hold what was written to it (worn out or fake). Use another card.".into());
                }
            } else {
                to.copy_from_slice(part);
                card.write_all(to).map_err(bad)?;
            }
        }
        card.flush().map_err(bad)?;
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

/// sd-write | sd-wifi | sd-clear <disk> <bytes> <notes file> [image]: the part Windows asks for. The notes file brings the
/// Wi-Fi (never in a command line) and takes its words back.
pub(crate) fn elevated(args: &[String]) -> i32 {
    let (Some([job, disk, bytes, notes]), image) = (args.first_chunk::<4>(), args.get(4)) else { return 2 };
    let wifi = std::fs::read_to_string(notes).unwrap_or_default();
    let Ok(mut out) = std::fs::OpenOptions::new().write(true).truncate(true).open(notes) else { return 2 };
    let r = (|| {
        let (sha, _, total) = sizes();
        // the notes file is named after the job that asked. Stopped, or the app closed by force: nobody waits for this
        // card any more, so writing stops too (owner, 12-23: it went on unseen for minutes)
        #[cfg(windows)]
        let gone = win::ended(Path::new(notes).file_stem().and_then(|n| n.to_str()?.rsplit('-').next()?.parse().ok()).unwrap_or(std::process::id()));
        #[cfg(not(windows))]
        let gone = || false;
        let stop_if_gone = || if gone() {
            let _ = std::fs::remove_file(notes);
            std::process::exit(3);
        };
        stop_if_gone();
        // looked at again here: the card may have been changed while Windows asked
        let card = if job == "sd-empty" { the_stick()? } else { the_card()? };
        if card.disk.to_string() != *disk || card.bytes.to_string() != *bytes {
            return Err("SD card: another card is in than before. Click again. Nothing was erased.".to_string());
        }
        let test = test_hook("NBT_TEST_SD_FILE").is_some();
        if job == "sd-write" {
            let _ = writeln!(out, "  card Writing 0%"); // from here on the card is no longer what it was (the Stop button's words)
        }
        #[cfg(windows)]
        let (mut f, held) = if test { (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]) } else { win::open(&card, job == "sd-write")? };
        #[cfg(not(windows))]
        let (mut f, held): (File, Vec<File>) = (File::options().read(true).write(true).open(&card.name).map_err(|e| e.to_string())?, vec![]);
        if job == "sd-empty" {
            drop((f, held));
            return if test { Ok(()) } else { clear(&card) };
        }
        if job == "sd-clear" {
            config_part(&mut f).map_err(|_| "USB stick: Windows shows no drive on it, and this app does not know what is on it. Nothing was erased. Use another stick.")?;
            drop((f, held));
            return if test { Ok(()) } else { clear(&card) };
        }
        let (name, pass) = wifi.trim_end_matches('\n').split_once('\n').unwrap_or((wifi.trim_end(), ""));
        crate::radxa::wifi_ok(name, pass)?;
        if job == "sd-write" {
            let image = image.ok_or("cannot read the Radxa system")?;
            let xz = File::open(image).map_err(|e| format!("cannot read {image}: {e}"))?;
            let mut packed = Summed(std::io::BufReader::with_capacity(1 << 20, xz), Sha256::new());
            let mut last = String::new();
            let say = |what: &str, done: u64| {
                stop_if_gone();
                let l = format!("  card {what} {}%", done * 100 / total);
                if l != last {
                    let _ = writeln!(out, "{l}");
                    last = l;
                }
            };
            write_card(&mut lzma_rust2::XzReader::new(&mut packed, false), &mut f, total, say)?;
            std::io::copy(&mut packed, &mut std::io::sink()).map_err(|e| format!("cannot read {image}: {e}"))?;
            if hex(&packed.1.finalize()) != sha {
                return Err("Payload damaged: the Radxa system changed while it was written".into());
            }
        }
        edit_config(&mut f, |t| crate::radxa::edit_before(t, name, pass))?;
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

/// one empty FAT32 partition with a drive letter: Windows' own diskpart (FAT32 there ends at 32 GB)
fn clear(card: &Card) -> R<()> {
    let size = if card.bytes > 32_000_000_000 { " size=30000" } else { "" };
    let script = format!("select disk {}\nclean\nconvert mbr\ncreate partition primary{size}\nformat fs=fat32 quick label=USB\nassign\nexit\n", card.disk);
    let failed = |e: String| format!("USB stick: Windows could not make it empty ({e}). Take it out, put it in again, then click again.");
    let mut c = system_cmd(r"System32\diskpart.exe").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().map_err(|e| failed(e.to_string()))?;
    c.stdin.take().unwrap().write_all(script.as_bytes()).map_err(|e| failed(e.to_string()))?;
    let end = c.wait().map_err(|e| failed(e.to_string()))?;
    if end.success() { Ok(()) } else { Err(failed(end.to_string())) }
}

/// how a job and its administrator part talk: named after the job, so that part sees when the job is gone
pub(crate) fn notes_file(job: u32) -> PathBuf {
    std::env::temp_dir().join(format!("nbt-sd-{job}.txt"))
}

/// starts this app's own card part as administrator (Windows asks) and shows its words here
fn as_admin(job: &str, card: &Card, wifi: &str, image: Option<&Path>) -> R<()> {
    let notes = notes_file(std::process::id());
    std::fs::write(&notes, wifi).map_err(|e| format!("cannot write {}: {e}", notes.display()))?;
    let r = as_admin_with(job, card, &notes, image);
    let _ = std::fs::remove_file(&notes); // it held the Wi-Fi
    r
}

fn as_admin_with(job: &str, card: &Card, notes: &Path, image: Option<&Path>) -> R<()> {
    println!("Windows asks to let this app make changes: Yes.");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (disk, bytes) = (card.disk.to_string(), card.bytes.to_string());
    let mut c = if test_hook("NBT_TEST_SD_FILE").is_some() {
        let mut c = std::process::Command::new(&exe);
        c.args([job, &disk, &bytes]).arg(notes).args(image);
        c
    } else {
        // PowerShell takes the curly ones as quotes too; a Windows path has no double quote in it
        let q = |p: &Path| p.display().to_string().chars().flat_map(|c| std::iter::repeat_n(c, if "'\u{2018}\u{2019}\u{201a}\u{201b}".contains(c) { 2 } else { 1 })).collect::<String>();
        let image = image.map(|i| format!(" \"{}\"", q(i))).unwrap_or_default();
        let ps = format!("$p = Start-Process -FilePath '{}' -ArgumentList '{job} {disk} {bytes} \"{}\"{image}' -Verb RunAs -WindowStyle Hidden -PassThru -Wait -ErrorAction Stop; exit $p.ExitCode",
            q(&exe), q(notes));
        let mut c = system_cmd(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        c.args(["-NoProfile", "-Command", &ps]).stderr(std::process::Stdio::null());
        c
    };
    let mut child = c.stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("could not open the card writer: {e}"))?;
    let (mut shown, mut failed, mut started) = (0, None, false);
    let code = loop {
        let end = child.try_wait().ok().flatten();
        let text = std::fs::read_to_string(notes).unwrap_or_default();
        let whole = text.rfind('\n').map_or(0, |i| i + 1);
        // before the other side has emptied it, the file still holds the Wi-Fi: only its own lines are shown
        for l in text.get(shown..whole).unwrap_or("").lines() {
            match l.strip_prefix("FAILED ") {
                Some(e) => failed = Some(e.to_string()),
                None if l.starts_with("  card ") => println!("{l}"),
                None => continue,
            }
            started = true;
        }
        if started {
            shown = whole;
        }
        if let Some(s) = end {
            break s.code().unwrap_or(1);
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    if let Some(e) = failed {
        return Err(e);
    }
    if code != 0 {
        return Err(if started { "SD card: writing stopped before the end. Click again.".into() } else {
            "SD card: Windows asked to let the app make changes and got No. Click again and answer Yes. Nothing was erased.".to_string() });
    }
    Ok(())
}

/// Make it normal: any one stick or card becomes a normal, empty one, also when Windows cannot read or show it
pub(crate) fn normal(o: &Opts) -> R<()> {
    let card = the_stick()?;
    if !o.format {
        return Err(format!("USB stick: {} would be erased. Add --format to do it. Nothing was erased.", card.text()));
    }
    println!("USB stick: {}", card.text());
    as_admin("sd-empty", &card, "", None)?;
    for _ in 0..30 {
        // empty too: diskpart goes on after an error, and a stick that takes no writes still shows its old files
        if let Some((root, _)) = crate::sshopen::removable_drives().into_iter().find(|(root, fs)| fs == "FAT32" && crate::sshopen::stick_files(root).is_ok_and(|f| f.is_empty())) {
            println!("USB stick ready: {root} is a normal empty stick again (FAT32{}).", if card.bytes > 32_000_000_000 { ", 30 GB of it: Windows makes no bigger FAT32" } else { "" });
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("USB stick: it is not a normal empty stick yet. Take it out, look for a little lock switch on it (off), put it in again, then click again. The same again: it is worn out.".into())
}

/// Only add the Wi-Fi, on a card Windows shows no drive for
pub(crate) fn wifi(name: &str, pass: &str) -> R<()> {
    let card = the_card()?;
    println!("SD card: {}", card.text());
    as_admin("sd-wifi", &card, &format!("{name}\n{pass}\n"), None)
}

/// a stick Make SD card has written has no drive letter: made a normal empty stick again (the user clicked "erases").
/// false: no such stick is in.
pub(crate) fn free_stick() -> R<bool> {
    let all = cards(sizes().2);
    let [card] = all.as_slice() else { return Ok(false) };
    #[cfg(windows)]
    if test_hook("NBT_TEST_SD_FILE").is_none() && win::has_letter(card) {
        return Ok(false);
    }
    println!("{}: Windows shows no drive on it (the Radxa's system?). Making it a normal empty stick again.", card.text());
    as_admin("sd-clear", card, "", None).map(|_| true)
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

/// the whole card, with the Wi-Fi on it
pub(crate) fn make(o: &Opts, name: &str, pass: &str) -> R<()> {
    let card = the_card()?;
    if !o.format {
        return Err(format!("SD card: {} would be erased. Add --format to do it. Nothing was erased.", card.text()));
    }
    println!("SD card: {}", card.text());
    let image = image(&o.exe_dir)?;
    if the_card()? != card {
        return Err("SD card: another card is in than before. Click again. Nothing was erased.".into());
    }
    println!("Writing it to the card.");
    as_admin("sd-write", &card, &format!("{name}\n{pass}\n"), Some(&image))?;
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

    /// a small card like the Radxa's: GPT, "config" at 32 KB, 4 sectors a block, before.txt in blocks 3 and 4
    fn little_card(text: &str) -> Vec<u8> {
        let (mut c, at) = (vec![0u8; 512 << 10], 32 << 10);
        c[512..520].copy_from_slice(b"EFI PART");
        c[1056..1064].copy_from_slice(&64u64.to_le_bytes());
        c[1064..1072].copy_from_slice(&(64u64 + 511).to_le_bytes());
        let p = &mut c[at..at + (256 << 10)];
        p[11..24].copy_from_slice(&[0, 2, 4, 4, 0, 2, 0, 2, 0, 2, 248, 32, 0]);
        p[43..62].copy_from_slice(b"config     FAT16   ");
        p[2048 + 6..2048 + 10].copy_from_slice(&[4, 0, 0xFF, 0xFF]);
        let root = (4 + 64) * 512;
        p[root..root + 11].copy_from_slice(b"BEFORE  TXT");
        p[root + 26] = 3;
        p[root + 28..root + 32].copy_from_slice(&(text.len() as u32).to_le_bytes());
        let data = root + 512 * 32 + 2048;
        p[data..data + text.len()].copy_from_slice(text.as_bytes());
        c
    }

    #[test]
    fn the_wifi_goes_into_the_first_boot_file_without_a_drive_letter() {
        let text = "# x\n".repeat(500) + "remove_packages rsetup-config-first-boot\n"; // near the end of its first block, like the real one
        let mut card = Cursor::new(little_card(&text));
        edit_config(&mut card, |t| { assert_eq!(t, text); crate::radxa::edit_before(t, "Home", "secret123") }).unwrap();
        edit_config(&mut card, |t| {
            assert_eq!(t, crate::radxa::edit_before(&text, "Home", "secret123"));
            crate::radxa::edit_before(t, "Other", "")
        }).unwrap();
        edit_config(&mut card, |t| { assert_eq!(t, crate::radxa::edit_before(&text, "Other", "")); t.into() }).unwrap();
        // only the file and its size changed
        let (new, old) = (card.into_inner(), little_card(&text));
        let file = (32 << 10) + (4 + 64) * 512 + 512 * 32 + 2048;
        assert!(new.iter().zip(&old).enumerate().all(|(i, (a, b))| a == b || (file..file + 4096).contains(&i) || i / 32 == (file - 512 * 32 - 2048) / 32));
        // not a Radxa card, and one that has started: nothing changes
        assert!(edit_config(&mut Cursor::new(vec![0u8; 512 << 10]), |t| t.into()).unwrap_err().contains("not a card with"));
        let mut c = little_card(&text);
        c[(32 << 10) + (4 + 64) * 512] = 0xE5;
        assert!(edit_config(&mut Cursor::new(c), |t| t.into()).unwrap_err().contains("already started once"));
        assert!(edit_config(&mut Cursor::new(little_card(&text)), |_| "x".repeat(5000)).unwrap_err().contains("not the Radxa's own"));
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
