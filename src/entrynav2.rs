//! EntryNav2 (EntryEvo, Linux ARM) head units: Android Auto from EntryNav2-Android-Auto by Jiraiya43
//! (https://github.com/Jiraiya43/EntryNav2-Android-Auto, PolyForm Noncommercial 1.0.0). Its official release archive is
//! downloaded and checked against its sha256, never changed, and installed with the project's own steps
//! (docs/INSTALLATION.md of v1.1.0): copy to /tmp, md5sum -c, the loader check, `aa-supervisor --compat`, then the two
//! folders copied while / is writable, read back with md5sum -c. Every command is a fixed text: nothing typed or read
//! from the car goes into one.
use crate::{ask, official_package, parse_df_avail, safe_name, Nbt, Opts, Package, LINK, R};
use std::io::Write;
use std::path::PathBuf;

pub const VERSION: &str = "1.1.0";
/// the folder the archive unpacks to
const DIR: &str = "entrynav2-android-auto-1.1.0";
pub const PACKAGE: Package = Package {
    prefix: "entrynav2-android-auto",
    ext: ".tar",
    file: "entrynav2-android-auto-1.1.0-armhf.tar",
    url: "https://github.com/Jiraiya43/EntryNav2-Android-Auto/releases/download/v1.1.0/entrynav2-android-auto-1.1.0-armhf.tar",
    // as published next to it (entrynav2-android-auto-1.1.0-armhf.tar.sha256)
    sha256: "9711337d4fc6f60d81ceabf694b79ee559fe421959bcdba47de6998c62ce0145",
    sha_hook: "NBT_TEST_EN_SHA256",
    url_hook: "NBT_EN_URL",
    what: "Android Auto package (EntryNav2)",
};
const AA_DIR: &str = "/opt/aa";
const PLUGIN: &str = "/opt/hmi/data/ro/Plugins/EntryAad";
const DATA: &str = "/var/local/data/AA";
/// the installed files when the archive is not on this PC (check only); install takes them from the archive's MD5SUMS
const FILES: [&str; 7] = [
    "opt/aa/aa-supervisor", "opt/aa/entry-aad", "opt/hmi/data/ro/Plugins/EntryAad/EntryAad.manifest",
    "opt/hmi/data/ro/Plugins/EntryAad/EntryAad.xml", "opt/hmi/data/ro/Plugins/EntryAad/EntryAad_ALL_Images.zip",
    "opt/hmi/data/ro/Plugins/EntryAad/EntryAad_ALL_Texts.zip", "opt/hmi/data/ro/Plugins/EntryAad/libEntryAad.so",
];
/// the head unit's library folders, as the project's guide gives them
pub(crate) const LIBS: &str = "/usr/local/lib:/opt/hmi/lib:/usr/lib:/lib";
const MIN_FREE_KB: u64 = 16 * 1024;

/// An EntryNav2: Linux with the BMW HMI, the ARM loader and /etc/version (an NBT says QNX). Reads only.
pub fn detect(nbt: &Nbt) -> R<bool> {
    let out = nbt.read("uname -s; test -f /etc/version && echo EN_VERSION; test -e /lib/ld-linux-armhf.so.3 && echo EN_ARMHF; test -d /opt/hmi && echo EN_HMI")?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    Ok(out.lines().next().map(str::trim) == Some("Linux") && has("EN_VERSION") && has("EN_ARMHF") && has("EN_HMI"))
}

/// The regular files of a tar archive (ustar / pax). Links are refused: unpacked on the car they could point anywhere.
pub(crate) fn tar_files<'a>(data: &'a [u8], file: &str) -> R<Vec<(String, &'a [u8])>> {
    let bad = |what: &str| format!("Payload damaged: {file} ({what})");
    let mut files = Vec::new();
    let mut i = 0;
    while i + 512 <= data.len() {
        let h = &data[i..i + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let field = |a: usize, n: usize| {
            let f = &h[a..a + n];
            String::from_utf8_lossy(&f[..f.iter().position(|&b| b == 0).unwrap_or(n)]).into_owned()
        };
        let (prefix, name) = (field(345, 155), field(0, 100));
        let name = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let size = usize::from_str_radix(field(124, 12).trim(), 8).map_err(|_| bad("bad header"))?;
        let start = i + 512;
        let end = start.checked_add(size).filter(|&e| e <= data.len()).ok_or_else(|| bad("cut short"))?;
        match h[156] {
            b'0' | 0 => files.push((name.trim_end_matches('/').to_string(), &data[start..end])),
            b'5' | b'x' | b'g' => {} // folders, pax headers
            _ => return Err(bad(&format!("link or special file {name}"))),
        }
        i = start + size.div_ceil(512) * 512;
    }
    Ok(files)
}

/// "md5  path" (text mode) or "md5 *path" (binary mode): md5sum writes either, md5sum -c reads both
pub(crate) fn md5_line(l: &str) -> Option<(&str, &str)> {
    let (sum, rest) = l.split_once(' ')?;
    Some((sum, rest.strip_prefix(' ').or_else(|| rest.strip_prefix('*'))?))
}

/// "md5  path" lines of MD5SUMS: the installed files (paths relative to /), checked to stay in the project's two folders
fn sums_list(md5sums: &str) -> R<Vec<(String, String)>> {
    let mut v = Vec::new();
    for l in md5sums.lines().filter(|l| !l.trim().is_empty()) {
        let (sum, path) = md5_line(l).ok_or("Payload damaged: MD5SUMS")?;
        let inside = [&AA_DIR[1..], &PLUGIN[1..]].iter().any(|d| path.starts_with(&format!("{d}/")));
        if sum.len() != 32 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) || !inside || !path.split('/').all(safe_name) {
            return Err(format!("Refused, nothing sent: the package lists a file outside its folders ({path})"));
        }
        v.push((sum.to_ascii_lowercase(), path.to_string()));
    }
    if v.is_empty() {
        return Err("Payload damaged: MD5SUMS is empty".into());
    }
    Ok(v)
}

/// The archive's files, every name under its folder and plain; returns MD5SUMS' list.
fn check_archive(data: &[u8]) -> R<Vec<(String, String)>> {
    let files = tar_files(data, PACKAGE.file)?;
    for (name, _) in &files {
        let rel = name.strip_prefix(&format!("{DIR}/")).ok_or_else(|| format!("Refused, nothing sent: {name} is outside {DIR}"))?;
        if !rel.split('/').all(safe_name) {
            return Err(format!("Refused, nothing sent: odd file name in the package: {name}"));
        }
    }
    let md5 = files.iter().find(|(n, _)| *n == format!("{DIR}/MD5SUMS")).ok_or("Payload damaged: no MD5SUMS")?;
    let list = sums_list(&String::from_utf8_lossy(md5.1))?;
    for (_, p) in &list {
        if !files.iter().any(|(n, _)| *n == format!("{DIR}/{p}")) {
            return Err(format!("Payload damaged: {p} missing"));
        }
    }
    Ok(list)
}

fn running(nbt: &Nbt) -> R<bool> {
    Ok(nbt.read("pidof entry-aad aa-supervisor >/dev/null 2>&1 && echo EN_RUNNING")?.contains("EN_RUNNING"))
}

const STOP_FIRST: &str = "Android Auto is running: on iDrive choose Media > Android Auto > Stop Android Auto, then click the button again.";

/// `@level|point|detail` lines of `aa-supervisor --compat`; Err when a point blocks (wireless-only ones just mean USB).
fn compat_verdict(out: &str) -> R<(Vec<String>, bool)> {
    let (mut notes, mut usb_only, mut blocks, mut any) = (Vec::new(), false, Vec::new(), false);
    for l in out.lines() {
        let Some(rest) = l.trim().strip_prefix('@') else { continue };
        let mut it = rest.splitn(3, '|');
        let (level, point, detail) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        any = true;
        let text = if detail.is_empty() { point.to_string() } else { format!("{point}: {detail}") };
        println!("  {:<7} {text}", if level == "block" { "BLOCK" } else { level });
        match level {
            "block" if ["alps", "uuid", "spp"].contains(&point) && detail.contains("wireless only") => {
                usb_only = true;
                notes.push(format!("wireless not possible here ({text})"));
            }
            "block" => blocks.push(text),
            "warn" => notes.push(text),
            _ => {}
        }
    }
    if !any {
        return Err("The car's compatibility check gave no answer. Nothing was installed. Click Reboot head unit, wait until iDrive has started, then try again.".into());
    }
    if !blocks.is_empty() {
        return Err(format!("This car cannot run it ({}). Nothing was installed. See the compatibility page: https://github.com/Jiraiya43/EntryNav2-Android-Auto/blob/v1.1.0/docs/COMPATIBILITY.md", blocks.join("; ")));
    }
    Ok((notes, usb_only))
}

fn install(nbt: &Nbt, data: &[u8], list: &[(String, String)]) -> R<bool> {
    let (tar, tmp) = (PACKAGE.file, format!("/tmp/{DIR}"));
    println!("EntryNav2 head unit: Android Auto {VERSION} (EntryNav2-Android-Auto by Jiraiya43)");
    println!("  software {}", nbt.read("head -n 1 /etc/version")?.trim());
    if running(nbt)? {
        return Err(STOP_FIRST.into());
    }
    match parse_df_avail(&nbt.read("df -k /")?) {
        Some(kb) if kb < MIN_FREE_KB => return Err(format!("Not enough space on the head unit: {} MB free, 16 MB needed. Nothing was written.", kb / 1024)),
        Some(kb) => println!("  ok      space: {} MB free", kb / 1024),
        None => return Err("Could not read the head unit's free space. Nothing was written.".into()),
    }
    // 1. to /tmp (memory: nothing on the flash yet), unpack, every file against MD5SUMS
    println!("  copy    {tar} ({} KB) to the head unit's memory", data.len() / 1024);
    let (_, got) = nbt.run(&format!("cat > /tmp/{tar} && wc -c < /tmp/{tar}"), data, true)?;
    if String::from_utf8_lossy(&got).trim() != data.len().to_string() {
        return Err(format!("{LINK} (the package arrived incomplete)"));
    }
    let (code, out) = nbt.run(&format!("cd /tmp/ && rm -rf {DIR} && tar -xf {tar} && cd {tmp}/ && md5sum -c MD5SUMS"), b"", false)?;
    let oks = String::from_utf8_lossy(&out).lines().filter(|l| l.trim_end().ends_with(": OK")).count();
    if code != 0 || oks != list.len() {
        return Err(format!("{LINK} (the package did not unpack whole on the head unit: {oks} of {} files OK)", list.len()));
    }
    println!("  ok      {} files unpacked and checked", list.len());
    // 2. the car's own loader: every library and function the programs use exists here (runs nothing)
    let out = nbt.read(&format!(
        "cd {tmp}/ && for f in opt/aa/entry-aad opt/aa/aa-supervisor opt/hmi/data/ro/Plugins/EntryAad/libEntryAad.so; do \
         LD_TRACE_LOADED_OBJECTS=1 LD_WARN=yes LD_BIND_NOW=yes LD_LIBRARY_PATH={LIBS} /lib/ld-linux-armhf.so.3 ./$f 2>&1 | \
         grep -E 'not found|undefined symbol|not defined in file'; done; true"
    ))?;
    if !out.trim().is_empty() {
        return Err(format!("This car lacks what the package needs, nothing was installed:\n{}", out.trim()));
    }
    println!("  ok      libraries and functions");
    // 3. the package's own rehearsal of a start, changing nothing
    println!("  compatibility check on the car (up to a minute):");
    let (_, out) = nbt.run_t(&format!(
        "cd {tmp}/ && LD_LIBRARY_PATH={LIBS} XDG_RUNTIME_DIR=/run/system/0 WAYLAND_DISPLAY=wayland-0 HOME=/tmp/ busybox timeout -t 60 ./opt/aa/aa-supervisor --compat"
    ), b"", false, 90)?;
    let (notes, usb_only) = compat_verdict(&String::from_utf8_lossy(&out))?;
    if running(nbt)? {
        return Err(STOP_FIRST.into());
    }
    // 4. the guide's step 3: / writable only for the copy, then read-only again (the restart does it too)
    println!("  install {AA_DIR} and {PLUGIN}");
    let (code, out) = nbt.run(&format!(
        "mount -o remount,rw / || exit 3; \
         (mkdir -p {PLUGIN} {AA_DIR} && rm -f {PLUGIN}/* {AA_DIR}/* && cd {tmp}/ && \
          cp opt/hmi/data/ro/Plugins/EntryAad/* {PLUGIN}/ && cp opt/aa/* {AA_DIR}/ && \
          chmod 755 {AA_DIR}/entry-aad {AA_DIR}/aa-supervisor {PLUGIN}/libEntryAad.so && \
          touch {AA_DIR}/.installed-by-entryaad {PLUGIN}/.installed-by-entryaad && rm -f {DATA}/update-pending); R=$?; \
         sync; mount -o remount,ro / 2>/dev/null; exit $R"
    ), b"", false)?;
    if code == 3 {
        return Err("The head unit's system could not be made writable. Nothing was written. Restart the head unit and try again.".into());
    }
    if code != 0 {
        return Err(format!("Copy failed ({code}): {}. Restart the head unit, then click Install again.", String::from_utf8_lossy(&out).trim()));
    }
    // 5. read back from the flash
    let (code, out) = nbt.run(&format!("cd / && md5sum -c {tmp}/MD5SUMS"), b"", false)?;
    let oks = String::from_utf8_lossy(&out).lines().filter(|l| l.trim_end().ends_with(": OK")).count();
    if code != 0 || oks != list.len() {
        return Err(format!("Read back: {oks} of {} files are right. Restart the head unit, then click Install again.", list.len()));
    }
    println!("  ok      {} files read back", list.len());
    let _ = nbt.run(&format!("rm -rf {tmp} /tmp/{tar}"), b"", false);
    for n in &notes {
        println!("  note: {n}");
    }
    println!("\nDone. After the restart: iDrive > Media > Android Auto > Start Android Auto (pair the phone by Bluetooth the first time).");
    if usb_only {
        println!("This car cannot do it wirelessly: in that menu tick 'USB cable instead of wireless' before the first Start.");
    }
    Ok(usb_only)
}

/// true when it was removed, false when nothing of it was there (no restart then)
fn uninstall(nbt: &Nbt) -> R<bool> {
    if !nbt.read(&format!("test -e {AA_DIR} && echo EN_HAS; test -e {PLUGIN} && echo EN_HAS"))?.contains("EN_HAS") {
        println!("Android Auto: Not installed: nothing to remove. (Apple CarPlay is removed with Apple CarPlay picked under the Install button.)");
        return Ok(false);
    }
    if running(nbt)? {
        return Err(STOP_FIRST.into());
    }
    let (code, _) = nbt.run(&format!(
        "mount -o remount,rw / || exit 3; rm -rf {PLUGIN} {AA_DIR}; R=$?; sync; mount -o remount,ro / 2>/dev/null; rm -rf {DATA}; exit $R"
    ), b"", false)?;
    if code != 0 || nbt.read(&format!("test -e {AA_DIR} -o -e {PLUGIN} && echo EN_LEFT"))?.contains("EN_LEFT") {
        return Err("Could not remove Android Auto: restart the head unit and try again.".into());
    }
    println!("  removed {AA_DIR}, {PLUGIN} and its settings ({DATA})");
    println!("Uninstalled. Restart the head unit now.");
    Ok(true)
}

/// installed files against the release's MD5SUMS (the archive on this PC), service, guard, last log lines. Reads only.
/// the project's own mark of an installed copy
pub(crate) fn installed(nbt: &Nbt) -> R<bool> {
    Ok(nbt.read(&format!("test -f {AA_DIR}/.installed-by-entryaad && echo EN_MARK"))?.contains("EN_MARK"))
}

fn check(nbt: &Nbt, exe_dir: &PathBuf) -> R<()> {
    let list: Vec<(String, String)> = crate::local_package(exe_dir, &PACKAGE).0
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|d| check_archive(&d).ok())
        .unwrap_or_else(|| FILES.iter().map(|f| (String::new(), f.to_string())).collect());
    let paths = list.iter().map(|(_, p)| format!("/{p}")).collect::<Vec<_>>().join(" ");
    let out = nbt.read(&format!(
        "head -n 1 /etc/version | sed 's/^/EN_SW /'; for f in {paths}; do test -f $f && md5sum $f; done; \
         test -f {AA_DIR}/.installed-by-entryaad && echo EN_MARK; pidof entry-aad aa-supervisor >/dev/null 2>&1 && echo EN_RUNNING; \
         test -f {DATA}/app.disable && echo EN_DISABLED; tail -n 4 {DATA}/service.log 2>/dev/null | sed 's/^/EN_LOG /'"
    ))?;
    let line = |p: &str| out.lines().find_map(|l| l.strip_prefix(p).map(str::trim));
    println!("\nEntryNav2 head unit, software {}", line("EN_SW ").unwrap_or("?"));
    let on_car: Vec<(String, String)> = out.lines().filter_map(|l| {
        let (sum, path) = md5_line(l)?;
        (sum.len() == 32).then(|| (sum.to_ascii_lowercase(), path.trim_start_matches('/').to_string()))
    }).collect();
    if on_car.is_empty() {
        println!("Android Auto: not installed.\n\nTo do:\n  - Android Auto is not installed: click Install on Android Auto in the Apps list.");
        return Ok(());
    }
    let mut todo = Vec::new();
    let known = list.iter().all(|(s, _)| !s.is_empty());
    let same = list.iter().filter(|(s, p)| on_car.iter().any(|(cs, cp)| cp == p && cs == s)).count();
    if known && same == list.len() {
        println!("Android Auto {VERSION}: all {} files as released", list.len());
    } else if known {
        println!("Android Auto: {same} of {} files are those of {VERSION}", list.len());
        todo.push(format!("files differ from {VERSION} (another version, or damaged): click Install"));
    } else {
        println!("Android Auto: {} of {} files there (the release file is not on this PC to compare)", on_car.len(), list.len());
    }
    if !out.contains("EN_MARK") {
        todo.push("not installed the project's way (no .installed-by-entryaad): click Install".into());
    }
    println!("Service running: {}", if out.contains("EN_RUNNING") { "yes" } else { "no" });
    if out.contains("EN_DISABLED") {
        todo.push("iDrive restarted three times with it, so it switched itself off: it comes back by itself at a start 15 minutes later; if it keeps happening, click Remove".into());
    }
    let log: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("EN_LOG ")).collect();
    if !log.is_empty() {
        println!("Last service log lines:");
        log.iter().for_each(|l| println!("  {l}"));
    }
    if todo.is_empty() {
        println!("\nAll good. iDrive > Media > Android Auto > Start Android Auto (tick 'Start automatically' to have it start with iDrive).");
    } else {
        println!("\nTo do:");
        todo.iter().for_each(|t| println!("  - {t}"));
    }
    Ok(())
}

/// Logs ZIP: the project's data folder (logs, update report; settings are plain files there), plus an overview.
fn save_logs(nbt: &Nbt, target: &PathBuf) -> R<()> {
    let names: Vec<String> = nbt.read(&format!("ls -p {DATA}/ 2>/dev/null"))?.split_whitespace().filter(|n| safe_name(n)).map(String::from).collect();
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&crate::privacy::scrub(data)).map_err(|e| e.to_string())
    };
    let mut count = 0;
    for n in &names {
        let (code, data) = nbt.run(&format!("tail -c 4000000 {DATA}/{n}"), b"", false)?;
        if code == 0 {
            add(&format!("{}/{n}", &DATA[1..]), &data)?;
            count += 1;
        }
    }
    let overview = nbt.run(&format!(
        "cat /etc/version; uname -a; df -k /; ls -la {AA_DIR} {PLUGIN} 2>&1; ps 2>/dev/null | grep -e entry-aad -e aa-supervisor -e AppHmi | grep -v grep"
    ), b"", false)?.1;
    add("overview.txt", &overview)?;
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    println!("{}", crate::PRIVACY_NOTE);
    Ok(())
}

pub(crate) fn reboot(nbt: &Nbt) -> R<()> {
    match nbt.run_t("reboot", b"", false, 30) {
        Ok((0, _)) => Ok(println!("The head unit is rebooting.")),
        Err(e) if e.starts_with(LINK) => Ok(println!("The head unit is rebooting (if the screen did not restart within a minute: hold iDrive's on/off button about 30 s).")),
        Ok((c, out)) => Err(format!("reboot failed ({c}): {}", String::from_utf8_lossy(&out).trim())),
        Err(e) => Err(e),
    }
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
            println!("Package EntryNav2 Android Auto {VERSION}, {} package files", list.len());
            let r = install(nbt, &data, &list);
            if r.is_err() {
                let _ = nbt.run(&format!("rm -rf /tmp/{DIR} /tmp/{}", PACKAGE.file), b"", false);
            }
            r?;
            if let Err(e) = reboot_now() {
                println!("\nAndroid Auto is installed. Only the automatic restart did not work ({e}).");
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
            let name = format!("entrynav2-logs-{}.zip", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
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
        let sums: String = FILES.iter().map(|f| format!("{:032x}  {f}\n", 0)).collect();
        let mut t = tar_entry(&format!("{DIR}/"), b'5', b"");
        t.extend(tar_entry(&format!("{DIR}/MD5SUMS"), b'0', sums.as_bytes()));
        for f in FILES {
            t.extend(tar_entry(&format!("{DIR}/{f}"), b'0', b"x"));
        }
        for (n, k, d) in extra {
            t.extend(tar_entry(n, *k, d));
        }
        t.extend([0u8; 1024]);
        t
    }

    #[test]
    fn archive_checks() {
        assert_eq!(check_archive(&archive(&[])).unwrap().len(), 7);
        assert!(check_archive(&archive(&[("etc/passwd", b'0', b"x")])).unwrap_err().contains("outside"));
        assert!(check_archive(&archive(&[(&format!("{DIR}/opt/aa/link"), b'2', b"")])).unwrap_err().contains("link"));
        assert!(check_archive(&archive(&[(&format!("{DIR}/a b"), b'0', b"")])).unwrap_err().contains("odd"));
        let mut cut = archive(&[]);
        cut.truncate(1500);
        assert!(check_archive(&cut).is_err());
    }

    #[test]
    fn md5sums_stay_in_the_two_folders() {
        assert!(sums_list("0123456789abcdef0123456789abcdef  opt/aa/entry-aad\n").is_ok());
        assert_eq!(sums_list("0123456789abcdef0123456789abcdef *opt/aa/entry-aad").unwrap()[0].1, "opt/aa/entry-aad");
        for bad in ["0123456789abcdef0123456789abcdef  etc/shadow", "0123456789abcdef0123456789abcdef  opt/aa/../../etc/x",
                    "0123456789abcdef0123456789abcdef  opt/aax/y", "xyz  opt/aa/entry-aad", "0123456789abcdef0123456789abcdef  opt/aa/$(reboot)"] {
            assert!(sums_list(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn compat_lines() {
        assert!(compat_verdict("@ok|abi|\n@warn|screen|odd\n@info|gps|").unwrap() == (vec!["screen: odd".to_string()], false));
        assert!(compat_verdict("@ok|abi|\n@block|alps|wireless only, USB mode does not use Bluetooth").unwrap().1);
        assert!(compat_verdict("@ok|abi|\n@block|video|panel: layer or surface").unwrap_err().contains("cannot run it"));
        assert!(compat_verdict("@block|alps|something else").is_err());
        assert!(compat_verdict("sh: aa-supervisor: not found").unwrap_err().contains("no answer"));
    }

    /// the real release archive, when it is on this PC (research copy): its sha256 and file list are what this code expects
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/entrynav2").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(crate::sha256_hex(&data), PACKAGE.sha256);
        let list = check_archive(&data).unwrap();
        let names: Vec<&str> = list.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(names, FILES.to_vec());
    }
}
