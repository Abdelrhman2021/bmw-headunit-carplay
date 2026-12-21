//! NBT EVO (iDrive 5 / 6, QNX nodes hu-omap and hu-jacinto): CarPlay Advanced Settings by st1ng
//! (https://github.com/st1ng/nbtevo-carplay-advanced, PolyForm Noncommercial 1.0.0): full-screen CarPlay, knob and touchpad,
//! CarPlay directions in the cluster and the HUD. Its official release zip is downloaded and checked against its sha256, never
//! changed. This program does the computer's part of the project's installer (the software found by hash, the files sent and
//! read back) and runs the project's own installer on the head unit, which checks, backs up and installs. A software the project
//! does not list gets only the turn-by-turn install, which changes no HMI code (the project's HMI scan for unlisted builds is
//! left to its own installer). Every command is a fixed text: nothing typed or read from the car goes into one, except the
//! software name, which comes from the release's own list and is checked to be a plain name.
use crate::{ask, official_package, safe_name, sha256_hex, Nbt, Opts, Package, LINK, R};
use std::io::{Read, Write};
use std::path::PathBuf;

pub const VERSION: &str = "1.5.3";
/// the folder the release zip unpacks to
const DIR: &str = "nbtevo-carplay-advanced";
pub const PACKAGE: Package = Package {
    prefix: "nbtevo-carplay-advanced",
    ext: ".zip",
    file: "nbtevo-carplay-advanced.zip",
    url: "https://github.com/st1ng/nbtevo-carplay-advanced/releases/download/v1.5.3/nbtevo-carplay-advanced.zip",
    sha256: "3089b0a1e01ea14cfd2c3a678832042264180eac784efb360662fa062adcfd6c",
    sha_hook: "NBT_TEST_EVO_SHA256",
    url_hook: "NBT_EVO_URL",
    what: "CarPlay Advanced Settings package (NBT EVO)",
};
const SCRIPT: &str = "carplay-advanced.sh";
/// where the project's installer uploads to on hu-omap (and removes again)
const STAGE: &str = "/fs/sda1/opt/carplay-advanced-upload";
const HMI_VERSION: &str = "/opt/hmi/ID5/data/ro/version.txt";
const HMI_BIN: &str = "/opt/hmi/bin/zipped/HmiMain3D";
const HMI_BIN_PLAIN: &str = "/opt/hmi/bin/HmiMain3D";
pub(crate) const CONN_LIB: &str = "/opt/conn/lib/carplay/devctrl/libconn_carplay.so";
/// the one system file an install changes (one boot-hook line)
const START_SCREEN: &str = "/bin/start_screen.sh";
/// CarPlay Advanced Settings' iDrive plugin: there when it is installed
pub(crate) const CPA_PLUGIN: &str = "/var/opt/hmi/data/rw/Plugins/CarPlayMenu";
const MENU_LOG: &str = "/dev/shmem/carplaymenu.log";
/// the start of the error when the link drops while the project's installer runs on the head unit
const RUNNING: &str = "The link dropped while the installer ran on the head unit. It finishes, or puts everything back, by itself: \
    wait 2 minutes, then click Check (nothing is half-done)";
/// what an install may replace or shadow (the installer's pre_backup): files, then folders
const BACKUP_FILES: [&str; 8] = [
    START_SCREEN, "/opt/conn/bin/carplay/mm-ipod", "/opt/conn/bin/Connectivity", "/opt/conn/data/carplay/carplay.ini",
    "/opt/hmi/data/ro/mini/id5/widget/generated/Spec_State_Merged.pbw", "/opt/hmi/ID5/data/ro/mini/id5/widget/generated/Spec_State_Merged.pbw",
    "/opt/hmi/data/ro/common/widget/generated/Spec_State_Merged.pbw", "/opt/hmi/ID5/data/ro/common/widget/generated/Spec_State_Merged.pbw",
];
const BACKUP_DIRS: [&str; 3] = ["/var/opt/hmi/data/rw/Plugins/CarPlayMenu", "/var/opt/hmi/data/rw/carplaymenu", "/var/opt/carplay-advanced-backups/originals"];
const ISSUES: &str = "https://github.com/st1ng/nbtevo-carplay-advanced/issues";

/// the start of the error when the head unit could not be told apart yet
pub(crate) const NOT_YET: &str = "Could not tell yet whether this is an NBT or an NBT EVO";
/// the start of the error on an NBT EVO without the iDrive 5 / 6 menu (owners' cars, 12-20: software 001.xxx, iDrive 4)
pub(crate) const NO_ID5: &str = "This is an NBT EVO without iDrive 5 or 6 software";
/// the start of the error on an EVO board this app does not know
pub(crate) const ODD: &str = "This looks like an NBT EVO, but not one this app knows";

/// Save logs on a head unit `detect` refuses: which boards, menu folders and versions it has. Reads only.
pub(crate) fn save_unknown(nbt: &Nbt, error: &str) -> R<()> {
    let seen = nbt.read("uname -a; echo; ls -l /opt/hmi /net/hu-omap/fs/sda0/opt/hmi 2>&1; echo; ls /net 2>&1; \
        for d in /opt/hmi /net/hu-omap/fs/sda0/opt/hmi; do for f in $d/data/ro/version.txt $d/*/data/ro/version.txt; do \
        test -f $f && echo && echo $f && cat $f; done; done; true")?;
    let name = format!("nbt-evo-report-{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let path = std::env::current_dir().unwrap_or_default().join(name);
    std::fs::write(&path, format!("NBT CarPlay {} head unit report\n{error}\n\n{seen}", env!("CARGO_PKG_VERSION")))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("{error}\n\nWhat the head unit says about itself:\n{seen}\nSaved: {}", path.display());
    Ok(())
}

/// An NBT EVO: QNX with the ID5 HMI, on node hu-omap or hu-jacinto (an NBT has no ID5). Reads only.
/// Some(prefix) runs a command on hu-omap: empty there, `on -f hu-omap ` from hu-jacinto (as the project's installer does).
pub fn detect(nbt: &Nbt) -> R<Option<String>> {
    // one marker per line, each test on its own (no -o): a banner line or a picky test never shifts or hides an answer
    let out = nbt.read("echo S=$(uname -s); echo N=$(uname -n); test -d /opt/hmi/ID5 && echo EVO_ID5; \
        test -d /net/hu-omap/fs/sda0/opt/hmi/ID5 && echo EVO_ID5; test -d /net/hu-omap && echo EVO_OMAP; \
        ls -d /net/hu-intel* >/dev/null 2>&1 && echo NBT_INTEL")?;
    let val = |k: &str| out.lines().find_map(|l| l.trim().strip_prefix(k)).unwrap_or("").trim().to_string();
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    let (sys, full_node) = (val("S="), val("N="));
    let node = full_node.split('.').next().unwrap_or("");
    let (id5, omap, intel) = (has("EVO_ID5"), has("EVO_OMAP"), has("NBT_INTEL"));
    if sys != "QNX" {
        return Ok(None);
    }
    let odd = |seen: &str| format!("{ODD} (node {full_node}, {seen}). Nothing was written. \
        Click Save logs and send the file to support at esysmax.com.");
    match (node, id5) {
        ("hu-omap", true) => Ok(Some(String::new())),
        ("hu-jacinto", true) => Ok(Some("on -f hu-omap ".into())),
        (_, true) => Err(odd("HMI folder found")),
        // an NBT EVO's hu-jacinto whose hu-omap is not answering yet looks like an NBT's Jacinto board: an NBT shows its
        // Intel board (hu-intel.nbt); with neither one it waits, it never guesses
        ("hu-jacinto", false) if omap => Err(format!("{NO_ID5} (its iDrive 5 / 6 menu folder is not there; most likely iDrive 4, software 001.xxx). \
            The NBT EVO apps here need iDrive 5 or 6, so there is nothing for this head unit yet. Nothing was written.")),
        ("hu-jacinto", false) if !intel => Err(format!("{NOT_YET} (node {full_node}: no hu-intel and no hu-omap board seen). Nothing was written. \
            Wait until iDrive has fully started (about 2 minutes after the ignition), then try again. Still this? Click Save logs and send the file to support at esysmax.com.")),
        _ => Ok(None),
    }
}

struct Release {
    script: Vec<u8>,
    plugin: Vec<(String, Vec<u8>)>,
}

/// The release zip: the installer and plugin/, every name under its folder and plain.
fn read_release(data: &[u8]) -> R<Release> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("Payload damaged: {} is not a zip ({e})", PACKAGE.file))?;
    let (mut script, mut plugin) = (None, Vec::new());
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("Payload damaged: {e}"))?;
        let name = f.name().map_err(|e| format!("Payload damaged: {e}"))?.replace('\\', "/");
        let rel = name.strip_prefix(&format!("{DIR}/")).ok_or_else(|| format!("Refused, nothing sent: {name} is outside {DIR}"))?.to_string();
        if f.is_dir() {
            continue;
        }
        let keep = rel == SCRIPT || rel.strip_prefix("plugin/").is_some_and(|n| !n.contains('/'));
        if !keep {
            continue; // sources, docs, tests: not sent
        }
        if !rel.split('/').all(safe_name) {
            return Err(format!("Refused, nothing sent: odd file name in the package: {name}"));
        }
        let mut d = Vec::new();
        f.read_to_end(&mut d).map_err(|e| format!("Payload damaged: {name} ({e})"))?;
        match rel.strip_prefix("plugin/") {
            Some(n) => plugin.push((n.to_string(), d)),
            None => script = Some(d),
        }
    }
    let script = script.ok_or("Payload damaged: no carplay-advanced.sh")?;
    for need in ["CarPlayMenu.manifest", "libcpreboot.so", "boot.sh"] {
        if !plugin.iter().any(|(n, _)| n == need) {
            return Err(format!("Payload damaged: plugin/{need} missing"));
        }
    }
    Ok(Release { script, plugin })
}

/// supported_table of the release's installer: (software, file, sha256) rows
fn supported_table(script: &str) -> Vec<(String, String, String)> {
    let body = script.split_once("supported_table() {").and_then(|(_, r)| r.split_once("<<'EOF'")).and_then(|(_, r)| r.split_once("\nEOF")).map_or("", |(t, _)| t);
    body.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
            [] => None,
            [n, f, s] => Some((n.to_string(), f.to_string(), s.to_string())),
            [n, ..] => Some((n.to_string(), "malformed".into(), String::new())), // that software then never matches
        })
        .collect()
}

/// the software whose every HmiMain3D / libconn_carplay.so row matches (the installer's supported_as)
fn supported_as(table: &[(String, String, String)], hmi: &str, conn: &str) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    for (n, _, _) in table {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    names.into_iter().find(|name| {
        table.iter().filter(|(n, _, _)| n == name).all(|(_, f, s)| match f.as_str() {
            "HmiMain3D" => s == hmi,
            "libconn_carplay.so" => s == conn,
            "scan" | "fullscreen" => true,
            _ => false,
        })
    }).filter(|n| safe_name(n)).map(String::from)
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// iDrive 6: HmiMain3D sends the four knob tilts to CarPlay itself (the installer's ID6_SIG); no iDrive 5 build has it
fn is_id6(hmi: &[u8]) -> bool {
    let head = unhex("711c09e308009015003090e50c3093e533ff2fe1000050e3");
    let tails: Vec<Vec<u8>> = ["0150a013", "0160a013", "01e0a013", "01c0a013"].iter().map(|t| unhex(t)).collect();
    hmi.windows(head.len() + 4).any(|w| w[0] == head[0] && w[..head.len()] == head[..] && tails.iter().any(|t| w[head.len()..] == t[..]))
}

/// a file of hu-omap, whole (code 0 and not empty), else None
pub(crate) fn fetch(nbt: &Nbt, on: &str, path: &str, secs: u64) -> R<Option<Vec<u8>>> {
    let (code, data) = nbt.run_t(&format!("{on}/bin/cat {path}"), b"", false, secs)?;
    Ok((code == 0 && !data.is_empty()).then_some(data))
}

/// the files into the upload folder, each read back and compared (the installer's send)
fn stage(nbt: &Nbt, on: &str, files: &[(String, &[u8])]) -> R<()> {
    let (code, _) = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {STAGE}; mkdir -p {STAGE}/CarPlayMenu'"), b"", false)?;
    if code != 0 {
        return Err("Could not make the upload folder on the head unit (storage full or read-only?). Nothing was installed.".into());
    }
    for (rel, data) in files {
        let path = format!("{STAGE}/{rel}");
        nbt.run(&format!("{on}/bin/ksh -c 'cat > {path}'"), data, true)?;
        if fetch(nbt, on, &path, 180)?.as_deref() != Some(data) {
            return Err(format!("{LINK} (the upload of {rel} arrived different)"));
        }
    }
    Ok(())
}

fn unstage(nbt: &Nbt, on: &str) {
    let _ = nbt.run(&format!("{on}/bin/ksh -c 'rm -rf {STAGE}'"), b"", false);
}

/// the release's installer on the head unit, its lines shown indented; (exit code, output)
fn on_unit(nbt: &Nbt, on: &str, args: &str, secs: u64) -> R<(i32, String)> {
    // its output goes to a file on the unit, read after: a dropped link never cuts the installer off half way
    // (writing to the closed link would stop it)
    let (code, out) = nbt.run_t(&on_unit_cmd(on, args), b"", false, secs)?;
    let out = String::from_utf8_lossy(&out).into_owned();
    out.lines().filter(|l| !l.trim().is_empty()).for_each(|l| println!("    {l}"));
    Ok((code, out))
}

/// The whole line runs on hu-omap, the log's redirect and read-back too: from hu-jacinto (where a real EVO's SSH answers,
/// 12-18 customer) `on -f hu-omap` took only the first command, the redirect into hu-omap's /fs/sda1 failed on
/// hu-jacinto, and the installer stopped (1) with no output and never ran.
fn on_unit_cmd(on: &str, args: &str) -> String {
    format!("{on}/bin/ksh -c '/bin/sh {STAGE}/{SCRIPT} {args} > {STAGE}/run.log 2>&1 < /dev/null; R=$?; cat {STAGE}/run.log; exit $R'")
}

#[test]
fn on_unit_runs_wholly_on_omap() {
    let c = on_unit_cmd("on -f hu-omap ", "install --yes");
    let inside = c.strip_prefix("on -f hu-omap /bin/ksh -c '").and_then(|r| r.strip_suffix("'")).expect("one quoted line on hu-omap");
    assert!(inside.contains("> /fs/sda1/opt/carplay-advanced-upload/run.log") && inside.ends_with("exit $R") && !inside.contains('\''));
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A zip here of every regular file the install may replace or shadow (links are the plugin's own: their originals are in
/// the folders); the start script must be among them. Returns how many files.
fn backup_here(nbt: &Nbt, on: &str, target: &PathBuf) -> R<usize> {
    let list = nbt.read(&format!(
        "{on}/bin/ksh -c 'walk() {{ for f in \"$1\"/*; do if [ -d \"$f\" ] && [ ! -L \"$f\" ]; then walk \"$f\"; \
         elif [ -f \"$f\" ] && [ ! -L \"$f\" ]; then echo \"$f\"; fi; done; }}; for p in {}; do [ -f $p ] && [ ! -L $p ] && echo $p; done; \
         for d in {}; do [ -d $d ] && [ ! -L $d ] && walk $d; done; true'",
        BACKUP_FILES.join(" "), BACKUP_DIRS.join(" ")
    ))?;
    let paths: Vec<&str> = list.lines().map(str::trim).filter(|p| p.starts_with('/') && p[1..].split('/').all(safe_name)).collect();
    if !paths.contains(&START_SCREEN) {
        return Err("Could not read the head unit's start script (/bin/start_screen.sh). Nothing was written.".into());
    }
    let file = std::fs::File::create(target).map_err(|e| format!("cannot save {}: {e}. Nothing was written.", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for p in &paths {
        let data = fetch(nbt, on, p, 300)?.ok_or_else(|| format!("Could not copy {p} from the head unit. Nothing was written."))?;
        zip.start_file(&p[1..], opt).map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| format!("cannot save {}: {e}. Nothing was written.", target.display()))?;
    Ok(paths.len())
}

pub(crate) fn aa_installed(nbt: &Nbt, on: &str) -> R<bool> {
    Ok(nbt.read(&format!("{on}/bin/ksh -c '[ -d {} ] || [ -f /opt/aa/nbt-aad ] && echo AA_ON; true'", crate::evoaa::PLUGIN))?.contains("AA_ON"))
}

fn install(nbt: &Nbt, on: &str, rel: &Release) -> R<()> {
    println!("NBT EVO head unit: CarPlay Advanced Settings {VERSION} (nbtevo-carplay-advanced by st1ng)");
    println!("  note    This does NOT activate CarPlay: CarPlay must already work in this car. It adds full screen, knob and HUD directions to it.");
    let version = nbt.read(&format!("{on}/bin/cat {HMI_VERSION} 2>/dev/null"))?;
    let version: String = version.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    println!("  software {}", if version.is_empty() { "unknown" } else { &version });
    if !nbt.read(&format!("{on}/bin/ksh -c '[ -f {CONN_LIB} ] && echo CARPLAY_SW; true'"))?.contains("CARPLAY_SW") {
        return Err("This head unit's software has no CarPlay part, and CarPlay Advanced Settings improves CarPlay that already works: \
            it cannot work here. Nothing was installed.".into());
    }
    // 1. which software, by hash: read here, the head unit has no hash tool
    println!("  reading the HMI program to identify the software (about 60 MB, up to a few minutes) ...");
    let zipped = nbt.read(&format!("{on}/bin/ksh -c '[ -f {HMI_BIN} ] && echo EVO_ZIPPED'"))?.contains("EVO_ZIPPED");
    let hmi = fetch(nbt, on, if zipped { HMI_BIN } else { HMI_BIN_PLAIN }, 900)?
        .ok_or("Could not read the head unit's HMI program. Nothing was written. Restart the head unit and try again.")?;
    let (id6, hmi_sum) = (is_id6(&hmi), sha256_hex(&hmi));
    drop(hmi);
    let conn_sum = fetch(nbt, on, CONN_LIB, 180)?.map_or_else(|| "missing".into(), |d| sha256_hex(&d));
    let software = if id6 { None } else { supported_as(&supported_table(&String::from_utf8_lossy(&rel.script)), &hmi_sum, &conn_sum) };
    let (kind, mode) = match (id6, &software) {
        (true, _) => ("id6", "hud"),
        (false, Some(_)) => ("id5", "full"),
        (false, None) => ("id5", "hud"),
    };
    match (id6, &software) {
        (true, _) => println!("  ok      iDrive 6: CarPlay directions in the cluster and HUD (full screen, knob tilts and touchpad come from iDrive 6 itself, by coding)"),
        (false, Some(s)) => println!("  ok      iDrive 5, software {s}, known to the project (checked by hash): full install"),
        (false, None) => {
            println!("  note    iDrive 5 software the project does not list yet (HmiMain3D sha256 {hmi_sum}):");
            println!("          CarPlay directions in the cluster and HUD only, no change to the HMI program. This app does the full");
            println!("          install only on a listed software: ask for yours at {ISSUES} with that sha256 (the project's own");
            println!("          installer, run from a Mac or Linux computer, can scan an unlisted one).");
        }
    }
    // 2. a copy here of every file the run may replace or shadow, before anything is sent (the installer's pre_backup)
    let copy = std::env::current_dir().unwrap_or_default().join(format!("nbtevo-backup-{}.zip", now()));
    let n = backup_here(nbt, on, &copy)?;
    println!("  saved   {n} head unit files as they are now: {}", copy.display());
    // 3. the installer and the plugin files into the upload folder, each compared
    let mut files: Vec<(String, &[u8])> = vec![(SCRIPT.into(), &rel.script)];
    files.extend(rel.plugin.iter().map(|(n, d)| (format!("CarPlayMenu/{n}"), &d[..])));
    println!("  send    the installer and {} plugin files", rel.plugin.len());
    stage(nbt, on, &files)?;
    // 4. the project's installer: it checks everything again, backs up, installs, and puts all back if a step fails
    println!("  the project's installer on the head unit:");
    let hmi_arg = software.map(|s| format!(" --hmi {s}")).unwrap_or_default();
    let (code, out) = on_unit(nbt, on, &format!("install --payload {STAGE}/CarPlayMenu --kind {kind} --mode {mode}{hmi_arg} --yes"), 1800)
        .map_err(|e| if e.starts_with(LINK) { format!("{RUNNING}: {e}") } else { e })?;
    unstage(nbt, on);
    if code != 0 || !out.contains("SUCCESS: install completed") {
        let last = out.lines().rev().find(|l| l.contains("ERROR")).or_else(|| out.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("").trim();
        return Err(format!("The installer stopped ({code}): {last}\nNothing is half-done: what it changed it put back; its backups stay on the head unit (/var/opt/carplay-advanced-backups)."));
    }
    if mode == "full" {
        println!("\nDone. After the restart: Media/Radio > CarPlay Advanced Settings (new options start off; earlier settings are kept).");
    } else {
        println!("\nDone. CarPlay directions start with the next CarPlay connection; the menu (Media/Radio > CarPlay Advanced Settings) shows after the restart on cars coded for apps.");
    }
    Ok(())
}

/// true when something was removed (then the head unit needs a restart)
fn uninstall(nbt: &Nbt, on: &str, rel: &Release) -> R<bool> {
    stage(nbt, on, &[(SCRIPT.into(), &rel.script)])?;
    let r = on_unit(nbt, on, "uninstall --yes", 600);
    unstage(nbt, on);
    let (code, out) = r?;
    if code == 0 && out.contains("Already uninstalled") {
        println!("Not installed: nothing to remove.");
        return Ok(false);
    }
    if code != 0 || !out.contains("SUCCESS: uninstall completed") {
        return Err(format!("Could not remove it ({code}). Turn the ignition off and on, then try again; the backups stay on the head unit."));
    }
    println!("Uninstalled: the head unit is as before. Restart it now.");
    Ok(true)
}

fn status(nbt: &Nbt, on: &str, rel: &Release) -> R<String> {
    stage(nbt, on, &[(SCRIPT.into(), &rel.script)])?;
    let r = on_unit(nbt, on, "status", 120);
    unstage(nbt, on);
    Ok(r?.1)
}

fn check(nbt: &Nbt, on: &str, rel: &Release) -> R<()> {
    println!("NBT EVO head unit: what is installed (the project's installer, status; reads only)");
    let out = status(nbt, on, rel)?;
    if out.contains("Plugin: installed") {
        println!("\nAll good. CarPlay Advanced Settings is installed: Media/Radio > CarPlay Advanced Settings (if it does not show, click Save logs and send the zip to support at esysmax.com).");
    } else if out.contains("Plugin: not installed") && aa_installed(nbt, on)? {
        println!("\nTo do:\n  - CarPlay Advanced Settings is not installed. Android Auto (NBT-AAD) is: only one of them at a time (pick Android Auto to see it).");
    } else if out.contains("Plugin: not installed") {
        println!("\nTo do:\n  - CarPlay Advanced Settings is not installed: click Install. It adds to CarPlay that already works in this car (it does not activate CarPlay).");
    } else {
        return Err("The head unit gave no status. Click Save logs and send the zip to support at esysmax.com.".into());
    }
    Ok(())
}

/// What the unit is made of, for the support and for new features (screen, USB, sound, the Apple authentication
/// chip CarPlay needs, the CarPlay parts): only commands that read, a short limit each, no addresses or VIN asked for.
const INVENTORY: [(&str, &str); 12] = [
    ("system", "uname -a"),
    ("processes", "pidin arg | head -400"),
    ("devices", "ls -l /dev | head -300"),
    // the original NBT has its chip as /dev/i2c/i2c_0/acp, named in dev-i2c's config: a folder, so -R
    ("apple authentication chip, i2c", "ls -lR /dev/i2c* /dev/ipod* /dev/mfi* /dev/apple* /dev/acp* 2>&1 | head -80"),
    ("i2c and iap2 config", "for f in /etc/system/config/*i2c* /opt/sys/etc/*i2c* /etc/*i2c* /etc/mm/*iap* /etc/mm/*ipod* /opt/conn/etc/*iap* /opt/conn/etc/*ipod*; do [ -f $f ] && echo \"-- $f\" && head -60 $f; done 2>&1"),
    // how mm-ipod is started per iPhone (QNX passes the chip as acp=i2c:addr=..:path=..)
    ("usb launcher rules", "for d in /etc /etc/system/config /opt/sys/etc /opt/conn/etc; do grep -n -i -E \"acp|mm-ipod|iap2\" $d/*usblauncher* $d/*.lua; done 2>/dev/null | head -80"),
    ("usb", "usb -v 2>&1 | head -200"),
    ("display", "ls -l /dev/layermanager* /dev/screen* /dev/fb* 2>&1; ls /etc/system/config 2>&1 | head -100; head -120 /etc/system/config/graphics.conf 2>&1"),
    ("sound", "ls -l /dev/snd 2>&1; ls /opt/mm/bin 2>&1 | head -60"),
    ("carplay settings", "head -120 /opt/conn/data/carplay/carplay.ini 2>&1"),
    ("carplay parts", "ls -lR /opt/conn/bin/carplay /opt/conn/lib/carplay /opt/conn/data/carplay 2>&1 | head -200"),
    ("mounts", "mount 2>&1 | head -60"),
];

fn inventory(nbt: &Nbt, on: &str) -> String {
    let nodes: &[(&str, &str)] = if on.is_empty() { &[("this node", "")] } else { &[("this node", ""), ("hu-omap", on)] };
    let mut r = format!("NBT CarPlay {} by E-Sys MAX (esysmax.com): hardware report for our own CarPlay on NBT EVO (in the works, NOT TESTED in a car yet)\n\n", env!("CARGO_PKG_VERSION"));
    for (title, cmd) in INVENTORY {
        for (node, pre) in nodes {
            r.push_str(&format!("== {title} ({node}) ==\n"));
            match nbt.run_t(&format!("{pre}/bin/sh -c '{cmd}'"), b"", false, 30) {
                Ok((_, out)) => r.push_str(&String::from_utf8_lossy(&out)),
                Err(e) => r.push_str(&format!("(no answer: {e})\n")),
            }
            r.push('\n');
        }
    }
    r
}

/// Logs ZIP: the installer's status, the menu plugin's log, the software version, what the unit is made of
fn save_logs(nbt: &Nbt, on: &str, rel: &Release, target: &PathBuf) -> R<()> {
    let status = status(nbt, on, rel)?;
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(data).map_err(|e| e.to_string())
    };
    add("status.txt", status.as_bytes())?;
    add("inventory.txt", inventory(nbt, on).as_bytes())?;
    let mut count = 2;
    for (name, path) in [("carplaymenu.log", MENU_LOG), ("version.txt", HMI_VERSION)] {
        if let Some(d) = fetch(nbt, on, path, 60)? {
            add(name, &d)?;
            count += 1;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    Ok(())
}

/// the installer's restart (the head unit's own appreset, else the plugin's libcpreboot.so); a lost link is the restart
fn reboot(nbt: &Nbt, on: &str, rel: &Release) -> R<()> {
    let reboot_lib = rel.plugin.iter().find(|(n, _)| n == "libcpreboot.so").map(|(_, d)| &d[..]).unwrap_or_default();
    stage(nbt, on, &[(SCRIPT.into(), &rel.script), ("libcpreboot.so".into(), reboot_lib)])?;
    match on_unit(nbt, on, "restart", 90) {
        Ok((0, _)) => Ok(println!("The head unit is restarting; it is back in about a minute.")),
        // the unit went down under the command: the channel closed, or no answer any more
        Err(e) if e.starts_with(LINK) && (e.contains("no exit status") || e.contains("(timeout")) => {
            Ok(println!("The head unit is restarting (if the screen did not restart within 2 minutes: turn the ignition off and on)."))
        }
        // the installer's own "did not restart" is 3; any other code from hu-jacinto is `on -f hu-omap` losing the
        // board that is going down: it is restarting (the upload folder is cleared by the next run)
        Ok((3, _)) => {
            unstage(nbt, on);
            Err("restart failed (3)".into())
        }
        Ok((_, _)) if !on.is_empty() => Ok(println!("The head unit is restarting (if the screen did not restart within 2 minutes: turn the ignition off and on).")),
        Ok((c, _)) => Err(format!("restart failed ({c})")), // already on hu-omap: no board was lost, the script itself failed
        Err(e) => Err(e),
    }
}

pub(crate) fn cpa_installed(nbt: &Nbt, on: &str) -> R<bool> {
    Ok(nbt.read(&format!("{on}/bin/ksh -c '[ -d {CPA_PLUGIN} ] && echo CPA_ON; true'"))?.contains("CPA_ON"))
}

pub fn run(o: &Opts, nbt: &Nbt, on: &str) -> R<()> {
    let release = || -> R<Release> {
        let path = official_package(&o.exe_dir, &PACKAGE)?;
        read_release(&std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?)
    };
    let reboot_now = |rel: &Release| -> R<()> {
        if !o.yes && ask("Reboot the head unit now? [Y/n] ").to_lowercase() == "n" {
            return Ok(());
        }
        reboot(nbt, on, rel)
    };
    match o.action.as_str() {
        "install" => {
            // one of the two at a time: both hook the cluster and the HUD and were never tested together
            if aa_installed(nbt, on)? {
                return Err("Android Auto (NBT-AAD) is installed on this head unit. It and CarPlay Advanced Settings both use the cluster and the HUD \
                    and were never tested together, so only one of them at a time. To change: click Remove on Android Auto, then come back. Nothing was installed.".into());
            }
            let rel = release()?;
            println!("Package CarPlay Advanced Settings {VERSION}, {} plugin files", rel.plugin.len());
            let r = install(nbt, on, &rel);
            // a link lost while its installer runs: the upload stays, the installer may still be using it
            if r.as_ref().is_err_and(|e| !e.starts_with(RUNNING)) {
                unstage(nbt, on);
            }
            r?;
            if let Err(e) = reboot_now(&rel) {
                println!("\nCarPlay Advanced Settings is installed. Only the automatic restart did not work ({e}).");
                println!("Restart it yourself: turn the ignition off, wait until the screen is dark, then on again.");
            }
            Ok(())
        }
        "uninstall" if !cpa_installed(nbt, on)? => {
            Ok(println!("CarPlay Advanced Settings: Not installed: nothing to remove.{}", if aa_installed(nbt, on)? {
                " Android Auto (NBT-AAD) is installed: to remove it, click Remove on Android Auto." } else { "" }))
        }
        "uninstall" => {
            let rel = release()?;
            if uninstall(nbt, on, &rel)? {
                reboot_now(&rel)?;
            }
            Ok(())
        }
        // Android Auto on and CarPlay Advanced not: said without the package
        "check" if aa_installed(nbt, on)? && !cpa_installed(nbt, on)? => {
            Ok(println!("NBT EVO head unit: what is installed (reads only)\n\nTo do:\n  - CarPlay Advanced Settings is not installed. Android Auto (NBT-AAD) is: only one of them at a time (pick Android Auto to see it)."))
        }
        "check" => check(nbt, on, &release()?),
        "logs" => save_logs(nbt, on, &release()?, &std::env::current_dir().unwrap_or_default().join(format!("nbtevo-logs-{}.zip", now()))),
        // the restart: the project's own when it is installed, else iDrive's appreset (nothing uploaded)
        _ if cpa_installed(nbt, on)? => reboot_now(&release()?),
        _ => crate::evoaa::appreset(o, nbt, on),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "x\nsupported_table() {\n    cat <<'EOF'\n# software file sha256\nA_1  HmiMain3D  aa\nA_1  libconn_carplay.so  cc\nA_1  scan  none\n\
        B_2  HmiMain3D  bb\nB_2  fullscreen  pbw1607\nC_3  HmiMain3D  dd\nC_3  other  x\nEOF\n}\n";

    #[test]
    fn software_by_hash() {
        let t = supported_table(TABLE);
        assert_eq!(t.len(), 7);
        assert_eq!(supported_as(&t, "aa", "cc").as_deref(), Some("A_1"));
        assert_eq!(supported_as(&t, "aa", "zz"), None); // the CarPlay library must match too
        assert_eq!(supported_as(&t, "bb", "missing").as_deref(), Some("B_2")); // no library row: any
        assert_eq!(supported_as(&t, "dd", "cc"), None); // a row kind it does not know: no
        assert_eq!(supported_as(&t, "ee", "cc"), None);
        assert!(supported_table("no table").is_empty());
        let odd = TABLE.replace("A_1  libconn_carplay.so  cc", "A_1  libconn_carplay.so  cc  extra");
        assert_eq!(supported_as(&supported_table(&odd), "aa", "cc"), None); // a row it cannot read: no match
    }

    #[test]
    fn idrive6_signature() {
        let mut hmi = vec![0u8; 1000];
        assert!(!is_id6(&hmi));
        let sig = unhex("711c09e308009015003090e50c3093e533ff2fe1000050e301e0a013");
        hmi[500..500 + sig.len()].copy_from_slice(&sig);
        assert!(is_id6(&hmi));
        hmi[500 + sig.len() - 1] = 0x14;
        assert!(!is_id6(&hmi));
    }

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, d) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn release_checks() {
        let base = [(format!("{DIR}/{SCRIPT}"), "s"), (format!("{DIR}/plugin/CarPlayMenu.manifest"), "m"),
                    (format!("{DIR}/plugin/libcpreboot.so"), "r"), (format!("{DIR}/plugin/boot.sh"), "b"), (format!("{DIR}/src/x.cpp"), "c")];
        let mk = |extra: &[(String, &str)]| zip_of(&base.iter().chain(extra).map(|(n, d)| (n.as_str(), d.as_bytes())).collect::<Vec<_>>());
        let r = read_release(&mk(&[])).unwrap();
        assert_eq!((r.script, r.plugin.len()), (b"s".to_vec(), 3)); // sources are not sent
        assert!(read_release(&mk(&[("other/x".into(), "x")])).err().unwrap().contains("outside"));
        assert!(read_release(&mk(&[(format!("{DIR}/plugin/a b"), "x")])).err().unwrap().contains("odd"));
        assert!(read_release(&zip_of(&[(&format!("{DIR}/plugin/boot.sh"), b"b")])).err().unwrap().contains("no carplay-advanced.sh"));
        assert!(read_release(b"not a zip").is_err());
    }

    /// the real release, when it is on this PC (research copy): its sha256, files and list of known software
    #[test]
    fn real_release_matches() {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/nbtevo/rel").join(PACKAGE.file);
        let Ok(data) = std::fs::read(&p) else { return };
        assert_eq!(sha256_hex(&data), PACKAGE.sha256);
        let r = read_release(&data).unwrap();
        assert_eq!(r.plugin.len(), 16);
        let t = supported_table(&String::from_utf8_lossy(&r.script));
        assert_eq!(t.iter().filter(|(_, f, _)| f == "HmiMain3D").count(), 7);
        assert_eq!(supported_as(&t, "81343a9349384b790f40510bc6ca6b89aa5efb6d3253fad0e590f296b5e348fb",
                                "062a20f49fc4f4bab1a7e3b9a5910d12ba8e6b70895a434291c20d83ee0a5f85").as_deref(), Some("ID5_1703-490-1650ZD_Build_139"));
        let script = String::from_utf8_lossy(&r.script);
        for need in [STAGE, HMI_VERSION, HMI_BIN, CONN_LIB, "711c09e308009015003090e50c3093e533ff2fe1000050e3", "SUCCESS: $ACTION completed"] {
            assert!(script.contains(need), "{need}");
        }
    }
}
