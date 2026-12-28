//! NBT EVO (iDrive 5 / 6): Android Auto, NBT-AAD by nanaisu (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto,
//! PolyForm Noncommercial 1.0.0). Its official release package (.nbtpkg: a zip whose manifest.json lists every file's sha256)
//! is downloaded and checked, never changed and never bundled. The files go where the author's install guide and manifest
//! put them (/opt/aa, the iDrive plugin folder NbtAad), the old ones are moved aside, never overwritten while in use, the
//! daemon's own firewall tool (nbt-aad --pf-install) adds the Android Auto rules (without them the daemon switches the head
//! unit's firewall off while it runs), and iDrive restarts. Android Auto uses CarPlay's Wi-Fi: CarPlay must already work.
//! Only one of CarPlay Advanced Settings and Android Auto at a time: both hook the cluster and the HUD and were never tested
//! together (st1ng's README says so), so each install refuses while the other is on the head unit.
//! Every command is a fixed text: nothing typed or read from the car goes into one.
use crate::{ask, official_package, posix_cksum, Nbt, Opts, Package, LINK, R};
use std::io::{Read, Write};
use std::path::PathBuf;

pub const VERSION: &str = "1.9.134";
pub const PACKAGE: Package = Package {
    prefix: "com.github.sq00ky.android-auto-",
    ext: ".nbtpkg",
    file: "com.github.sq00ky.android-auto-1.9.134.nbtpkg",
    url: "https://github.com/Sq00ky/Supra-iDrive6-Android-Auto/releases/download/v1.9.134/com.github.sq00ky.android-auto-1.9.134.nbtpkg",
    sha256: "7d3238d7ca7259cd8eaf420bfd44aba3d7dd672e8796ffd3329f089b3a8ed84e",
    sha_hook: "NBT_TEST_EVOAA_SHA256",
    url_hook: "NBT_EVOAA_URL",
    what: "Android Auto package (NBT EVO, NBT-AAD)",
};
const APP: &str = "/opt/aa";
pub(crate) const PLUGIN: &str = "/opt/hmi/ID5/data/ro/Plugins/NbtAad";
/// the upload folder on the writable partition (as CarPlay Advanced's installer uses it)
const UPLOAD: &str = "/fs/sda1/opt/nbt-aad-upload";
const BINS: [&str; 2] = ["nbt-aad", "kombi-player"];
const PLUGIN_FILES: [&str; 5] = ["NbtAad.manifest", "NbtAad.xml", "NbtAad_ALL_Images.zip", "NbtAad_ALL_Texts.zip", "libNbtAad.so"];
const LOGS: [&str; 3] = ["/dev/shmem/nbt-aad.log", "/dev/shmem/nbt-aad-app.log", "/dev/shmem/nbt-aad-pf_aa.out"];
/// CarPlay's Wi-Fi settings: Android Auto offers the phone that network
const CARPLAY_CFG: &str = "/var/opt/conn/carplay";
const RUNNING: &str = "The link dropped while the head unit was installing. It finishes by itself: wait 2 minutes, then click Check";

/// the package's files: (name, data), binaries first, then the five plugin files, each matching the manifest's sha256
pub(crate) fn read_package(data: &[u8]) -> R<Vec<(String, Vec<u8>)>> {
    let bad = |what: String| format!("Payload damaged: the Android Auto package {what}. Nothing was sent to the car.");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| bad(format!("is not a zip ({e})")))?;
    let mut get = |name: &str| -> R<Vec<u8>> {
        let mut f = z.by_name(name).map_err(|_| bad(format!("has no {name}")))?;
        let mut d = Vec::new();
        f.read_to_end(&mut d).map_err(|e| bad(format!("cannot be read ({e})")))?;
        Ok(d)
    };
    let manifest: serde_json::Value = serde_json::from_slice(&get("manifest.json")?).map_err(|_| bad("has an unreadable manifest".into()))?;
    let want = |path: &str| {
        manifest["contents"].as_array().and_then(|c| c.iter().find(|e| e["path"] == path)).and_then(|e| e["sha256"].as_str()).map(str::to_string)
    };
    let mut files = Vec::new();
    for (name, path) in BINS.iter().map(|n| (*n, format!("payload/{n}"))).chain(PLUGIN_FILES.iter().map(|n| (*n, format!("payload/plugin/{n}")))) {
        let d = get(&path)?;
        if d.is_empty() || want(&path).as_deref() != Some(crate::sha256_hex(&d).as_str()) {
            return Err(bad(format!("does not match its own list ({path})")));
        }
        files.push((name.to_string(), d));
    }
    Ok(files)
}

/// What is on the head unit (reads only)
#[derive(Default, Debug, PartialEq)]
struct State {
    aa: bool,            // any part of Android Auto (the daemon or the iDrive plugin)
    same: bool,          // every file of it is this release's
    cpa: bool,           // CarPlay Advanced Settings is installed
    carplay_sw: bool,    // the head unit's software has CarPlay
    carplay_wifi: bool,  // CarPlay's Wi-Fi settings exist (CarPlay was set up)
}

fn state(nbt: &Nbt, on: &str, files: Option<&[(String, Vec<u8>)]>) -> R<State> {
    let out = nbt.read(&format!(
        "{on}/bin/ksh -c '[ -f {APP}/nbt-aad ] && echo AA_BIN; [ -f {APP}/pf.bak ] && echo AA_PF; [ -d {PLUGIN} ] && echo AA_PLUGIN; [ -d {} ] && echo CPA; \
         [ -f {} ] && echo CARPLAY_SW; ls {CARPLAY_CFG}/*.cfg >/dev/null 2>&1 && echo CARPLAY_WIFI; \
         cksum {APP}/nbt-aad {APP}/kombi-player {PLUGIN}/* 2>/dev/null; true'",
        crate::nbtevo::CPA_PLUGIN, crate::nbtevo::CONN_LIB
    ))?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    // cksum lines: "crc size path", matched by file name (each name is the package's own)
    let sums: Vec<(u32, usize, String)> = out.lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        Some((w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next()?.rsplit('/').next()?.to_string()))
    }).collect();
    // the same files AND the firewall step done: a run cut off before it is finished by the next one
    let same = has("AA_PF") && files.is_some_and(|f| f.iter().all(|(n, d)| sums.iter().any(|(c, s, m)| m == n && *s == d.len() && *c == posix_cksum(d))));
    Ok(State { aa: has("AA_BIN") || has("AA_PLUGIN"), same, cpa: has("CPA"), carplay_sw: has("CARPLAY_SW"), carplay_wifi: has("CARPLAY_WIFI") })
}

const BOTH: &str = "CarPlay Advanced Settings is installed on this head unit. It and Android Auto both use the cluster and the HUD \
    and were never tested together, so only one of them at a time. To change: click Remove on CarPlay Advanced Settings, then come back.";

/// the start of both scripts: R is empty on the head unit ($0 is exactly the uploaded script); a test head unit's folder elsewhere
const ROOT: &str = r#"trap '' HUP
say() { echo "$*"; }
fail() { say "ERROR: $*"; exit 1; }
same_file() { a=$(cksum < $1 2>/dev/null); [ -n "$a" ] || return 0; [ "$a" = "$(cksum < $2 2>/dev/null)" ]; }
read_only() { mount -ur $R/fs/sda0 2>/dev/null || { sleep 3; mount -ur $R/fs/sda0; } || say "WARN_RW"; }
case "$0" in */fs/sda1/opt/nbt-aad-upload/run.sh) R=${0%/fs/sda1/opt/nbt-aad-upload/run.sh};; *) fail "started the wrong way ($0). Nothing was changed.";; esac"#;

/// the install, run on hu-omap from the upload folder: everything checked before the old files move, put back if a step fails
fn install_script() -> String {
    format!(r#"{ROOT}
U=$R{UPLOAD}; A=$R{APP}; P=$R{PLUGIN}; B=$A/backup; N=$A/new
put_back() {{
  rm -rf $P; [ -d $B/NbtAad ] && mv $B/NbtAad $P
  for f in nbt-aad kombi-player; do rm -f $A/$f; [ -f $B/$f ] && mv $B/$f $A/$f; done
}}
aside_failed() {{
  for f in nbt-aad kombi-player; do [ -f $B/$f ] && mv $B/$f $A/$f; done
  [ -d $B/NbtAad ] && [ ! -e $P ] && mv $B/NbtAad $P
  rm -rf $N; fail "the old files could not be moved aside (in use?): they are back as they were. Restart the head unit and try again."
}}
slay -f nbt-aad >/dev/null 2>&1; slay -f kombi-player >/dev/null 2>&1
mount -uw $R/fs/sda0 || fail "the system partition could not be made writable. Nothing was changed."
trap read_only 0
rm -rf $R/opt/aa.removed
mkdir -p $A ${{P%/*}} || fail "no room for the Android Auto folder. Nothing was changed."
rm -rf $N; mkdir -p $N/NbtAad || fail "no room for the new files. Nothing was changed."
for f in nbt-aad kombi-player; do cp $U/$f $N/$f && same_file $U/$f $N/$f || {{ rm -rf $N; fail "$f did not copy (storage full?). Nothing was changed."; }}; done
for f in $U/plugin/*; do cp $f $N/NbtAad/ && same_file $f $N/NbtAad/${{f##*/}} || {{ rm -rf $N; fail "${{f##*/}} did not copy (storage full?). Nothing was changed."; }}; done
chmod 755 $N/nbt-aad $N/kombi-player; chmod 644 $N/NbtAad/*; chmod 755 $N/NbtAad/libNbtAad.so
rm -rf $B; mkdir $B || fail "no room for the backup. Nothing was changed."
for f in nbt-aad kombi-player; do [ ! -f $A/$f ] || mv $A/$f $B/$f || aside_failed; done
[ ! -d $P ] || mv $P $B/NbtAad || aside_failed
[ ! -e $P ] || aside_failed
mv $N/NbtAad $P && mv $N/nbt-aad $A/nbt-aad && mv $N/kombi-player $A/kombi-player || {{ put_back; rm -rf $N; fail "the files could not be put in place: the old ones are back."; }}
rm -rf $N
say "Files in place (the previous ones, if any: $B)."
# the rules once: an update keeps them (a second --pf-install would back up the changed pf.conf as the original)
[ -f $A/pf.bak ] || $A/nbt-aad --pf-install
$A/nbt-aad --pf-check; C=$?
case $C in 0) say "FIREWALL_OK";; 9) say "FIREWALL_RESTART";; *) say "FIREWALL_FAILED $C";; esac
say "INSTALL_DONE"
"#)
}

/// the removal: the firewall back as it was (the daemon's own tool), the plugin and /opt/aa out
fn uninstall_script() -> String {
    format!(r#"{ROOT}
A=$R{APP}; P=$R{PLUGIN}; G=$R/opt/aa.removed
[ -d $P ] || [ -d $A ] || {{ say "NOT_INSTALLED"; exit 0; }}
slay -f nbt-aad >/dev/null 2>&1; slay -f kombi-player >/dev/null 2>&1
mount -uw $R/fs/sda0 || fail "the system partition could not be made writable. Nothing was changed."
trap read_only 0
if [ -f $A/pf.bak ] && [ -f $A/nbt-aad ]; then $A/nbt-aad --pf-uninstall && say "FIREWALL_RESTORED" || fail "the firewall could not be put back as it was. Nothing else was changed."; fi
rm -rf $G; mkdir $G || fail "no room to move the files aside. Nothing else was changed."
# moved, not deleted: iDrive still has the plugin open until it restarts (the next run deletes them)
[ -d $P ] && {{ mv $P $G/NbtAad || fail "the iDrive plugin could not be removed."; }}
[ -d $A ] && {{ mv $A $G/aa || fail "the Android Auto folder could not be removed."; }}
say "UNINSTALL_DONE"
"#)
}

/// a fixed script into the upload folder, the files with it, each read back and compared
fn send(nbt: &Nbt, on: &str, script: &str, files: &[(String, Vec<u8>)]) -> R<()> {
    let (code, _) = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {UPLOAD}; mkdir -p {UPLOAD}/plugin'"), b"", false)?;
    if code != 0 {
        return Err("Could not make the upload folder on the head unit (storage full or read-only?). Nothing was installed.".into());
    }
    let all = std::iter::once(("run.sh".to_string(), script.as_bytes()))
        .chain(files.iter().map(|(n, d)| (if BINS.contains(&n.as_str()) { n.clone() } else { format!("plugin/{n}") }, &d[..])));
    for (rel, data) in all {
        let path = format!("{UPLOAD}/{rel}");
        nbt.run_t(&format!("{on}/bin/ksh -c 'cat > {path}'"), data, true, 180 + data.len() as u64 / 20_000)?;
        if crate::nbtevo::fetch(nbt, on, &path, 180)?.as_deref() != Some(data) {
            return Err(format!("{LINK} (the upload of {rel} arrived different)"));
        }
    }
    Ok(())
}

fn unsend(nbt: &Nbt, on: &str) {
    let _ = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {UPLOAD}'"), b"", false);
}

/// the uploaded script, its output to a file on the unit (a dropped link never cuts it off), its lines shown indented
fn run_script(nbt: &Nbt, on: &str, secs: u64) -> R<(i32, String)> {
    let (code, out) = nbt.run_t(&format!(
        // all of it on hu-omap: from hu-jacinto `on` took only the first command (see nbtevo::on_unit_cmd)
        "{on}/bin/ksh -c '/bin/ksh {UPLOAD}/run.sh > {UPLOAD}/run.log 2>&1 < /dev/null; R=$?; cat {UPLOAD}/run.log; exit $R'"
    ), b"", false, secs)?;
    let out = String::from_utf8_lossy(&out).into_owned();
    out.lines().filter(|l| !l.trim().is_empty() && !l.contains("_DONE") && !l.starts_with("FIREWALL_") && l.trim() != "WARN_RW").for_each(|l| println!("    {l}"));
    if out.lines().any(|l| l.trim() == "WARN_RW") {
        println!("  note    The system partition stayed writable for now: the restart puts it back to read-only by itself.");
    }
    Ok((code, out))
}

fn last_error(out: &str) -> String {
    out.lines().rev().find_map(|l| l.trim().strip_prefix("ERROR: ")).unwrap_or("no reason given").to_string()
}

/// Some(full restart needed) when something was installed, None when it was there already
fn install(nbt: &Nbt, on: &str, files: &[(String, Vec<u8>)]) -> R<Option<bool>> {
    println!("NBT EVO head unit: Android Auto {VERSION} (NBT-AAD by nanaisu)");
    println!("  note    Android Auto uses CarPlay's Wi-Fi: CarPlay must already work in this car (this does NOT activate CarPlay).");
    let s = state(nbt, on, Some(files))?;
    if s.cpa {
        return Err(format!("{BOTH} Nothing was installed."));
    }
    if !s.carplay_sw {
        return Err("This head unit's software has no CarPlay part, and Android Auto (NBT-AAD) runs on CarPlay's Wi-Fi: it cannot work here. Nothing was installed.".into());
    }
    if !s.carplay_wifi {
        println!("  warning CarPlay's Wi-Fi settings were not found: if CarPlay never worked in this car, Android Auto will not either.");
    }
    if s.same {
        println!("\nAndroid Auto {VERSION} is already installed: nothing to do. Media/Radio > Android Auto.");
        return Ok(None);
    }
    println!("  {}", if s.aa { "update  another Android Auto release is on it: the old files are moved aside (kept as the undo)" } else { "ok      not installed yet" });
    println!("  send    {} files and the install steps", files.len());
    send(nbt, on, &install_script(), files)?;
    println!("  installing on the head unit:");
    let (code, out) = run_script(nbt, on, 600).map_err(|e| if e.starts_with(LINK) { format!("{RUNNING}: {e}") } else { e })?;
    unsend(nbt, on);
    if code != 0 || !out.contains("INSTALL_DONE") {
        return Err(format!("The install stopped: {}", last_error(&out)));
    }
    let full = out.contains("FIREWALL_RESTART");
    if out.contains("FIREWALL_FAILED") {
        println!("  note    The Android Auto firewall rules were not confirmed: Android Auto then switches the head unit's firewall off while it runs (how the project works without them).");
    }
    println!("\nInstalled. After the restart: Media/Radio > Android Auto > Start. On the phone: Bluetooth Audio on, Apps off; pair it again if it does not connect.");
    Ok(Some(full))
}

/// Some(full restart needed) when something was removed
fn uninstall(nbt: &Nbt, on: &str) -> R<Option<bool>> {
    send(nbt, on, &uninstall_script(), &[])?;
    let r = run_script(nbt, on, 300);
    unsend(nbt, on);
    let (code, out) = r?;
    if code == 0 && out.contains("NOT_INSTALLED") {
        println!("Android Auto is not installed: nothing to remove.");
        if state(nbt, on, None)?.cpa {
            println!("(CarPlay Advanced Settings is installed: pick CarPlay Advanced to remove that.)");
        }
        return Ok(None);
    }
    if code != 0 || !out.contains("UNINSTALL_DONE") {
        return Err(format!("Could not remove it: {}", last_error(&out)));
    }
    println!("Android Auto removed{}.", if out.contains("FIREWALL_RESTORED") { ", the firewall is as it was before" } else { "" });
    Ok(Some(out.contains("FIREWALL_RESTORED")))
}

fn check(nbt: &Nbt, on: &str, files: &[(String, Vec<u8>)]) -> R<String> {
    let s = state(nbt, on, Some(files))?;
    let mut t = String::from("NBT EVO head unit: what is installed (reads only)\n");
    t += &format!("  Android Auto (NBT-AAD): {}\n", if s.same { format!("installed, {VERSION}") } else if s.aa { "installed, another release".into() } else { "not installed".into() });
    t += &format!("  CarPlay Advanced Settings: {}\n", if s.cpa { "installed" } else { "not installed" });
    t += &format!("  CarPlay software: {}; CarPlay Wi-Fi settings: {}\n", if s.carplay_sw { "yes" } else { "no" }, if s.carplay_wifi { "found" } else { "not found" });
    let mut todo = Vec::new();
    if s.aa && s.cpa {
        todo.push("Both are installed: they were never tested together. Click Remove on one of them.".to_string());
    }
    if !s.carplay_sw {
        todo.push("This software has no CarPlay part: Android Auto (NBT-AAD) cannot work on it.".into());
    } else if !s.aa {
        todo.push(if s.cpa { "Android Auto is not installed. CarPlay Advanced Settings is: only one at a time.".into() } else { "Android Auto is not installed: click Install.".into() });
    } else if !s.same {
        todo.push(format!("Another Android Auto release is installed: click Install to put {VERSION} on (the old files are kept as the undo)."));
    } else if !s.carplay_wifi {
        todo.push("CarPlay's Wi-Fi settings were not found: Android Auto needs CarPlay working in this car.".into());
    }
    if todo.is_empty() {
        t += "\nAll good. Android Auto is installed: Media/Radio > Android Auto > Start (pair the phone again if it does not connect).\n";
    } else {
        t += "\nTo do:\n";
        todo.iter().for_each(|l| t += &format!("  - {l}\n"));
    }
    Ok(t)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Logs ZIP: the overview, the daemon's logs from RAM, the software version
fn save_logs(nbt: &Nbt, on: &str, files: &[(String, Vec<u8>)], target: &PathBuf) -> R<()> {
    let overview = check(nbt, on, files)?;
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&crate::privacy::scrub(data)).map_err(|e| e.to_string())
    };
    add("overview.txt", overview.as_bytes())?;
    let mut count = 1;
    for path in LOGS.iter().copied().chain(["/opt/hmi/ID5/data/ro/version.txt"]) {
        if let Some(d) = crate::nbtevo::fetch(nbt, on, path, 60)? {
            add(path.rsplit('/').next().unwrap_or(path), &d)?;
            count += 1;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    println!("{}", crate::PRIVACY_NOTE);
    Ok(())
}

/// iDrive restarts (the head unit's own appreset); new firewall rules need the whole head unit (the gateway's reset)
fn restart(o: &Opts, nbt: &Nbt, on: &str, host: &str, full: bool) -> R<()> {
    if !o.yes && ask("Restart the head unit now? [Y/n] ").to_lowercase() == "n" {
        return Ok(());
    }
    if full {
        println!("The firewall rules changed: the whole head unit restarts ...");
        return crate::gateway_reboot(host, o.gateway.as_deref());
    }
    appreset_now(nbt, on)
}

/// Restart on an NBT EVO with nothing of the project's on it: iDrive's own appreset
pub(crate) fn appreset(o: &Opts, nbt: &Nbt, on: &str) -> R<()> {
    if !o.yes && ask("Restart the head unit now? [Y/n] ").to_lowercase() == "n" {
        return Ok(());
    }
    appreset_now(nbt, on)
}

/// what OnOffDSICommander needs outside a login shell (HUD Plus's own installer runs it so)
const ONOFF_ENV: &str = "LD_LIBRARY_PATH=/opt/hmi/lib:/opt/hmi/otf:/boot/lib:/lib:/usr/lib:/opt/sys/lib:/opt/car/lib DSI_IP_ADDRESS=160.48.199.254 DSI_APS_PARTITION_NAME=interaction";

/// the appreset program is not on an SSH shell's PATH on most units (1803: /opt/car/bin, /opt/core/bin; 1703: on
/// hu-jacinto only) and needs its library folders: by name first (as before), then by full path on the SSH board,
/// then on hu-omap. 127 = not there, the next way is tried.
fn appreset_now(nbt: &Nbt, on: &str) -> R<()> {
    let mut ways = vec![format!("{on}/bin/ksh -c 'OnOffDSICommander appreset'")];
    for pre in if on.is_empty() { vec![""] } else { vec!["", on] } {
        for bin in ["/opt/car/bin/OnOffDSICommander", "/opt/core/bin/OnOffDSICommander"] {
            ways.push(format!("{pre}/bin/ksh -c '[ -x {bin} ] || exit 127; {ONOFF_ENV} {bin} appreset'"));
        }
    }
    let mut last = 127;
    for w in ways {
        match nbt.run_t(&w, b"", false, 60) {
            Ok((0, _)) => return Ok(println!("iDrive is restarting; it is back in about a minute.")),
            Err(e) if e.starts_with(LINK) => return Ok(println!("iDrive is restarting (if the screen did not restart within 2 minutes: turn the ignition off and on).")),
            Ok((c, _)) => last = c,
            Err(e) => return Err(e),
        }
    }
    Err(format!("appreset failed ({last})"))
}

pub fn run(o: &Opts, nbt: &Nbt, on: &str, host: &str) -> R<()> {
    let package = || -> R<Vec<(String, Vec<u8>)>> {
        let path = official_package(&o.exe_dir, &PACKAGE)?;
        read_package(&std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?)
    };
    let by_hand = |what: &str, e: String| {
        println!("\n{what} Only the automatic restart did not work ({e}).");
        println!("Restart it yourself: turn the ignition off, wait until the screen is dark, then on again.");
    };
    match o.action.as_str() {
        "install" => {
            let files = package()?;
            let r = install(nbt, on, &files);
            if r.as_ref().is_err_and(|e| !e.starts_with(RUNNING)) {
                unsend(nbt, on);
            }
            if let Some(full) = r? {
                if let Err(e) = restart(o, nbt, on, host, full) {
                    by_hand("Android Auto is installed.", e);
                }
            }
            Ok(())
        }
        "uninstall" => {
            if let Some(full) = uninstall(nbt, on)? {
                if let Err(e) = restart(o, nbt, on, host, full) {
                    by_hand("Android Auto is removed.", e);
                }
            }
            Ok(())
        }
        "check" => Ok(print!("{}", check(nbt, on, &package()?)?)),
        "logs" => save_logs(nbt, on, &package()?, &std::env::current_dir().unwrap_or_default().join(format!("nbtevo-aa-logs-{}.zip", now()))),
        _ => restart(o, nbt, on, host, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(files: &[(&str, &[u8])], lie: Option<&str>) -> Vec<u8> {
        let contents: Vec<serde_json::Value> = files.iter().map(|(n, d)| {
            let sum = if Some(*n) == lie { "00".into() } else { crate::sha256_hex(d) };
            serde_json::json!({"path": n, "sha256": sum})
        }).collect();
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("manifest.json", o).unwrap();
        z.write_all(serde_json::json!({"contents": contents}).to_string().as_bytes()).unwrap();
        for (n, d) in files {
            z.start_file(*n, o).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn package_checks() {
        let names = ["payload/nbt-aad", "payload/kombi-player", "payload/plugin/NbtAad.manifest", "payload/plugin/NbtAad.xml",
                     "payload/plugin/NbtAad_ALL_Images.zip", "payload/plugin/NbtAad_ALL_Texts.zip", "payload/plugin/libNbtAad.so"];
        let files: Vec<(&str, &[u8])> = names.iter().map(|n| (*n, n.as_bytes())).collect();
        let f = read_package(&pkg(&files, None)).unwrap();
        assert_eq!(f.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()[..3], ["nbt-aad", "kombi-player", "NbtAad.manifest"]);
        assert_eq!(f.len(), 7);
        assert!(read_package(&pkg(&files, Some("payload/plugin/libNbtAad.so"))).unwrap_err().contains("does not match"));
        assert!(read_package(&pkg(&files[1..], None)).unwrap_err().contains("has no payload/nbt-aad"));
        assert!(read_package(b"junk").unwrap_err().contains("not a zip"));
    }

    #[test]
    fn scripts_are_fixed_text() {
        for s in [install_script(), uninstall_script()] {
            assert!(s.contains("mount -uw $R/fs/sda0") && s.contains("trap read_only 0") && s.contains("trap '' HUP") && !s.contains("diff ") && s.contains(UPLOAD));
        }
        assert!(install_script().contains("[ -f $A/pf.bak ] || $A/nbt-aad --pf-install") && uninstall_script().contains("--pf-uninstall"));
    }

    /// the real release, when it is on this PC (research copy)
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/nbtevo-aa").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(crate::sha256_hex(&data), PACKAGE.sha256);
        let f = read_package(&data).unwrap();
        assert_eq!(f.len(), 7);
        assert!(f[0].1.starts_with(b"\x7fELF"));
    }
}
