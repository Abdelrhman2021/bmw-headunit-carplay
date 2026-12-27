//! Wireless CarPlay / Android Auto for the original NBT: the add-on nbt-wireless by aurimelisprojects
//! (https://github.com/aurimelisprojects/nbt-wireless), which uses the car's own Bluetooth and a small USB Wi-Fi adapter.
//! Only the laptop's side is ours: this module puts the files of the author's official release (downloaded on click,
//! sha256 checked) on the head unit as they came, in the places its own start script expects, and takes them off again.
//! CarPlay itself (nbt-android-auto) must be installed first; none of its files are changed.

use crate::{ask, free_kb, official_package, posix_cksum, preflight, q, same, sha256_hex, Entry, Nbt, Opts, Package, LINK, R, RT_DIR};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const VERSION: &str = "2026.12.25";
pub static PACKAGE: Package = Package {
    prefix: "nbt-wireless-v", ext: ".zip", file: "nbt-wireless-v2026.12.25.zip",
    url: "https://github.com/aurimelisprojects/nbt-wireless/releases/download/v2026.12.25/nbt-wireless-v2026.12.25.zip",
    sha256: "54d71c44969eb1c65a31bf462a5a6c4a89fd1d69e4ad979a2ab0ad46037d6035",
    sha_hook: "NBT_TEST_WIRELESS_SHA256", url_hook: "NBT_WIRELESS_URL", what: "nbt-wireless (wireless CarPlay for the NBT)",
};

/// its folder, the animation's folder, "start with the head unit" and the script CarPlay's boot.sh runs then
const HOME: &str = "nbt-wireless";
const ANIM: &str = "langas";
const AUTO: &str = "trace-cluster";
const RUN: &str = "cluster-trace.sh";
/// how its own cluster-trace.sh is told from somebody else's
const MARK: &str = "nbt-wireless-launcher";
/// the CarPlay versions this release starts with (HOSTS in its wireless.sh and install.py): next to any other it does nothing
const HOSTS: [&str; 3] = ["2026.12.14.44", "2026.12.14.48", "2026.12.14"];
const NEED_KB: u64 = 70 * 1024; // the animation (~14 MB) lies next to the old one during an update

/// in the release -> in its folder, mode
const FILES: [(&str, &str, &str); 12] = [
    ("src/controller/wireless.sh", "wireless.sh", "700"), ("src/controller/bmw_iap.sh", "bmw_iap.sh", "700"),
    ("src/controller/VERSION", "version", "644"), ("build/btlink", "btlink", "700"), ("build/nbtwifi", "nbtwifi", "700"),
    ("build/rtw8821a_fw.bin", "rtw8821a_fw.bin", "600"),
    ("build/LICENCE.rtlwifi_firmware.txt", "LICENCE.rtlwifi_firmware.txt", "644"),
    ("build/shim/libusbdi.so.2", "shim/libusbdi.so.2", "755"), ("build/nbtwifi-aa", "nbtwifi-aa", "700"),
    ("build/aashim/libusbdi.so.2", "aashim/libusbdi.so.2", "755"), ("build/aabt", "aabt", "700"),
    ("build/touchpad", "touchpad/touchpad", "700"),
];
const ANIM_FILES: [(&str, &str, &str); 4] = [
    ("build/langas", "langas", "700"), ("build/langas-lt.bin", "langas-lt.bin", "644"),
    ("build/langas-en.bin", "langas-en.bin", "644"), ("src/controller/VERSION", "version", "644"),
];

fn at(name: &str) -> R<String> {
    q(&format!("{RT_DIR}/{name}"))
}

/// one of HOSTS, also with a label behind it (2026.12.14-W12203)
fn host_ok(version: &str) -> bool {
    HOSTS.iter().any(|h| version.trim().strip_prefix(h).is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '+'])))
}

/// its own words when it does not start next to the CarPlay version that runs, and what to do
fn other_carplay(out: &str) -> Option<String> {
    let l = out.lines().find(|l| l.contains("NOT STARTED"))?;
    Some(format!("{}. Click Install at \"CarPlay + Android Auto\" for the version this app brings, restart the head unit, then click the same button again.", l.trim()))
}

fn is_mac(s: &str) -> bool {
    s.len() == 17 && s.bytes().enumerate().all(|(i, b)| if i % 3 == 2 { b == b':' } else { b.is_ascii_hexdigit() })
}

/// Bluetooth addresses never land in the history file or a support zip: only their ends stay
fn hide_macs(text: &str) -> String {
    let b = text.as_bytes();
    let (mut out, mut i, mut from) = (String::new(), 0, 0);
    while i + 17 <= b.len() {
        if b[i..i + 17].is_ascii() && is_mac(&text[i..i + 17]) {
            out.push_str(&text[from..i + 2]);
            out.push_str(":..:");
            out.push_str(&text[i + 15..i + 17]);
            i += 17;
            from = i;
        } else {
            i += 1;
        }
    }
    out + &text[from..]
}

/// a value of its settings file (KEY=value or KEY='value')
fn conf(text: &str, key: &str) -> Option<String> {
    let v = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?.trim().trim_matches('\'');
    (!v.is_empty()).then(|| v.to_string())
}

fn random<const N: usize>() -> R<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("Windows gave no random numbers: {e}"))?;
    Ok(b)
}

/// Its settings: the Wi-Fi name and password are made once per car and kept; every phone on the car's Bluetooth may connect.
fn settings(old: &str, phone: &str, car: &str) -> R<String> {
    // 64 characters: every random byte counts the same
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
    let word = |v: &String| v.bytes().all(|b| SET.contains(&b));
    let ssid = match conf(old, "SSID").filter(|v| v.starts_with("nbt-wireless-") && v.len() < 32 && word(v)) {
        Some(v) => v,
        None => {
            let b = random::<2>()?;
            format!("nbt-wireless-{:02X}{:02X}", b[0], b[1])
        }
    };
    let pass = match conf(old, "PASS").filter(|v| (16..=63).contains(&v.len()) && word(v)) {
        Some(v) => v,
        None => random::<24>()?.iter().map(|x| SET[(x & 63) as usize] as char).collect(),
    };
    let phone = if is_mac(phone) { phone.to_uppercase() } else { "00:00:00:00:00:00".into() }; // no iPhone known: never connects
    let mut s = format!("PHONE={phone}\nCAR={}\nSSID={ssid}\nPASS={pass}\nCHANNEL=36\nSTATE={RT_DIR}/{HOME}/state\n", car.to_uppercase());
    if let Some(a) = conf(old, "ANDROID").filter(|a| a == "no" || is_mac(a)) {
        s += &format!("ANDROID={a}\n");
    }
    Ok(s + "ANYPHONE=1\n")
}

/// the release's files as entries under `folder`, with the sha256 list its author's tools read
fn entries(files: &[(String, Vec<u8>)], list: &[(&str, &str, &str)], folder: &str, extra: Option<(&str, String)>) -> R<Vec<Entry>> {
    let mut all: BTreeMap<String, (Vec<u8>, String)> = BTreeMap::new();
    for (from, name, mode) in list {
        let data = files.iter().find(|(n, _)| n == from).map(|(_, d)| d.clone())
            .ok_or_else(|| format!("Payload damaged: {from} is not in {}.", PACKAGE.file))?;
        all.insert(name.to_string(), (data, mode.to_string()));
    }
    if let Some((name, text)) = extra {
        all.insert(name.into(), (text.into_bytes(), "600".into()));
    }
    let sums: String = all.iter().map(|(n, (d, _))| format!("{}  {n}\n", sha256_hex(d))).collect();
    all.insert("sha256".into(), (sums.into_bytes(), "600".into()));
    Ok(all.into_iter().map(|(n, (data, mode))| Entry { path: format!("{RT_DIR}/{folder}/{n}"), mode, data }).collect())
}

// ---------------------------------------------------------------------------------------------------------------
// what is on the head unit

pub struct State {
    version: String,
    auto: bool,
    gave_up: bool,
    /// a phone has connected without a cable on this NBT
    worked: bool,
    running: bool,
}

/// None: not installed (a half-made installation counts as none)
pub fn state(nbt: &Nbt) -> R<Option<State>> {
    let h = at(HOME)?;
    let out = nbt.read(&format!(
        "echo V `cat {h}/version 2>/dev/null`; test -f {} && echo AUTO; test -f {h}/gave-up && echo GAVEUP; test -s {h}/known-phones && echo WORKED; \
         cat /fs/ram3/nbt-wl/log /fs/ram3/nbt-wl/log.prev 2>/dev/null | grep -q -e 'iPhone connected' -e 'the phone answered' && echo WORKED; \
         pidin ar 2>/dev/null | grep -q 'wireless[.]sh run' && echo RUNNING", at(AUTO)?))?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    let version = out.lines().find_map(|l| l.strip_prefix("V ")).unwrap_or("").trim().trim_start_matches('v').to_string();
    Ok((!version.is_empty()).then(|| State { version, auto: has("AUTO"), gave_up: has("GAVEUP"), worked: has("WORKED"), running: has("RUNNING") }))
}

impl State {
    pub fn line(&self) -> String {
        format!("{}, {}, {}", self.version, if self.running { "running" } else { "not running" },
            if self.auto { "starts with the car" } else { "does not start with the car" })
    }
    pub fn todo(&self) -> Option<&'static str> {
        self.gave_up.then_some("wireless CarPlay switched itself off, because the head unit restarted twice shortly after it started: use the cable, \
            and Remove it if this comes back")
    }
}

fn installed(nbt: &Nbt) -> R<State> {
    state(nbt)?.ok_or_else(|| "Wireless CarPlay is not installed: click Install on its row first. Nothing was changed.".into())
}

/// its launcher's place is free or its own: somebody else's file there is never touched
fn place_free(nbt: &Nbt) -> R<()> {
    let run = at(RUN)?;
    let out = nbt.read(&format!("test -e {run} && echo RUN; grep -q {MARK} {run} 2>/dev/null && echo OURS; test -e {} && echo AUTO", at(AUTO)?))?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    if (has("RUN") || has("AUTO")) && !has("OURS") {
        return Err("Another add-on already uses the place wireless CarPlay starts from (cluster-trace.sh). Nothing was changed. Remove that add-on first, or use CarPlay with the cable.".into());
    }
    Ok(())
}

/// every file still as it was written, by its own sha256 list
fn intact(nbt: &Nbt) -> R<()> {
    let list = nbt.read(&format!("cat {}/sha256 2>/dev/null", at(HOME)?))?;
    let mut n = 0;
    for (sum, name) in list.lines().filter_map(|l| l.split_once("  ")) {
        n += 1;
        if sha256_hex(&nbt.run(&format!("cat {}", at(&format!("{HOME}/{name}"))?), b"", false)?.1) != sum {
            return Err(format!("A wireless CarPlay file on the head unit is damaged ({name}): click Install on its row again."));
        }
    }
    if n < FILES.len() {
        return Err("Wireless CarPlay is not completely installed: click Install on its row again.".into());
    }
    Ok(())
}

/// the programs that stay in the background: ended by their own pid files, only if the pid is still theirs
fn stop_helpers() -> String {
    [("langas", "/fs/ram3/nbt-aa-langas.pid"), ("touchpad", "/fs/ram3/nbt-touchpad.pid")].iter()
        .map(|(name, pid)| format!("if [ -f {pid} ]; then read p < {pid}; case \"`pidin -p $p ar 2>/dev/null`\" in *{name}*) kill $p;; esac; rm -f {pid}; fi; "))
        .collect::<String>() + "rm -f /fs/ram3/nbt-aa-langas"
}

/// Off: no start with the car any more, and the running program ended (it gives the Bluetooth and the iPod program back itself).
pub fn stop(nbt: &Nbt) -> R<()> {
    let h = at(HOME)?;
    nbt.run(&format!("grep -q {MARK} {} 2>/dev/null && rm -f {}", at(RUN)?, at(AUTO)?), b"", false)?;
    let (_, out) = nbt.run_t(&format!("test -f {h}/wireless.sh && sh {h}/wireless.sh stop 2>&1; {}", stop_helpers()), b"", false, 260)?;
    if String::from_utf8_lossy(&out).contains("DID NOT STOP") || state(nbt)?.is_some_and(|s| s.running) {
        return Err("Wireless CarPlay does not stop. It no longer starts with the car: restart the head unit, wait 3 minutes, then click the same button again.".into());
    }
    Ok(())
}

/// the NBT has no "sync"; its disk writes everything out about every 10 seconds
fn settle() {
    println!("Waiting 12 seconds until the head unit has written everything ...");
    std::thread::sleep(Duration::from_secs(12));
}

// ---------------------------------------------------------------------------------------------------------------
// a copy of the CarPlay folder on the laptop before anything is written, compared again after Remove

type Files = BTreeMap<String, (u32, usize)>;

/// name -> (cksum, size) of every file in a tar; Err when it was cut short
fn tar_files(tar: &[u8]) -> R<Files> {
    let bad = || "The copy of the CarPlay folder came back damaged: try again.".to_string();
    let text = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string();
    let (mut out, mut at) = (BTreeMap::new(), 0);
    loop {
        let head = tar.get(at..at + 512).ok_or_else(bad)?;
        if head.iter().all(|b| *b == 0) {
            return Ok(out);
        }
        let size = usize::from_str_radix(&text(&head[124..136]), 8).map_err(|_| bad())?;
        let data = tar.get(at + 512..at + 512 + size).ok_or_else(bad)?;
        let mut name = text(&head[..100]);
        if &head[257..263] == b"ustar\0" && head[345] != 0 {
            name = format!("{}/{name}", text(&head[345..500]));
        }
        match head[156] {
            b'0' | 0 => {
                out.insert(name, (posix_cksum(data), size));
            }
            b'1' | b'2' => {
                let to = text(&head[157..257]);
                out.insert(name, (posix_cksum(to.as_bytes()), to.len()));
            }
            _ => {}
        }
        at += 512 + size.div_ceil(512) * 512;
    }
}

/// the CarPlay folder without logs and without wireless CarPlay's own files
fn carplay_tar(nbt: &Nbt) -> R<Vec<u8>> {
    let tar = nbt.run_t(&format!(
        "export LD_LIBRARY_PATH=/lib:/usr/lib:/opt/sys/lib:/opt/conn/lib; cd {} && tar -cf - `ls -a | grep -v -e '^[.][.]*$' -e '^logs' -e '^freeze-' \
         -e '^snapshots$' -e '^{HOME}' -e '^{ANIM}' -e '^{AUTO}$' -e '^cluster-trace'` 2>/dev/null", q(RT_DIR)?), b"", false, 600)?.1;
    if !tar_files(&tar)?.contains_key("slot") {
        return Err("The CarPlay folder could not be copied to this laptop.".into());
    }
    Ok(tar)
}

/// the newest copy of this same car (its own Bluetooth address): a laptop that does several cars never mixes them up
fn newest_backup(dir: &Path, now: &Files) -> Option<Files> {
    let car = now.get("bt-own-addr")?;
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "tar")).collect();
    found.sort();
    found.iter().rev().filter_map(|p| tar_files(&std::fs::read(p).ok()?).ok()).find(|f| f.get("bt-own-addr") == Some(car))
}

/// Its author's own installer writes its version into the text iDrive shows for CarPlay: taken out again, nothing else changes
fn clean_label(nbt: &Nbt) -> R<()> {
    for s in ['a', 'b'] {
        let path = format!("{RT_DIR}/slot-{s}/version");
        let old = nbt.read(&format!("cat {} 2>/dev/null", q(&path)?))?;
        let new = without_label(&old);
        if new != old {
            nbt.put(&Entry { path, mode: "644".into(), data: new.into_bytes() })?;
        }
    }
    Ok(())
}

/// 2026.12.14-W12203 -> 2026.12.14
fn without_label(v: &str) -> String {
    if let Some((base, rest)) = v.split_once("-W") {
        let n = rest.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0 && base.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return format!("{base}{}", &rest[n..]);
        }
    }
    v.to_string()
}

// ---------------------------------------------------------------------------------------------------------------
// the four buttons

pub fn install(o: &Opts, nbt: &Nbt) -> R<()> {
    let zip = official_package(&o.exe_dir, &PACKAGE)?;
    let files = crate::extras::zip_files(&std::fs::read(&zip).map_err(|e| format!("cannot read {}: {e}", zip.display()))?, PACKAGE.file)?;
    let run = files.iter().find(|(n, _)| n == "src/controller/cluster-trace.sh").map(|(_, d)| d.clone())
        .filter(|d| String::from_utf8_lossy(d).contains(MARK)).ok_or_else(|| format!("Payload damaged: its start script is not in {}.", PACKAGE.file))?;
    preflight(nbt, false)?;
    // everything that must be right first; reads only
    let rt = q(RT_DIR)?;
    let out = nbt.read(&format!(
        "S=`sed 1q {rt}/slot 2>/dev/null`; test -f {rt}/slot-$S/boot.sh && echo CARPLAY; echo HOST `sed 1q {rt}/slot-$S/version 2>/dev/null`; \
         pidin ar 2>/dev/null | grep -q '/[n]btwifi-aa ' && echo AARUNS; grep -q 'cluster-trace[.]sh' {rt}/slot-$S/boot.sh 2>/dev/null && echo HOOK; \
         test -f {rt}/disabled && echo DISABLED; echo CAR `cat {rt}/bt-own-addr 2>/dev/null`; echo PHONE `cat {rt}/bt-user 2>/dev/null`; \
         echo DISK `df -k {rt} 2>/dev/null | tail -1`; LD_LIBRARY_PATH=/lib:/usr/lib:/opt/sys/lib /usr/sbin/usb 2>/dev/null | grep -q -i 0x2357 && echo ADAPTER"))?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    let word = |k: &str| out.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").split_whitespace().next().unwrap_or("").to_string();
    if !has("CARPLAY") {
        return Err("CarPlay is not installed yet. Install \"CarPlay + Android Auto\" first and get it working with the cable. Nothing was changed.".into());
    }
    if !has("HOOK") || has("DISABLED") {
        return Err("This CarPlay cannot start wireless CarPlay (an older version, or switched off): click Install at \"CarPlay + Android Auto\" once more, then try again. Nothing was changed.".into());
    }
    // before the first write, as its author's installer does: an older wireless version that works stays in place
    let host = word("HOST ");
    if !host_ok(&host) {
        return Err(format!("Wireless works only with CarPlay {} (this app brings that one), {} and {}, and this head unit has {}. Click Install at \"CarPlay + Android Auto\", \
            restart the head unit, then click Install here again. Nothing was changed.", HOSTS[2], HOSTS[0], HOSTS[1], if host.is_empty() { "an unknown version" } else { &host }));
    }
    if has("AARUNS") {
        return Err("Android Auto is running without the cable: stopped now, the car's Bluetooth may take no phone until a restart. Switch Bluetooth off on the Android phone, \
            wait until Android Auto has gone from the car's screen, then click Install again. Nothing was changed.".into());
    }
    place_free(nbt)?;
    if !word("DISK ").starts_with("/dev/sda") {
        return Err("The CarPlay folder is not on this head unit's own disk as wireless CarPlay needs it. Nothing was changed.".into());
    }
    match free_kb(nbt) {
        Some(k) if k >= NEED_KB => {}
        k => return Err(format!("Not enough free space on the head unit: {} MB, 70 MB needed. Nothing was changed.", k.unwrap_or(0) / 1024)),
    }
    let car = word("CAR ");
    if !is_mac(&car) {
        return Err("CarPlay does not know the car's own Bluetooth address yet. In the car: iDrive > CarPlay / Android Auto settings > switch \"Maintain Bluetooth\" off, \
            restart the head unit, wait 1 minute, then click Install here again. Nothing was changed.".into());
    }
    println!("  ok      CarPlay, free space, the car's Bluetooth address");
    println!("  {}", if has("ADAPTER") { "ok      USB Wi-Fi adapter" } else { "later   USB Wi-Fi adapter: not plugged in yet" });
    println!("\nExperimental: its author counts more than 10 cars where it works. It runs its own programs on the head unit; a fault can restart the head unit, also while driving,\n\
        and in the worst case leave it unusable. No warranty, own risk. Never install or try it while driving.");
    if !o.yes && !ask("Type yes to go on: ").trim().eq_ignore_ascii_case("yes") {
        return Err("Cancelled. Nothing was changed.".into());
    }
    // the copy on this laptop, before the first write
    let tar = carplay_tar(nbt).map_err(|e| format!("{e} Nothing was changed."))?;
    let dir = o.exe_dir.join("wireless-backups");
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let copy = dir.join(format!("carplay-{secs}.tar"));
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&copy, &tar)).map_err(|e| format!("cannot write {}: {e}. Nothing was changed.", copy.display()))?;
    println!("Copy of the CarPlay folder: {}", copy.display());

    stop(nbt)?;
    let (h, new, old) = (at(HOME)?, at(&format!("{HOME}.new"))?, at(&format!("{HOME}.old"))?);
    let (a, anew, aold) = (at(ANIM)?, at(&format!("{ANIM}.new"))?, at(&format!("{ANIM}.old"))?);
    // an installation that broke off: the old one goes back to its place, the half one goes
    nbt.run(&format!("test -d {h} || {{ test -d {old} && mv {old} {h}; }}; test -d {a} || {{ test -d {aold} && mv {aold} {a}; }}; rm -rf {new} {old} {anew} {aold}; \
        mkdir -p {new}/shim {new}/aashim {new}/touchpad {anew} && chmod 700 {new} {new}/touchpad && chmod 755 {new}/shim {new}/aashim {anew}"), b"", true)?;
    let settings = settings(&nbt.read(&format!("cat {h}/conf 2>/dev/null"))?, &word("PHONE "), &car)?;
    let mut all = entries(&files, &FILES, &format!("{HOME}.new"), Some(("conf", settings)))?;
    all.extend(entries(&files, &ANIM_FILES, &format!("{ANIM}.new"), None)?);
    for e in &all {
        println!("  copy {} ({} KB)", crate::name_of(&e.path), e.data.len().div_ceil(1024));
        nbt.upload(&e.path, &e.data)?;
    }
    nbt.finalize(&all.iter().collect::<Vec<_>>())?;
    // kept from an earlier version: the pairing, its logs, the phones that worked, what it learned about Android phones that
    // do not ask by themselves (aa-nudge, since 2026.12.25), the owner's two switches
    nbt.run(&format!("if [ -d {h}/state ]; then cp -Rp {h}/state {new}/; else mkdir {new}/state; fi && chmod 700 {new}/state"), b"", true)?;
    nbt.run(&format!("test -d {h}/logs && cp -Rp {h}/logs {new}/; for f in last-phone known-phones aa-nudge touchpad/on; do test -f {h}/$f && cp -p {h}/$f {new}/$f; done; \
        test -f {a}/isjungta && : > {anew}/isjungta"), b"", false)?;
    // into place: the old folders move aside and only go once the new ones are there
    nbt.run(&format!("{{ test ! -d {h} || mv {h} {old}; }} && mv {new} {h} && {{ test ! -d {a} || mv {a} {aold}; }} && mv {anew} {a}"), b"", true)?;
    let run = Entry { path: format!("{RT_DIR}/{RUN}"), mode: "700".into(), data: run };
    nbt.put(&run)?;
    for e in &mut all {
        e.path = e.path.replacen(".new/", "/", 1);
    }
    all.push(run);
    let sums = nbt.sums(&all.iter().map(|e| e.path.as_str()).collect::<Vec<_>>())?;
    if let Some(e) = all.iter().find(|e| !same(&sums, e)) {
        return Err(format!("Read-back mismatch: {}. It does not start with the car; click Install again.", e.path));
    }
    nbt.run(&format!("rm -rf {old} {aold}"), b"", true)?;
    clean_label(nbt)?;
    settle();
    println!("wireless installed {VERSION}: {} files, read back and right. It does not start with the car yet.", all.len());
    println!("Next: phone paired with the car's Bluetooth, phone cable out, the USB Wi-Fi adapter into that port, then click Try it now.");
    Ok(())
}

/// "Try it now": runs until the head unit restarts
pub fn start(nbt: &Nbt) -> R<()> {
    installed(nbt)?;
    intact(nbt)?;
    let (h, a) = (at(HOME)?, at(ANIM)?);
    // "if", not "test && langas &": there the head unit's shell (pdksh) keeps a waiting copy of itself on the SSH channel until langas ends
    nbt.run(&format!("trap '' 1; if test -x {a}/langas && test ! -f {a}/isjungta; then LD_LIBRARY_PATH=/lib:/usr/lib {a}/langas {a} </dev/null >/dev/null 2>&1 & fi; \
        sh {h}/wireless.sh start 2>&1"), b"", true).map_err(|e| other_carplay(&e).unwrap_or(e))?;
    std::thread::sleep(Duration::from_secs(3));
    let status = nbt.read(&format!("sh {h}/wireless.sh status 2>&1"))?;
    println!("{}", hide_macs(status.trim()));
    if !status.contains("running (") {
        return Err("Wireless CarPlay did not start. Take the adapter out, click Reboot head unit, wait 3 minutes, adapter in, then click Try it now. Again? Use the cable and click Remove on its row.".into());
    }
    println!("wireless started. Phone unlocked and on the car's Bluetooth: CarPlay comes up by itself, the first time in a minute or two (allow it on the phone).");
    println!("It worked? Then click Start with car. An Android phone that stays silent: wait a minute, the NBT connects its Bluetooth anew by itself. The car's screen asks for coding? Set BTAS_IAP = aktiv in HU_NBT.");
    Ok(())
}

/// "Start with car": only once a phone has connected on this NBT, so a fault never comes back at every start
pub fn enable(nbt: &Nbt) -> R<()> {
    let s = installed(nbt)?;
    if !s.worked {
        return Err("No phone has connected without a cable on this head unit yet. Click Try it now first, and this when it worked. Nothing was changed.".into());
    }
    intact(nbt)?;
    place_free(nbt)?;
    let h = at(HOME)?;
    // it would stay silent at every start (a version before 2026.12.25 does not know "host" and has no such limit)
    if let Some(e) = other_carplay(&String::from_utf8_lossy(&nbt.run(&format!("sh {h}/wireless.sh host 2>&1"), b"", false)?.1)) {
        return Err(e);
    }
    nbt.run(&format!("test -f {} && rm -f {h}/gave-up && echo 0 > {h}/starts && echo v{} > {}", at(RUN)?, s.version, at(AUTO)?), b"", true)?;
    settle();
    println!("wireless starts with the car from now on. If the head unit restarts twice within 3 minutes of a start, it switches itself off.");
    Ok(())
}

pub fn remove(o: &Opts, nbt: &Nbt) -> R<()> {
    let names = [HOME, "nbt-wireless.new", "nbt-wireless.old", ANIM, "langas.new", "langas.old"];
    let folders = names.iter().map(|n| at(n)).collect::<R<Vec<_>>>()?.join(" ");
    let (run, auto) = (at(RUN)?, at(AUTO)?);
    if !nbt.read(&format!("for d in {folders}; do test -e $d && echo THERE; done; grep -q {MARK} {run} 2>/dev/null && echo THERE"))?.contains("THERE") {
        println!("Wireless CarPlay is not installed: nothing to remove.");
        return Ok(());
    }
    place_free(nbt)?;
    stop(nbt)?;
    if nbt.read(&format!("rm -f {auto} {run}; rm -rf {folders}; for d in {folders} {auto} {run}; do test -e $d && echo LEFT; done"))?.contains("LEFT") {
        return Err("Some wireless CarPlay files could not be removed: restart the head unit and click Remove again.".into());
    }
    clean_label(nbt)?;
    settle();
    println!("wireless removed. CarPlay with the cable stays. If the phone has trouble with the car's Bluetooth now, restart the head unit once.");
    // told, never a failure: everything of it is off already
    let now = match carplay_tar(nbt).and_then(|t| tar_files(&t)) {
        Ok(n) => n,
        Err(e) if e.starts_with(LINK) => return Ok(()),
        Err(_) => {
            println!("The CarPlay folder could not be compared with the copy on this laptop.");
            return Ok(());
        }
    };
    match newest_backup(&o.exe_dir.join("wireless-backups"), &now) {
        None => println!("No copy of this car's CarPlay folder on this laptop to compare with."),
        Some(before) => {
            let mut other: Vec<&str> = before.iter().filter(|(n, s)| now.get(*n) != Some(*s)).map(|(n, _)| n.as_str()).collect();
            other.extend(now.keys().filter(|n| !before.contains_key(*n)).map(|n| n.as_str()));
            if other.is_empty() {
                println!("All {} CarPlay files are exactly as before.", now.len());
            } else {
                println!("Different from before (CarPlay saves its own settings and pairing; an update changes its files): {}", other.join(", "));
            }
        }
    }
    Ok(())
}

/// for Save logs: its logs without the Wi-Fi password and without whole Bluetooth addresses
pub fn logs(nbt: &Nbt) -> R<Vec<(String, Vec<u8>)>> {
    if state(nbt)?.is_none() {
        return Ok(Vec::new());
    }
    let h = at(HOME)?;
    let pass = conf(&nbt.read(&format!("cat {h}/conf 2>/dev/null"))?, "PASS");
    let ram = ["nbt-wl/log", "nbt-wl/log.prev", "nbt-wl/wifi.log", "nbt-wl/wifi.prev", "nbt-wl/bt.log", "nbt-wl/aabt.log", "nbt-bmw/log", "nbt-aa-langas.log"];
    let mut out = Vec::new();
    for (name, path) in ram.map(|n| (n, format!("/fs/ram3/{n}"))).into_iter()
        .chain(["version", "gave-up", "starts"].map(|n| (n, format!("{RT_DIR}/{HOME}/{n}")))) {
        let mut text = nbt.read(&format!("cat {path} 2>/dev/null"))?;
        if let Some(p) = &pass {
            text = text.replace(p, "***");
        }
        if !text.is_empty() {
            out.push((format!("wireless/{name}"), hide_macs(&text).into_bytes()));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_hidden() {
        assert_eq!(hide_macs("a 00:11:22:33:44:55, é aa:bb:cc:dd:ee:FF"), "a 00:..:55, é aa:..:FF");
        assert_eq!(hide_macs("12:30:45 no address"), "12:30:45 no address");
    }

    #[test]
    fn settings_keep_the_wifi_of_an_update() {
        let car = "00:11:22:33:44:5a";
        let first = settings("", "", car).unwrap();
        assert!(first.starts_with("PHONE=00:00:00:00:00:00\nCAR=00:11:22:33:44:5A\nSSID=nbt-wireless-"));
        assert_eq!(conf(&first, "PASS").unwrap().len(), 24);
        assert_eq!(settings(&first, "", car).unwrap(), first);
        assert_ne!(settings("", "", car).unwrap(), first);
        // its script runs this file: nothing odd from the head unit gets into it
        assert!(!settings("PASS='aaaaaaaaaaaaaaaaaa;reboot'\nANDROID=$(x)\n", "", car).unwrap().contains(['$', ';']));
    }

    /// `pidin ar` also lists the shell that runs the command, with its whole text: a search for a program must not find itself (issue 59)
    #[test]
    fn a_process_search_does_not_find_itself() {
        let src = include_str!("wireless.rs");
        let mut n = 0;
        for (at, _) in src.match_indices(concat!("pidin ar 2>/dev/null | ", "grep -q '")) {
            let word = src[at..].split('\'').nth(1).unwrap();
            assert!(word.contains('['), "{word}");
            n += 1;
        }
        assert_eq!(n, 2);
    }

    #[test]
    fn carplay_versions_it_starts_with() {
        for v in ["2026.12.14", "2026.12.14\n", "2026.12.14-W12203", "2026.12.14.44", "2026.12.14.48-W12203-be19f03", "2026.12.14.48+1"] {
            assert!(host_ok(v), "{v}");
        }
        for v in ["", "2026.12.1", "2026.12.140", "2026.12.14.4", "2026.12.14.49", "2026.12.24.51", "2026.12.08", "test-1"] {
            assert!(!host_ok(v), "{v}");
        }
        assert!(other_carplay("x\nNOT STARTED: works only with 1, this is 2\n").unwrap().starts_with("NOT STARTED: works only with 1, this is 2. Click Install"));
        assert!(other_carplay("wireless.sh start|stop|status|auto").is_none());
    }

    /// the real release zip, when it is on this PC (research copy): its sha256, its files and its CarPlay versions are what this code expects
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/nbt-wireless").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(sha256_hex(&data), PACKAGE.sha256);
        let files = crate::extras::zip_files(&data, PACKAGE.file).unwrap();
        let text = |n: &str| String::from_utf8_lossy(&files.iter().find(|(f, _)| f == n).unwrap().1).into_owned();
        for (from, ..) in FILES.iter().chain(&ANIM_FILES) {
            assert!(files.iter().any(|(n, _)| n == from), "{from}");
        }
        assert!(text("src/controller/wireless.sh").contains(&format!("\nHOSTS=\"{}\"\n", HOSTS.join(" "))));
        assert_eq!(text("src/controller/VERSION").trim().trim_start_matches('v'), VERSION);
        assert!(text("src/controller/cluster-trace.sh").contains(MARK));
    }

    #[test]
    fn label_of_the_authors_installer() {
        assert_eq!(without_label("2026.12.14-W12203\n"), "2026.12.14\n");
        assert_eq!(without_label("2026.12.14.48-W12203-be19f03\n"), "2026.12.14.48-be19f03\n");
        assert_eq!(without_label("2026.12.14\n"), "2026.12.14\n");
        assert_eq!(without_label("test-W1"), "test-W1");
    }

    #[test]
    fn a_cut_tar_is_no_backup() {
        let mut tar = vec![0u8; 512];
        tar[..4].copy_from_slice(b"slot");
        tar[124..135].copy_from_slice(b"00000000002");
        tar[156] = b'0';
        tar.extend_from_slice(b"a\n");
        tar.resize(2048, 0);
        assert_eq!(tar_files(&tar).unwrap()["slot"], (posix_cksum(b"a\n"), 2));
        assert!(tar_files(&tar[..1024]).is_err() && tar_files(&tar[..513]).is_err() && tar_files(b"").is_err());
    }
}
