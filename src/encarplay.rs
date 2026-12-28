//! EntryNav2 (EntryEvo, Linux ARM) head units: Apple CarPlay from EntryNav2-CarPlay by Oğuz Karcan
//! (https://github.com/oguzkarcan/EntryNav2-CarPlay, GPL-3.0-or-later with PolyForm Noncommercial parts). Its official
//! release archive is downloaded and checked against its sha256, never changed, and installed with the project's own
//! steps, the ones its README and its own iPhone installer run: unpack in /tmp, `carplayd --compat` (any @block stops
//! it), `install.sh --mode safe --dry-run`, `install.sh --mode safe` (which backs up every file it changes and leaves
//! uninstall.sh next to the backup), then the files read back. Every command is a fixed text.
use crate::entrynav2::{md5_line, reboot, tar_files, LIBS};
use crate::{ask, official_package, parse_df_avail, safe_name, Nbt, Opts, Package, LINK, R};
use std::io::{Read, Write};
use std::path::PathBuf;

pub const VERSION: &str = "0.4.3";
/// where its author wants feedback and bug reports
pub const PROJECT: &str = "https://github.com/oguzkarcan/EntryNav2-CarPlay";
pub const PACKAGE: Package = Package {
    prefix: "entrynav2-carplay-v",
    ext: ".tar.gz",
    file: "entrynav2-carplay-v0.4.3-armhf.tar.gz",
    url: "https://github.com/oguzkarcan/EntryNav2-CarPlay/releases/download/v0.4.3/entrynav2-carplay-v0.4.3-armhf.tar.gz",
    // as published in the release's SHA256SUMS
    sha256: "05efaa655ad3395f3c2eecff8ef98f27475a1a405b438a9a903c4e1cd0c5f36d",
    sha_hook: "NBT_TEST_ENCP_SHA256",
    url_hook: "NBT_ENCP_URL",
    what: "Apple CarPlay package (EntryNav2)",
};
/// where the project's own installer puts things (its CarPlayCommands)
const ARCHIVE: &str = "/tmp/entrynav2-carplay.tar.gz";
const STAGE: &str = "/tmp/carplay-stage";
const DATA: &str = "/var/local/data/CarPlay";
const BACKUP: &str = "/var/local/data/CarPlay/.install-backup";
const PLUGIN: &str = "/opt/hmi/data/ro/Plugins/EntryCarPlay";
const RUNLOG: &str = "/tmp/entrynav2-carplay-run.log";
/// the installed files when the archive is not on this PC (check only); install takes them from the archive
const FILES: [&str; 8] = [
    "opt/carplay/carplayd", "opt/carplay/THIRD_PARTY_NOTICES.md",
    "opt/hmi/data/ro/Plugins/EntryCarPlay/EntryCarPlay", "opt/hmi/data/ro/Plugins/EntryCarPlay/libEntryCarPlay.so",
    "opt/hmi/data/ro/Plugins/EntryCarPlay/EntryCarPlay_ALL_Images.zip", "opt/hmi/data/ro/Plugins/EntryCarPlay/EntryCarPlay_ALL_Texts.zip",
    "opt/hmi/data/ro/Plugins/EntryCarPlay/EntryCarPlay.xml", "opt/hmi/data/ro/Plugins/EntryCarPlay/EntryCarPlay.manifest",
];
const MIN_FREE_KB: u64 = 8 * 1024;
const OTHER_VERSION: &str = "Another Apple CarPlay version is on this head unit. Click Uninstall (it puts back every file it changed; \
    its CarPlay settings go back to default), then click Install again.";

/// The archive's files: every name under install-root/ or deploy/ and plain, the project's installer there.
/// Returns (md5, path on the car) of the files install.sh copies from install-root/.
fn check_archive(gz: &[u8]) -> R<Vec<(String, String)>> {
    let mut tar = Vec::new();
    // shortcut: 64 MB cap against a runaway archive, the release unpacks to under 2 MB
    flate2::read::MultiGzDecoder::new(gz).take(64 << 20).read_to_end(&mut tar)
        .map_err(|e| format!("Payload damaged: {} ({e})", PACKAGE.file))?;
    let files = tar_files(&tar, PACKAGE.file)?;
    let mut list = Vec::new();
    for (name, data) in &files {
        let inside = name.starts_with("install-root/") || name.starts_with("deploy/");
        if !inside || !name.split('/').all(safe_name) {
            return Err(format!("Refused, nothing sent: odd file in the package: {name}"));
        }
        if let Some(p) = name.strip_prefix("install-root/") {
            list.push((format!("{:x}", md5::compute(data)), p.to_string()));
        }
    }
    for need in ["deploy/install.sh", "deploy/uninstall.sh", "install-root/opt/carplay/carplayd"] {
        if !files.iter().any(|(n, _)| n == need) {
            return Err(format!("Payload damaged: {need} missing"));
        }
    }
    list.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(list)
}

/// install.sh's own sign of an installed copy (it refuses to install over it)
pub(crate) fn installed(nbt: &Nbt) -> R<bool> {
    Ok(nbt.read(&format!("test -f {BACKUP}/manifest.txt && echo CP_INSTALLED"))?.contains("CP_INSTALLED"))
}

/// (md5, path) of the listed files that are on the car
fn on_car(nbt: &Nbt, list: &[(String, String)], extra: &str) -> R<(Vec<(String, String)>, String)> {
    let paths = list.iter().map(|(_, p)| format!("/{p}")).collect::<Vec<_>>().join(" ");
    let out = nbt.read(&format!("for f in {paths}; do test -f $f && md5sum $f; done; {extra}"))?;
    let sums = out.lines().filter_map(|l| {
        let (sum, path) = md5_line(l)?;
        (sum.len() == 32).then(|| (sum.to_ascii_lowercase(), path.trim_start_matches('/').to_string()))
    }).collect();
    Ok((sums, out))
}

fn same_count(list: &[(String, String)], car: &[(String, String)]) -> usize {
    list.iter().filter(|(s, p)| car.iter().any(|(cs, cp)| cp == p && cs == s)).count()
}

/// `@level|point|detail` lines of `carplayd --compat`; the project's rule: any @block stops the install
fn compat_verdict(out: &str) -> R<Vec<String>> {
    let (mut notes, mut blocks, mut any) = (Vec::new(), Vec::new(), false);
    for l in out.lines().map(str::trim).filter(|l| l.starts_with('@')) {
        any = true;
        let mut it = l[1..].splitn(3, '|');
        let (level, point, detail) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        let text = if detail.is_empty() { point.to_string() } else { format!("{point}: {detail}") };
        println!("  {:<7} {text}", if level == "block" { "BLOCK" } else { level });
        match level {
            "block" => blocks.push(text),
            "warn" => notes.push(text),
            _ => {}
        }
    }
    if !any {
        return Err(format!("The car's compatibility check gave no answer. Nothing was installed. Click Reboot head unit, wait until iDrive has started, then try again."));
    }
    if !blocks.is_empty() {
        return Err(format!("This car cannot run it ({}). Nothing was installed.", blocks.join("; ")));
    }
    Ok(notes)
}

/// the command's output to a file on the unit, shown after: a dropped link never cuts the project's installer off
/// half way (writing to the closed link would stop it), so it finishes or fails by itself
fn detached(cmd: &str) -> String {
    format!("{cmd} > {RUNLOG} 2>&1 < /dev/null; R=$?; cat {RUNLOG}; exit $R")
}

fn last_lines(out: &[u8]) -> String {
    let s = String::from_utf8_lossy(out);
    let v: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    v[v.len().saturating_sub(3)..].join(" | ")
}

/// true when it installed (restart next), false when this version was already there
fn install(nbt: &Nbt, gz: &[u8], list: &[(String, String)]) -> R<bool> {
    println!("EntryNav2 head unit: Apple CarPlay {VERSION} (EntryNav2-CarPlay by Oğuz Karcan)");
    println!("  software {}", nbt.read("head -n 1 /etc/version")?.trim());
    if installed(nbt)? {
        if same_count(list, &on_car(nbt, list, "")?.0) == list.len() {
            println!("Apple CarPlay {VERSION} is already installed: nothing to do.");
            return Ok(false);
        }
        return Err(OTHER_VERSION.into());
    }
    match parse_df_avail(&nbt.read("df -k /")?) {
        Some(kb) if kb < MIN_FREE_KB => return Err(format!("Not enough space on the head unit: {} MB free, 8 MB needed. Nothing was written.", kb / 1024)),
        Some(kb) => println!("  ok      space: {} MB free", kb / 1024),
        None => return Err("Could not read the head unit's free space. Nothing was written.".into()),
    }
    // 1. to /tmp (memory: nothing on the flash yet) and unpacked there, the project's own command
    println!("  copy    {} ({} KB) to the head unit's memory", PACKAGE.file, gz.len() / 1024);
    let (_, got) = nbt.run(&format!("cat > {ARCHIVE} && wc -c < {ARCHIVE}"), gz, true)?;
    if String::from_utf8_lossy(&got).trim() != gz.len().to_string() {
        return Err("The package arrived incomplete. Nothing was installed: click Install again.".into());
    }
    let (code, out) = nbt.run(&format!("mkdir -p {STAGE} && rm -rf {STAGE}/* && tar -xzf {ARCHIVE} -C {STAGE}"), b"", false)?;
    if code != 0 {
        return Err(format!("The package did not unpack on the head unit ({}). Nothing was installed: click Install again.", last_lines(&out)));
    }
    println!("  ok      unpacked");
    // 2. the package's compatibility check, changing nothing
    println!("  compatibility check on the car (up to a minute):");
    let (_, out) = nbt.run_t(&format!(
        "cd /tmp/ && LD_LIBRARY_PATH={LIBS} XDG_RUNTIME_DIR=/run/system/0 WAYLAND_DISPLAY=wayland-0 HOME=/tmp/ busybox timeout -t 60 {STAGE}/install-root/opt/carplay/carplayd --compat"
    ), b"", false, 90)?;
    let notes = compat_verdict(&String::from_utf8_lossy(&out))?;
    // 3. the installer's rehearsal, then the install itself (safe mode: CarPlay off until it is switched on in iDrive)
    let installer = format!("sh {STAGE}/deploy/install.sh --stage {STAGE}/install-root --mode safe");
    let (code, out) = nbt.run(&format!("{installer} --dry-run"), b"", false)?;
    if code != 0 {
        return Err(format!("The installer's rehearsal stopped ({code}): {}. Nothing was installed.", last_lines(&out)));
    }
    println!("  ok      installer rehearsal");
    println!("  install {PLUGIN} and /opt/carplay (every changed file backed up in {BACKUP})");
    let (code, out) = nbt.run_t(&detached(&installer), b"", false, 300)?;
    if code != 0 {
        return Err(format!("The installer stopped ({code}): {}. Click Uninstall to put back what it changed, then restart the head unit.", last_lines(&out)));
    }
    // 4. read back from the flash
    let same = same_count(list, &on_car(nbt, list, "")?.0);
    if same != list.len() {
        return Err(format!("Read back: {same} of {} files are right. Click Uninstall, restart the head unit, then click Install again.", list.len()));
    }
    println!("  ok      {} files read back", list.len());
    let _ = nbt.run(&format!("rm -rf {STAGE} {ARCHIVE} {RUNLOG}"), b"", false);
    for n in &notes {
        println!("  note: {n}");
    }
    println!("\nDone. The restart can leave the screen black for about 3 minutes: keep the ignition on.");
    println!("Then: pair the iPhone with the car by Bluetooth (for sound), iDrive > Media > Apple CarPlay, turn on 'USB cable instead of wireless', plug in the iPhone and choose Start Apple CarPlay.");
    println!("Some cars restarted by themselves with this release: if yours keeps restarting, click Uninstall.");
    Ok(true)
}

/// true when it removed something (restart next)
fn uninstall(nbt: &Nbt) -> R<bool> {
    if !installed(nbt)? {
        println!("Not installed: nothing to remove.");
        return Ok(false);
    }
    let script = format!("sh {BACKUP}/uninstall.sh");
    let (code, out) = nbt.run(&format!("{script} --dry-run"), b"", false)?;
    if code != 0 {
        return Err(format!("The uninstaller's rehearsal stopped ({code}): {}. Nothing was changed.", last_lines(&out)));
    }
    let (code, out) = nbt.run_t(&detached(&script), b"", false, 300)?;
    if code != 0 || nbt.read("test -e /opt/carplay/carplayd && echo CP_LEFT")?.contains("CP_LEFT") {
        return Err(format!("Could not remove Apple CarPlay ({code}): {}. Restart the head unit and try again.", last_lines(&out)));
    }
    println!("  removed Apple CarPlay and put back every file it had changed");
    println!("Uninstalled. Restart the head unit now.");
    Ok(true)
}

/// installed files against the release (the archive on this PC), service, kill switch, last log lines. Reads only.
fn check(nbt: &Nbt, exe_dir: &PathBuf) -> R<()> {
    let list: Vec<(String, String)> = crate::local_package(exe_dir, &PACKAGE).0
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|d| check_archive(&d).ok())
        .unwrap_or_else(|| FILES.iter().map(|f| (String::new(), f.to_string())).collect());
    let (car, out) = on_car(nbt, &list, &format!(
        "head -n 1 /etc/version | sed 's/^/CP_SW /'; test -f {BACKUP}/manifest.txt && echo CP_INSTALLED; \
         pidof carplayd >/dev/null 2>&1 && echo CP_RUNNING; test -f {DATA}/killswitch && echo CP_KILL; \
         tail -n 4 {DATA}/app.log 2>/dev/null | sed 's/^/CP_LOG /'"
    ))?;
    let line = |p: &str| out.lines().find_map(|l| l.strip_prefix(p).map(str::trim));
    println!("\nEntryNav2 head unit, software {}", line("CP_SW ").unwrap_or("?"));
    if car.is_empty() {
        println!("Apple CarPlay: not installed.\n\nTo do:\n  - Apple CarPlay is not installed: click Install.");
        return Ok(());
    }
    let mut todo: Vec<String> = Vec::new();
    let known = list.iter().all(|(s, _)| !s.is_empty());
    let same = same_count(&list, &car);
    if known && same == list.len() {
        println!("Apple CarPlay {VERSION}: all {} files as released", list.len());
    } else if known {
        println!("Apple CarPlay: {same} of {} files are those of {VERSION}", list.len());
        todo.push(format!("files differ from {VERSION} (another version, or damaged): click Uninstall, then Install"));
    } else {
        println!("Apple CarPlay: {} of {} files there (the release file is not on this PC to compare)", car.len(), list.len());
    }
    if !out.contains("CP_INSTALLED") {
        todo.push(format!("not installed with the project's installer (no backup in {BACKUP}): remove it the way it was put on, then click Install"));
    }
    println!("Service running: {}", if out.contains("CP_RUNNING") { "yes" } else { "no" });
    if out.contains("CP_KILL") {
        todo.push("switched off by its kill switch: to switch it back on, click Uninstall, then Install".into());
    }
    let log: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("CP_LOG ")).collect();
    if !log.is_empty() {
        println!("Last log lines:");
        log.iter().for_each(|l| println!("  {l}"));
    }
    if todo.is_empty() {
        println!("\nAll good. iDrive > Media > Apple CarPlay: turn on 'USB cable instead of wireless', plug in the iPhone, choose Start Apple CarPlay.");
    } else {
        println!("\nTo do:");
        todo.iter().for_each(|t| println!("  - {t}"));
    }
    Ok(())
}

/// Logs ZIP: the project's log files (not its settings), the service log, plus an overview.
fn save_logs(nbt: &Nbt, target: &PathBuf) -> R<()> {
    let mut paths: Vec<String> = nbt.read(&format!("ls {DATA}/ 2>/dev/null"))?.split_whitespace()
        .filter(|n| safe_name(n) && n.ends_with(".log")).map(|n| format!("{DATA}/{n}")).collect();
    paths.push("/tmp/entry-carplay-service.log".into());
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&crate::privacy::scrub(data)).map_err(|e| e.to_string())
    };
    let mut count = 0;
    for p in &paths {
        let (code, data) = nbt.run(&format!("tail -c 4000000 {p}"), b"", false)?;
        if code == 0 {
            add(&p[1..], &data)?;
            count += 1;
        }
    }
    let overview = nbt.run(&format!(
        "cat /etc/version; uname -a; df -k /; ls -la /opt/carplay {PLUGIN} {BACKUP} 2>&1; ps 2>/dev/null | grep -e carplayd -e AppHmi | grep -v grep"
    ), b"", false)?.1;
    add("overview.txt", &overview)?;
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    println!("{}", crate::PRIVACY_NOTE);
    Ok(())
}

pub fn run(o: &Opts, nbt: &Nbt) -> R<()> {
    let reboot_now = || -> R<()> {
        if !o.yes && ask("Reboot the head unit now? [Y/n] ").to_lowercase() == "n" {
            return Ok(());
        }
        reboot(nbt)
    };
    match o.action.as_str() {
        "install" => {
            let path = official_package(&o.exe_dir, &PACKAGE)?;
            let data = std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let list = check_archive(&data)?;
            println!("Package EntryNav2 Apple CarPlay {VERSION}, {} package files", list.len());
            let r = install(nbt, &data, &list);
            match &r {
                // a dropped link: the installer may still be working from those files, so they stay
                Err(e) if e.starts_with(LINK) => {
                    return Err(format!("{e}\nThe installer goes on by itself on the head unit: wait 2 minutes, then click Check."));
                }
                Err(_) => {
                    let _ = nbt.run(&format!("rm -rf {STAGE} {ARCHIVE} {RUNLOG}"), b"", false);
                }
                Ok(_) => {}
            }
            if !r? {
                return Ok(());
            }
            if let Err(e) = reboot_now() {
                println!("\nApple CarPlay is installed. Only the automatic restart did not work ({e}).");
                println!("Restart it yourself: hold iDrive's on/off button about 30 s until the screen restarts.");
            }
            Ok(())
        }
        "uninstall" => {
            if uninstall(nbt)? {
                reboot_now()?;
            }
            Ok(())
        }
        "check" => check(nbt, &o.exe_dir),
        "logs" => {
            let name = format!("entrynav2-carplay-logs-{}.zip", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            save_logs(nbt, &std::env::current_dir().unwrap_or_default().join(name))
        }
        _ => reboot_now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_entry(name: &str, kind: u8, data: &[u8]) -> Vec<u8> {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
        h[156] = kind;
        let mut v = h.to_vec();
        v.extend(data);
        v.resize(v.len().div_ceil(512) * 512, 0);
        v
    }

    fn archive(extra: &[(&str, u8, &[u8])]) -> Vec<u8> {
        let mut t = tar_entry("install-root/", b'5', b"");
        for f in FILES {
            t.extend(tar_entry(&format!("install-root/{f}"), b'0', f.as_bytes()));
        }
        t.extend(tar_entry("deploy/install.sh", b'0', b"#!/bin/sh"));
        t.extend(tar_entry("deploy/uninstall.sh", b'0', b"#!/bin/sh"));
        for (n, k, d) in extra {
            t.extend(tar_entry(n, *k, d));
        }
        t.extend([0u8; 1024]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&t).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn archive_checks() {
        let list = check_archive(&archive(&[])).unwrap();
        assert_eq!(list.len(), 8);
        assert!(list.iter().any(|(s, p)| p == "opt/carplay/carplayd" && *s == format!("{:x}", md5::compute("opt/carplay/carplayd"))));
        assert!(check_archive(&archive(&[("etc/passwd", b'0', b"x")])).unwrap_err().contains("odd"));
        assert!(check_archive(&archive(&[("install-root/../x", b'0', b"x")])).unwrap_err().contains("odd"));
        assert!(check_archive(&archive(&[("deploy/link", b'2', b"")])).unwrap_err().contains("link"));
        assert!(check_archive(b"not a gzip").unwrap_err().contains("damaged"));
    }

    #[test]
    fn compat_lines() {
        assert_eq!(compat_verdict("@ok|abi|\n@warn|wifi|no 5 GHz\n@info|x|").unwrap(), vec!["wifi: no 5 GHz".to_string()]);
        assert!(compat_verdict("@ok|abi|\n@block|video|no layer").unwrap_err().contains("cannot run it"));
        assert!(compat_verdict("sh: carplayd: not found").unwrap_err().contains("no answer"));
    }

    /// the real release archive, when it is on this PC (research copy): its sha256 and file list are what this code expects
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/entrynav2-carplay/rel").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(crate::sha256_hex(&data), PACKAGE.sha256);
        let names: Vec<String> = check_archive(&data).unwrap().into_iter().map(|(_, p)| p).collect();
        let mut want: Vec<String> = FILES.iter().map(|s| s.to_string()).collect();
        want.sort();
        assert_eq!(names, want);
    }
}
