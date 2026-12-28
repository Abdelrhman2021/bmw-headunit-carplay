//! More apps from other authors, each its official release, checked against its sha256 and never changed:
//! - NBT EVO: HUD Plus by LeongKY (https://github.com/LeongKY/HUD-Plus, MIT; its menu plugin libHUDPlus.so PolyForm
//!   Noncommercial 1.0.0). Installed by the release's own head-unit script (scripts/Install-F15HudPlus.ps1, the part it
//!   sends to the car), filled in the way that script's computer half fills it: profile Automatic, iDrive restart on.
//! - EntryNav2: BoostDeck, ShiftDeck and Engine Fault Codes by CallMeLewis (https://github.com/CallMeLewis/EntryNav-Apps,
//!   MIT), each its own archive with its own setup.sh, run as the project's docs/INSTALLING.md says (check, install;
//!   uninstall keeps the settings).
//! - NBT: myNBT iD4 Apps by Kammelleon (https://github.com/Kammelleon/myNBT-iD4-Apps): its own Apps Manager is opened.
//! - NBT EVO: ID6 Apps by CalgonDD (https://github.com/CalgonDD/Custom-ID6-Apps, PolyForm Strict): its own Windows installer is opened,
//!   the user ticks the apps there (it fits each app to the car's screen and checks the car's software itself).
//! Every command is a fixed text: nothing typed or read from the car goes into one.
use crate::{official_package, Nbt, Opts, Package, LINK, R};
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

pub const HUD_VERSION: &str = "1.0.9";
pub const HUD_PACKAGE: Package = Package {
    prefix: "hud-plus-v", ext: ".zip", file: "HUD-Plus-v1.0.9-Windows.zip",
    url: "https://github.com/LeongKY/HUD-Plus/releases/download/v1.0.9/HUD-Plus-v1.0.9-Windows.zip",
    sha256: "5ece1e36d96655446b741fc7f219297c07b601b48f5c482a5954f19a7f5f2cbb",
    sha_hook: "NBT_TEST_HUD_SHA256", url_hook: "NBT_HUD_URL", what: "HUD Plus package (NBT EVO)",
};
const HUD_DIR: &str = "/var/opt/hmi/data/ID5/Plugins/HUDPlus";
const HUD_RUN: &str = "/var/opt/hmi/data/ID5/.nbt-carplay-hudplus.sh";
const HUD_DONE: &str = "=== HUD Plus operation complete ===";

pub const EN_VERSION: &str = "0.1.3";
/// one EntryNav-Apps app: its id (archive and folder name), its plugin folder, its name in the Apps list
pub struct EnApp {
    pub id: &'static str,
    plugin: &'static str,
    pub name: &'static str,
    pub package: Package,
}
macro_rules! en_app {
    ($id:literal, $plugin:literal, $name:literal, $sha:literal, $hook:literal, $url:literal) => {
        EnApp { id: $id, plugin: $plugin, name: $name, package: Package {
            prefix: concat!($id, "-0.1.3"), ext: ".tar", file: concat!($id, "-0.1.3-armhf.tar"),
            url: concat!("https://github.com/CallMeLewis/EntryNav-Apps/releases/download/v0.1.3/", $id, "-0.1.3-armhf.tar"),
            sha256: $sha, sha_hook: $hook, url_hook: $url, what: concat!($name, " package (EntryNav2)"),
        } }
    };
}
pub static EN_APPS: [EnApp; 3] = [
    en_app!("boostdeck", "BoostDeck", "BoostDeck", "2ec83aee45b2cb3d9ff54dab8d1ee95d5c62437af543d1743992665509c39699", "NBT_TEST_BOOSTDECK_SHA256", "NBT_BOOSTDECK_URL"),
    en_app!("shiftdeck", "ShiftDeck", "ShiftDeck", "eac5a47863a99928235caa6b46c1e67257b3447e9d471e016b173e40e85f49d1", "NBT_TEST_SHIFTDECK_SHA256", "NBT_SHIFTDECK_URL"),
    en_app!("engine-codes", "EngineCodes", "Engine Fault Codes", "ac4aae694b3aab983de040c106060de8e360acabe941580c102aee015b8c768a", "NBT_TEST_ENGINECODES_SHA256", "NBT_ENGINECODES_URL"),
];

pub const ID6_VERSION: &str = "2.1.2";
pub const ID6_PACKAGE: Package = Package {
    prefix: "id6-app-installer-windows", ext: ".zip", file: "ID6-App-Installer-Windows-x64.zip",
    url: "https://github.com/CalgonDD/Custom-ID6-Apps/releases/download/v2.1.2/ID6-App-Installer-Windows-x64.zip",
    sha256: "1cd04c79ca27ae0d0aa7b188797f2946ceb3a15e47aa913bc5f26d1ff2c475c8",
    sha_hook: "NBT_TEST_ID6_SHA256", url_hook: "NBT_ID6_URL", what: "ID6 App Installer (NBT EVO)",
};
const ID6_EXE: &str = "ID6 App Installer.exe";

pub const MYNBT_VERSION: &str = "1.3.3";
pub const MYNBT_PACKAGE: Package = Package {
    prefix: "mynbt-apps-manager", ext: ".exe", file: "myNBT-Apps-Manager-1.3.3.exe",
    url: "https://github.com/Kammelleon/myNBT-iD4-Apps/releases/download/v1.3.3/myNBT-Apps-Manager-1.3.3.exe",
    sha256: "98fdc67ecbdfbee21f0d97a0f4a2a3f12033a5815de39e3fa8bc69368cfd053e",
    sha_hook: "NBT_TEST_MYNBT_SHA256", url_hook: "NBT_MYNBT_URL", what: "myNBT Apps Manager (NBT)",
};

/// Bavarian SSH Client (NBT EVO): free, by its own author at ssh.bavarian-aa.uk. Its page names the sha256 of each download;
/// the download name has no version in it, so a new release there fails this check until the pin below is moved.
pub const BAV_SSH_VERSION: &str = "0.2.3";
pub const BAV_SSH_PACKAGE: Package = Package {
    prefix: "bavarian-ssh-client-windows", ext: ".zip", file: "bavarian-ssh-client-windows.zip",
    url: "https://ssh.bavarian-aa.uk/downloads/bavarian-ssh-client-windows.zip",
    sha256: "737c5f0dbcf48831fd4230d90b894ee3df8a7d69e8a62553393a92e8a7880369",
    sha_hook: "NBT_TEST_BAVSSH_SHA256", url_hook: "NBT_BAVSSH_URL", what: "Bavarian SSH Client (NBT EVO)",
};
const BAV_SSH_EXE: &str = "bavarian-ssh-client.exe";

fn read_file(path: &PathBuf) -> R<Vec<u8>> {
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

// ---------------------------------------------------------------------------------------------------------------
// HUD Plus (NBT EVO)

/// every file of the release zip, by its path below the top folder
pub(crate) fn zip_files(data: &[u8], file: &str) -> R<Vec<(String, Vec<u8>)>> {
    let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| format!("Payload damaged: {file} ({e})"))?;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("Payload damaged: {file} ({e})"))?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().map_err(|e| format!("Payload damaged: {file} ({e})"))?.split_once('/').map(|(_, r)| r.to_string()).unwrap_or_default();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| format!("Payload damaged: {file} ({e})"))?;
        out.push((name, buf));
    }
    Ok(out)
}

/// The release's own head-unit script, filled in as its Install-F15HudPlus.ps1 fills it, and what goes to its stdin.
/// operation: Install, Update or Uninstall.
fn hud_script(data: &[u8], operation: &str) -> R<(String, Vec<u8>)> {
    let files = zip_files(data, HUD_PACKAGE.file)?;
    let get = |p: &str| files.iter().find(|(n, _)| n == p).map(|(_, d)| d.clone())
        .ok_or_else(|| format!("Payload damaged: {p} is not in {}.", HUD_PACKAGE.file));
    let text = |p: &str| get(p).map(|d| String::from_utf8_lossy(&d).replace('\r', ""));
    let ps1 = text("scripts/Install-F15HudPlus.ps1")?;
    let remote = ps1.split_once("$remote = @'\n").and_then(|(_, r)| r.split_once("\n'@")).map(|(r, _)| r.to_string())
        .ok_or("Payload damaged: the head-unit part of Install-F15HudPlus.ps1 was not found.")?;
    let menu = text("plugin/HUDPlus.xml")?.trim_end().to_string();
    let manifest = text("plugin/HUDPlus.manifest")?.trim_end().to_string();
    // the version label the script checks: <label id="158" text="V1.2.3"/>
    let version = menu.split("id=\"158\"").nth(1).and_then(|r| r.split("text=\"").nth(1)).and_then(|r| r.split('"').next())
        .filter(|v| v.starts_with('V') && v[1..].split('.').count() == 3 && v[1..].split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        .ok_or("Payload damaged: the HUD Plus menu version is missing.")?.to_string();
    let (mut payload, mut cases) = (Vec::new(), Vec::new());
    let (mut image_off, mut image_size) = (0, 0);
    if operation != "Uninstall" {
        for p in ["F15", "F30"] {
            let dir = format!("out/{}-hud-plus", p.to_lowercase());
            let (plugin, worker) = (get(&format!("{dir}/libHUDPlus.so"))?, get(&format!("{dir}/hudplus-worker.so"))?);
            cases.push(format!("        {p}) plugin_offset={}; plugin_size={}; worker_offset={}; worker_size={} ;;",
                payload.len(), plugin.len(), payload.len() + plugin.len(), worker.len()));
            payload.extend_from_slice(&plugin);
            payload.extend_from_slice(&worker);
        }
        // the image database: the two menu pictures in a zip, as the script's computer half makes it
        let mut images = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for n in ["55001.png", "55002.png"] {
            images.start_file(n, opt).map_err(|e| e.to_string())?;
            images.write_all(&get(&format!("plugin/images/{n}"))?).map_err(|e| e.to_string())?;
        }
        let images = images.finish().map_err(|e| e.to_string())?.into_inner();
        (image_off, image_size) = (payload.len(), images.len());
        payload.extend_from_slice(&images);
    }
    // the same replacements, in the same order
    let script = remote.replace("HUDPLUS_OPERATION", operation).replace("HUDPLUS_REQUESTED_PROFILE", "Auto")
        .replace("PROFILE_PAYLOAD_CASES", &cases.join("\n")).replace("AA_SESSION_PRIORITY", "0").replace("RESTART_IDRIVE", "1")
        .replace("PAYLOAD_SIZE", &payload.len().to_string()).replace("WORKER_SIZE", "0")
        .replace("IMAGE_DB_OFFSET", &image_off.to_string()).replace("IMAGE_DB_SIZE", &image_size.to_string())
        .replace("HUDPLUS_VERSION", &version).replace("MANIFEST_XML", &manifest).replace("MENU_XML", &menu);
    Ok((script, payload))
}

fn hud_installed(nbt: &Nbt, on: &str) -> R<bool> {
    Ok(nbt.read(&format!("{on}/bin/ksh -c '[ -f {HUD_DIR}/HUDPlus.manifest ] && echo HUD_ON; true'"))?.contains("HUD_ON"))
}

fn hud_job(o: &Opts, nbt: &Nbt, on: &str) -> R<()> {
    let installed = hud_installed(nbt, on)?;
    let operation = match (o.action.as_str(), installed) {
        ("install", false) => "Install",
        ("install", true) => "Update",
        ("uninstall", false) => return Ok(println!("HUD Plus: Not installed: nothing to remove.")),
        ("uninstall", true) => "Uninstall",
        ("check", i) => return Ok(println!("NBT EVO head unit: HUD Plus {}", if i { "is installed. iDrive: My Vehicle > HUD Plus." } else { "is not installed." })),
        _ => return crate::evoaa::appreset(o, nbt, on),
    };
    let data = read_file(&official_package(&o.exe_dir, &HUD_PACKAGE)?)?;
    let (script, payload) = hud_script(&data, operation)?;
    println!("NBT EVO head unit: HUD Plus {HUD_VERSION} by LeongKY: {operation}");
    if operation != "Uninstall" {
        println!("  note    For cars with the factory head-up display. The HUD layout is found by itself (wide F15 or F30).");
    }
    let (code, _) = nbt.run(&format!("{on}/bin/ksh -c 'cat > {HUD_RUN}'"), script.as_bytes(), false)?;
    if code != 0 {
        return Err("Could not write to the head unit (storage full or read-only?). Nothing was installed.".into());
    }
    // all of it on hu-omap, the clean-up too (from hu-jacinto `on` took only the first command)
    let r = nbt.run_t(&format!("{on}/bin/ksh -c '/bin/ksh {HUD_RUN} 2>&1; R=$?; rm -f {HUD_RUN}; exit $R'"), &payload, false, 240);
    let (code, out) = match r {
        Ok(v) => v,
        Err(e) if e.starts_with(LINK) => return Err(format!("{e}: the link dropped while HUD Plus was working on the head unit. \
            It finishes or puts everything back by itself. Wait 2 minutes, then click Install again.")),
        Err(e) => return Err(e),
    };
    let out = String::from_utf8_lossy(&out).into_owned();
    out.lines().filter(|l| !l.trim().is_empty()).for_each(|l| println!("    {l}"));
    if code != 0 || !out.contains(HUD_DONE) {
        let last = out.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim();
        return Err(format!("HUD Plus said: {last} Nothing was changed."));
    }
    println!("\nDone. iDrive restarts by itself (about a minute).");
    if operation == "Uninstall" {
        println!("HUD Plus is removed. Its settings are kept on the head unit (HUDPlusUninstalled).");
    } else {
        println!("Then: My Vehicle > HUD Plus > tick HUD+ Enable. Untick it before you update or remove HUD Plus.");
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// EntryNav-Apps (EntryNav2)

/// the last line the app's setup.sh said, for the error
fn last_line(out: &str) -> String {
    out.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim().to_string()
}

fn setup(nbt: &Nbt, cmd: &str, secs: u64) -> R<(i32, String)> {
    let (code, out) = nbt.run_t(&format!("{cmd} < /dev/null 2>&1"), b"", false, secs)?;
    let out = String::from_utf8_lossy(&out).into_owned();
    out.lines().filter(|l| !l.trim().is_empty()).for_each(|l| println!("    {l}"));
    Ok((code, out))
}

fn en_job(o: &Opts, nbt: &Nbt, app: &EnApp) -> R<()> {
    let installed_setup = format!("/opt/hmi/data/ro/Plugins/{}/setup.sh", app.plugin);
    let installed = nbt.read(&format!("[ -f {installed_setup} ] && echo APP_ON; true"))?.contains("APP_ON");
    match o.action.as_str() {
        "install" => {
            let data = read_file(&official_package(&o.exe_dir, &app.package)?)?;
            let (tar, dir) = (app.package.file, format!("{}-{EN_VERSION}", app.id));
            println!("EntryNav2 head unit: {} {EN_VERSION} by CallMeLewis (EntryNav-Apps){}", app.name, if installed { ": update" } else { "" });
            println!("  copy    {tar} ({} KB) to the head unit's memory", data.len() / 1024);
            let (_, got) = nbt.run(&format!("cat > /tmp/{tar} && wc -c < /tmp/{tar}"), &data, true)?;
            if String::from_utf8_lossy(&got).trim() != data.len().to_string() {
                return Err(format!("{LINK} (the package arrived incomplete)"));
            }
            let clean = || { let _ = nbt.run(&format!("rm -rf /tmp/{dir} /tmp/{tar}"), b"", false); };
            let (code, _) = nbt.run(&format!("cd /tmp/ && rm -rf {dir} && tar -xf {tar}"), b"", false)?;
            if code != 0 {
                clean();
                return Err(format!("{LINK} (the package did not unpack on the head unit)"));
            }
            println!("  check   the app's own check (writes nothing):");
            let (code, out) = setup(nbt, &format!("sh /tmp/{dir}/setup.sh check"), 120)?;
            if code != 0 {
                clean();
                return Err(format!("{} cannot be installed on this head unit yet: {} Nothing was installed.", app.name, last_line(&out)));
            }
            println!("  install");
            let (code, out) = setup(nbt, &format!("sh /tmp/{dir}/setup.sh install"), 300)?;
            clean();
            if code != 0 {
                return Err(format!("{} was not installed: {} The app's own installer puts everything back when it stops.", app.name, last_line(&out)));
            }
            println!("\n{} is installed. After the restart: My Vehicle > {}.", app.name, app.name);
        }
        "uninstall" if !installed => return Ok(println!("{}: Not installed: nothing to remove.", app.name)),
        "uninstall" => {
            println!("EntryNav2 head unit: remove {} (its settings stay)", app.name);
            let (code, out) = setup(nbt, &format!("sh {installed_setup} uninstall"), 300)?;
            if code != 0 {
                return Err(format!("{} was not removed: {}", app.name, last_line(&out)));
            }
        }
        "check" => return Ok(println!("EntryNav2 head unit: {} {}", app.name, if installed { "is installed." } else { "is not installed." })),
        _ => {}
    }
    if let Err(e) = crate::entrynav2::reboot(nbt) {
        println!("Only the automatic restart did not work ({e}). Restart it yourself: hold iDrive's on/off button about 30 s.");
    }
    Ok(())
}

/// an Apps-list job for one of these apps on an EntryNav2 / NBT EVO; None: the id is not one of them
pub fn run(o: &Opts, nbt: &Nbt, on: Option<&str>, app: &str) -> Option<R<()>> {
    match (app, on) {
        ("hudplus", Some(on)) => Some(hud_job(o, nbt, on)),
        ("hudplus", None) => Some(Err("HUD Plus is for an NBT EVO (iDrive 5/6). Nothing was sent.".into())),
        (id, None) => EN_APPS.iter().find(|a| a.id == id).map(|a| en_job(o, nbt, a)),
        (id, Some(_)) if EN_APPS.iter().any(|a| a.id == id) => Some(Err("This app is for an EntryNav2. Nothing was sent.".into())),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// ID6 Apps (NBT EVO): the author's own installer

/// Unpacks the official installer next to this app (only the files of the checked release) and opens it.
pub fn id6_open(o: &Opts) -> R<()> {
    #[cfg(not(windows))]
    return Err("ID6 Apps is a Windows-only tool (it runs a Windows .exe installer). Run NBT CarPlay on Windows to use it.".into());
    #[allow(unreachable_code)]
    let dir = o.exe_dir.join("packages").join(format!("ID6-App-Installer-{ID6_VERSION}"));
    let exe = dir.join(ID6_EXE);
    if !exe.is_file() {
        println!("The ID6 App Installer is about 780 MB (1.6 GB on this laptop): the first time this takes some minutes.");
    }
    let zip = official_package(&o.exe_dir, &ID6_PACKAGE)?;
    unpack_zip(&zip, ID6_PACKAGE.file, &dir)?;
    if !exe.is_file() {
        return Err(format!("Payload damaged: {ID6_EXE} is not in {}.", ID6_PACKAGE.file));
    }
    println!("ID6 Apps {ID6_VERSION} by CalgonDD: its own installer, checked, in {}", dir.display());
    if crate::test_hook("NBT_TEST_NO_LAUNCH").is_none() {
        std::process::Command::new(&exe).current_dir(&dir).spawn().map_err(|e| format!("could not open {ID6_EXE}: {e}"))?;
    }
    println!("Opened. In it: Find car (it fills in the usual password; yours is another one: For experts), add the apps you \
        want, Install. When it says the files are verified, restart iDrive with the volume knob.");
    println!("Leave Strobe (MStrobe) and MApps off: they flash the car's outside lights. xDrive and DPF are test versions that change \
        things on the car (xDrive, particle filter): only if you want to test them.");
    Ok(())
}

/// myNBT Apps Manager (original NBT): the author's own portable program, checked and opened unchanged where it lies.
pub fn mynbt_open(o: &Opts) -> R<()> {
    #[cfg(not(windows))]
    return Err("myNBT Apps Manager is a Windows-only tool (it is a Windows .exe). Run NBT CarPlay on Windows to use it.".into());
    #[allow(unreachable_code)]
    // a copy in its own folder: the manager updates itself by replacing its own file, and that update has to stay
    let dir = o.exe_dir.join("packages").join("myNBT-Apps-Manager");
    let exe = dir.join("myNBT-Apps-Manager.exe");
    if exe.is_file() {
        println!("myNBT Apps Manager by Kammelleon: the copy already here (it updates itself): {}", exe.display());
    } else {
        println!("The myNBT Apps Manager is about 130 MB: the first time this takes a minute.");
        let from = official_package(&o.exe_dir, &MYNBT_PACKAGE)?;
        let tmp = dir.join("new.part"); // whole or not at all
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&from, &tmp)).and_then(|_| std::fs::rename(&tmp, &exe))
            .map_err(|e| format!("cannot save {}: {e}", exe.display()))?;
        println!("myNBT Apps Manager {MYNBT_VERSION} by Kammelleon: checked, unchanged: {}", exe.display());
    }
    if crate::test_hook("NBT_TEST_NO_LAUNCH").is_none() {
        std::process::Command::new(&exe).current_dir(&dir).spawn().map_err(|e| format!("could not open {}: {e}", MYNBT_PACKAGE.file))?;
    }
    println!("Opened (it can take some seconds). In it: Auto-connect finds the head unit, type its root password (the NBT \
        default is {}), Connect, pick an app, Install, then Restart NBT. Keep the ignition on for 2 minutes after the restart.",
        crate::DEFAULT_PASSWORD);
    println!("Leave its \"Android Auto and CarPlay\" alone: that is another version and would replace the CarPlay installed here.");
    Ok(())
}

/// Bavarian SSH Client: its official zip, checked, unpacked next to this app and opened unchanged. It finds the car over
/// the ENET cable and opens SSH until the next restart (nothing kept on the head unit).
pub fn bav_ssh_open(o: &Opts) -> R<()> {
    #[cfg(windows)]
    {
        let zip = official_package(&o.exe_dir, &BAV_SSH_PACKAGE)?;
        let dir = o.exe_dir.join("packages").join(format!("Bavarian-SSH-Client-{BAV_SSH_VERSION}"));
        unpack_zip(&zip, BAV_SSH_PACKAGE.file, &dir)?;
        let exe = dir.join(BAV_SSH_EXE);
        if !exe.is_file() {
            return Err(format!("Payload damaged: {BAV_SSH_EXE} is not in {}.", BAV_SSH_PACKAGE.file));
        }
        println!("Bavarian SSH Client {BAV_SSH_VERSION} by its author (ssh.bavarian-aa.uk): checked, unchanged, in {}", dir.display());
        if crate::test_hook("NBT_TEST_NO_LAUNCH").is_none() {
            std::process::Command::new(&exe).current_dir(&dir).spawn().map_err(|e| format!("could not open {BAV_SSH_EXE}: {e}"))?;
        }
        println!("Opened. If Windows warns: More info, Run anyway (the author does not sign it). In it: leave Car IP blank, \
            Enable SSH. SSH stays on until the head unit restarts. Then leave Root password empty here and click Check.");
    }
    #[cfg(not(windows))]
    {
        // Bavarian SSH Client has macOS builds — open the download page for the user
        let url = "https://ssh.bavarian-aa.uk";
        println!("Bavarian SSH Client {BAV_SSH_VERSION} by its author ({url}): opening the download page.");
        println!("Download the macOS version from that site, then run it.");
        if crate::test_hook("NBT_TEST_NO_LAUNCH").is_none() {
            std::process::Command::new("open").arg(url).spawn()
                .map_err(|e| format!("could not open {url}: {e}"))?;
        }
        println!("In it: leave Car IP blank, Enable SSH. SSH stays on until the head unit restarts. \
            Then leave Root password empty here and click Check.");
    }
    Ok(())
}

// iDrive 7 / 8 (MGU): the mgu Store by Robert Nisipeanu and IterioDev (https://github.com/robertnisipeanu/mgu-store,
// GPL-3.0-or-later). Its own Windows installer (mgu-install, from the release named "installer") is opened in a window
// of its own: it finds the head unit, asks for root's SSH key, installs the Store and asks before it restarts the unit.
// Every app (idrive7-apps, idrive-apps, car-apps, ...) is then picked on the car's screen.
pub const MGU_VERSION: &str = "2026-12-27"; // the installer release's date: it has no version number of its own
pub const MGU_PACKAGE: Package = Package {
    prefix: "mgu-install-windows-x64", ext: ".exe.gz", file: "mgu-install-windows-x64.exe.gz",
    url: "https://github.com/robertnisipeanu/mgu-store/releases/download/installer/mgu-install-windows-x64.exe.gz",
    sha256: "04dddf7af23f71edbc8ed6d5b7173d147ebfaf9e0c2b69b42300efe7af783a07",
    sha_hook: "NBT_TEST_MGU_SHA256", url_hook: "NBT_MGU_URL", what: "mgu Store installer (iDrive 7 / 8)",
};

/// a release's files into dir; one already there and the same is kept, and files the program made there itself stay
fn unpack(dir: &std::path::Path, files: &[(PathBuf, Vec<u8>)]) -> R<()> {
    for (name, data) in files {
        let path = dir.join(name);
        // already there and the same: kept (the installer keeps its own settings beside it)
        if std::fs::read(&path).map(|d| &d == data).unwrap_or(false) {
            continue;
        }
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("cannot make {}: {e}", p.display()))?;
        }
        std::fs::write(&path, data).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
    }
    Ok(())
}

// iDrive 7 / 8: root SSH, once per head unit, with MGU-SSH by cauliflowermossgrape
// (https://github.com/cauliflowermossgrape/idrive7-8-ssh-root, Unlicense): its official Windows release, checked and
// opened unchanged (as administrator, as its author asks), in a folder of its own next to this app. The keys it saves
// stay in its own data folder there; the Store's installer below is pointed at them.
pub const MGU_SSH_VERSION: &str = "1.4.1";
pub const MGU_SSH_PACKAGE: Package = Package {
    prefix: "mgu-ssh-windows", ext: ".zip", file: "MGU-SSH-windows.zip",
    url: "https://github.com/cauliflowermossgrape/idrive7-8-ssh-root/releases/download/v1.4.1/MGU-SSH-windows.zip",
    sha256: "104c8d6e495646c381cf2c9a54b2ef9fec92984cd69e740a1ed458b94bf41e84",
    sha_hook: "NBT_TEST_MGUSSH_SHA256", url_hook: "NBT_MGUSSH_URL", what: "MGU-SSH (iDrive 7 / 8 root SSH)",
};
const MGU_KEY: &str = concat!("id", "_rsa"); // the file name MGU-SSH saves root's key under, per car

fn mgu_ssh_dir(o: &Opts) -> PathBuf {
    o.exe_dir.join("packages").join(format!("MGU-SSH-{MGU_SSH_VERSION}"))
}

/// the root keys MGU-SSH saved, one per car (data/enrollments/<VIN>/<key>), newest first
fn mgu_keys(o: &Opts) -> Vec<PathBuf> {
    // also in the folder of an earlier MGU-SSH version: a newer one must not lose the car's key
    let mut keys: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(o.exe_dir.join("packages"))
        .into_iter().flatten().flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("MGU-SSH-"))
        .filter_map(|d| std::fs::read_dir(d.path().join("MGU-SSH").join("data").join("enrollments")).ok())
        .flatten().flatten()
        .map(|e| e.path().join(MGU_KEY))
        .filter(|k| k.is_file())
        .map(|k| (std::fs::metadata(&k).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), k))
        .collect();
    keys.sort_by(|a, b| b.0.cmp(&a.0));
    keys.into_iter().map(|k| k.1).collect()
}

pub fn mgu_ssh_open(o: &Opts) -> R<()> {
    #[cfg(not(windows))]
    return Err("MGU-SSH is a Windows-only tool (it runs MGU-SSH.exe as administrator). Run NBT CarPlay on Windows to use it.".into());
    #[allow(unreachable_code)]
    let zip = official_package(&o.exe_dir, &MGU_SSH_PACKAGE)?;
    let dir = mgu_ssh_dir(o);
    let exe = dir.join("MGU-SSH").join("MGU-SSH.exe");
    unpack_zip(&zip, MGU_SSH_PACKAGE.file, &dir)?;
    if !exe.is_file() {
        return Err(format!("Payload damaged: MGU-SSH/MGU-SSH.exe is not in {}.", MGU_SSH_PACKAGE.file));
    }
    let at = exe.parent().unwrap_or(&dir).to_path_buf();
    println!("MGU-SSH {MGU_SSH_VERSION} by cauliflowermossgrape: its own program, checked, in {}", at.display());
    if crate::test_hook("NBT_TEST_NO_LAUNCH").is_some() {
        println!("would run as administrator: {}", exe.display());
    } else {
        // as administrator, as its author asks: Windows then uses the 169.254.x.x address on the ENET cable
        let q = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
        let ps = format!("Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs", q(&exe), q(&at));
        let ok = crate::system_cmd(r"System32\WindowsPowerShell\v1.0\powershell.exe").args(["-NoProfile", "-Command", &ps]).status()
            .map_err(|e| format!("could not open MGU-SSH: {e}"))?;
        if !ok.success() {
            return Err("MGU-SSH was not opened: Windows asked to let it make changes and got No. Click again and answer Yes.".into());
        }
    }
    println!("Opened (Windows asks to let it make changes: Yes). In it, once per head unit:");
    println!("1. Back up the coding first (its preflight, or E-Sys): the flash clears the head unit's coding.");
    println!("2. A battery charger on the car, ignition on, ENET cable in. Then its one-click flow: it flashes, turns SSH on for good and saves root's key.");
    println!("3. Never run the flash again on that car. SSH stopped answering? Its Enable (no flash). Stuck on the programming screen? Its Recovery > exit-prog.");
    println!("4. Settings reset? Recode the head unit from your backup. Then mgu Store > Open installer here: it uses that key by itself.");
    Ok(())
}

// NBT EVO: root SSH with nbt-evo-ssh-unlocker by Xayanix (https://github.com/Xayanix/nbt-evo-ssh-unlocker; the author
// gave esysmax.com permission to use it in NBT CarPlay: notices/PERMISSION-xayanix-nbt-evo-ssh-unlocker.txt). Its files at
// one commit, each sha256-pinned and unchanged, opened with its own launcher (it needs Python 3). Its starter.cfg fits
// NBT EVO software 007.xxx only: the head unit's version is read first (read-only, SVK) and anything else is refused.
pub const EVO_SSH_COMMIT: &str = "1791228bb5d8";
macro_rules! xay_file {
    ($prefix:literal, $name:literal, $ext:literal, $sha:literal, $hook:literal) => {
        Package { prefix: $prefix, ext: $ext, file: concat!($name, $ext),
            url: concat!("https://raw.githubusercontent.com/Xayanix/nbt-evo-ssh-unlocker/1791228bb5d8/", $name, $ext),
            sha256: $sha, sha_hook: $hook, url_hook: "NBT_EVOSSH_URL", what: "NBT-Evo SSH Unlocker file" }
    };
}
pub static EVO_SSH_FILES: [Package; 3] = [
    xay_file!("nbt_optdebug_flash", "nbt_optdebug_flash", ".py", "1bb80ecab6f209364ed9d498407597aac5a9008ac9eb3a7599221470d652e426", "NBT_TEST_EVOSSH_FLASH_SHA256"),
    xay_file!("nbt_ssh_unlock_gui", "nbt_ssh_unlock_gui", ".py", "37f68e326ab0e87058617bf2279689b15077dc2064d4e796a4e698e0523c71ae", "NBT_TEST_EVOSSH_GUI_SHA256"),
    xay_file!("start_ssh_unlock", "Start_SSH_Unlock", ".bat", "6bc500fcd5adcc1791da3a41c528c52a5dcd53cc32c91a24f0b067a1142d5dd3", "NBT_TEST_EVOSSH_BAT_SHA256"),
];

/// the software versions (main.sub.patch) of the SWFL entries in an SVK (UDS 22 F1 01 answer after 62 F1 01):
/// [version][progDep][count u16][fingerprint][count x (class, id u32, main, sub, patch)], the entries last
fn svk_swfl(svk: &[u8]) -> R<Vec<(u8, u8, u8)>> {
    if svk.len() < 4 {
        return Err("the head unit's version list is too short".into());
    }
    let n = u16::from_be_bytes([svk[2], svk[3]]) as usize;
    let first = svk.len().checked_sub(n * 8).filter(|f| *f >= 4).ok_or("the head unit's version list is damaged")?;
    Ok(svk[first..].chunks(8).filter(|e| e[0] == 0x08).map(|e| (e[5], e[6], e[7])).collect())
}

/// 007.xxx on every software part: the tool's file fits. Anything else: never opened (a wrong starter.cfg = no boot)
fn evo_family_ok(swfl: &[(u8, u8, u8)]) -> Result<(), String> {
    let v = |e: &(u8, u8, u8)| format!("{:03}.{:03}.{:03}", e.0, e.1, e.2);
    if swfl.is_empty() {
        return Err("the head unit reported no software version".into());
    }
    match swfl.iter().find(|e| e.0 != 7) {
        None => Ok(()),
        Some(e) => Err(format!("software {} is not the 007.xxx family this tool is made for", v(e))),
    }
}

pub fn evo_ssh_open(o: &Opts) -> R<()> {
    // 1. read-only: is it an NBT EVO on software 007.xxx? (no session, no write: one read, 22 F1 01)
    let gw = crate::find_gateway(None, o.gateway.as_deref())?;
    println!("Reading the head unit's software version through the gateway {gw} (read only) ...");
    let r = crate::gateway_read(gw, 0x63, &[0x22, 0xF1, 0x01])?;
    if r.len() < 3 || r[..3] != [0x62, 0xF1, 0x01] {
        return Err(format!("The head unit did not give its software version ({:02X?}). Nothing was opened. \
            Ignition on, iDrive fully started, then click again.", &r[..r.len().min(3)]));
    }
    let swfl = svk_swfl(&r[3..])?;
    let list: Vec<String> = swfl.iter().map(|e| format!("{:03}.{:03}.{:03}", e.0, e.1, e.2)).collect();
    println!("Software parts: {}", list.join(", "));
    if let Err(why) = evo_family_ok(&swfl) {
        return Err(format!("Not opened: {why}. Its file would stop this head unit from starting. Nothing was changed."));
    }
    println!("NBT EVO software 007.xxx: the tool's file fits.");
    // 2. its files, checked, in a folder of their own
    let dir = o.exe_dir.join("packages").join(format!("nbt-evo-ssh-unlocker-{EVO_SSH_COMMIT}"));
    let mut files = Vec::new();
    for p in &EVO_SSH_FILES {
        files.push((PathBuf::from(p.file), read_file(&official_package(&o.exe_dir, p)?)?));
    }
    unpack(&dir, &files)?;
    println!("NBT-Evo SSH Unlocker by Xayanix ({EVO_SSH_COMMIT}): its own files, checked, in {}", dir.display());
    // 3. Python 3: the tool's own need
    let python = ["py", "python3", "python"].iter().any(|p| {
        let mut c = std::process::Command::new(p);
        c.arg("--version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        c.status().map(|s| s.success()).unwrap_or(false)
    });
    if !python && crate::test_hook("NBT_TEST_NO_LAUNCH").is_none() {
        #[cfg(windows)]
        return Err("This tool needs Python 3 on this laptop (its author's choice). Install it: open PowerShell and type  \
            winget install --id Python.Python.3.12 -e  then close and click Open SSH tool again.".into());
        #[cfg(not(windows))]
        return Err("This tool needs Python 3 on this laptop (its author's choice). Install it: brew install python3 \
            or download from python.org, then click Open SSH tool again.".into());
    }
    if crate::test_hook("NBT_TEST_NO_LAUNCH").is_some() {
        println!("would run: evo ssh unlocker in {}", dir.display());
    } else {
        #[cfg(windows)]
        {
            let bat = dir.join("Start_SSH_Unlock.bat");
            use std::os::windows::process::CommandExt;
            crate::system_cmd(r"System32\cmd.exe").arg("/c").arg(&bat).current_dir(&dir)
                .creation_flags(0x0000_0010).spawn().map_err(|e| format!("could not open the tool: {e}"))?;
        }
        #[cfg(not(windows))]
        {
            // run the Python script directly (the .bat file is a Windows launcher for it)
            let py = dir.join("nbt_ssh_unlock_gui.py");
            let python_cmd = if std::process::Command::new("python3").arg("--version")
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
                .status().map(|s| s.success()).unwrap_or(false) { "python3" } else { "python" };
            std::process::Command::new(python_cmd).arg(&py).current_dir(&dir)
                .spawn().map_err(|e| format!("could not open the tool: {e}"))?;
        }
    }
    println!("Opened. In it: Offline self-test (ALL PASS), Detect, Test (shows the car's VIN), tick I understand the risk,");
    println!("Unlock SSH and type UNLOCK. A battery charger on the car. The head unit restarts in about 50 s.");
    println!("Then here: Root password empty, click Check. To close SSH again: the tool's Restore factory (revert).");
    Ok(())
}

/// opens the mgu Store's installer for first-install (Install), uninstall (Remove) or status, in a console of its own:
/// it asks its own questions there (root's key, restart y/N) and keeps the window open at the end to be read
pub fn mgu_open(o: &Opts, cmd: &str) -> R<()> {
    #[cfg(not(windows))]
    return Err("mgu Store installer is a Windows-only tool (it runs a Windows .exe). Run NBT CarPlay on Windows to use it.".into());
    // the author replaces this file under the same address, so a sha256 that differs mostly means a newer one
    #[allow(unreachable_code)]
    let gz = official_package(&o.exe_dir, &MGU_PACKAGE).map_err(|e| if e.contains("(sha256 differs)") {
        "The mgu Store's author has put out a newer installer than this version of the app has checked. It was not opened.".into()
    } else { e })?;
    let mut exe_data = Vec::new();
    flate2::read::GzDecoder::new(Cursor::new(read_file(&gz)?)).read_to_end(&mut exe_data)
        .map_err(|e| format!("Payload damaged: {} ({e})", MGU_PACKAGE.file))?;
    if !exe_data.starts_with(b"MZ") {
        return Err(format!("Payload damaged: {} holds no Windows program.", MGU_PACKAGE.file));
    }
    let dir = o.exe_dir.join("packages").join(format!("mgu-install-{MGU_VERSION}"));
    let exe = dir.join("mgu-install.exe");
    if std::fs::read(&exe).map(|d| d != exe_data).unwrap_or(true) {
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        std::fs::write(&exe, &exe_data).map_err(|e| format!("cannot save {}: {e}", exe.display()))?;
    }
    println!("mgu Store installer ({MGU_VERSION}) by Robert Nisipeanu and IterioDev: checked, in {}", dir.display());
    // the key MGU-SSH saved here (newest car first): the installer signs in with it, no file window
    let key = mgu_keys(o).into_iter().next();
    if let Some(k) = &key {
        println!("Root's key from MGU-SSH: {}", k.display());
    }
    let id = key.map(|k| format!(" --identity \"{}\"", k.display())).unwrap_or_default();
    let line = format!("\"{}\" {cmd}{id} & echo. & pause", exe.display());
    if crate::test_hook("NBT_TEST_NO_LAUNCH").is_some() {
        println!("would run: {line}");
    } else {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            crate::system_cmd(r"System32\cmd.exe").arg("/c").raw_arg(format!("\"{line}\"")).current_dir(&dir)
                .creation_flags(CREATE_NEW_CONSOLE).spawn().map_err(|e| format!("could not open the installer: {e}"))?;
        }
    }
    match cmd {
        "first-install" => {
            println!("Opened in its own window. It finds the head unit (car Wi-Fi hotspot or ENET cable) and asks for root's SSH key:");
            println!("pick the key file (id_rsa) or the folder of the tool you opened SSH with. At the end answer y to restart the head unit.");
            println!("Then the Store tile is under Apps on the car's screen: pick, install and remove every app there.");
        }
        "uninstall" => println!("Opened in its own window: it lists what the Store put on the head unit and asks before it removes it (answer y)."),
        _ => println!("Opened in its own window: it shows what is installed and changes nothing."),
    }
    Ok(())
}

/// Every file of a checked release zip into `dir`, piece by piece: the ID6 installer alone is 770 MB. One that is there
/// already and the same is kept (a program keeps its own settings beside it, or is still open).
fn unpack_zip(zip: &std::path::Path, file: &str, dir: &std::path::Path) -> R<()> {
    let bad = |e: &dyn std::fmt::Display| format!("Payload damaged: {file} ({e})");
    let data = std::fs::File::open(zip).map_err(|e| format!("cannot read {}: {e}", zip.display()))?;
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(data)).map_err(|e| bad(&e))?;
    let mut names = Vec::new();
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| bad(&e))?;
        let name = f.enclosed_name().ok_or_else(|| bad(&"an unsafe file name"))?;
        if !f.is_dir() {
            names.push((i, dir.join(name), f.size()));
        }
    }
    for (i, path, size) in names {
        let old = std::fs::File::open(&path).ok().filter(|o| o.metadata().is_ok_and(|m| m.len() == size));
        if let Some(mut old) = old {
            if same_bytes(&mut z.by_index(i).map_err(|e| bad(&e))?, &mut old).map_err(|e| bad(&e))? {
                continue;
            }
        }
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("cannot make {}: {e}", p.display()))?;
        }
        let part = PathBuf::from(format!("{}.part", path.display())); // whole or not at all
        let done = std::fs::File::create(&part).and_then(|mut to| std::io::copy(&mut z.by_index(i)?, &mut to)).and_then(|_| std::fs::rename(&part, &path));
        if let Err(e) = done {
            let _ = std::fs::remove_file(&part);
            return Err(format!("cannot save {}: {e}", path.display()));
        }
    }
    Ok(())
}

fn same_bytes(a: &mut impl Read, b: &mut impl Read) -> std::io::Result<bool> {
    let (mut x, mut y) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hud_zip(ps1: &str) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        let files: [(&str, &[u8]); 9] = [
            ("scripts/Install-F15HudPlus.ps1", ps1.as_bytes()),
            ("plugin/HUDPlus.xml", b"<menu><label id=\"158\" text=\"V1.0.9\"/></menu>\r\n"),
            ("plugin/HUDPlus.manifest", b"<plugin><id>230</id></plugin>\n"),
            ("plugin/images/55001.png", b"png1"), ("plugin/images/55002.png", b"png2"),
            ("out/f15-hud-plus/libHUDPlus.so", b"P15"), ("out/f15-hud-plus/hudplus-worker.so", b"WORKER15"),
            ("out/f30-hud-plus/libHUDPlus.so", b"P30"), ("out/f30-hud-plus/hudplus-worker.so", b"WORKER30"),
        ];
        for (n, d) in files {
            z.start_file(format!("HUD-Plus-v1.0.9-Windows/{n}"), opt).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_zip_unpacks_piece_by_piece() {
        let dir = std::env::temp_dir().join(format!("nbt-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let make = |name: &str, files: &[(&str, &[u8])]| {
            let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (n, d) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            let p = dir.join(name);
            std::fs::write(&p, z.finish().unwrap().into_inner()).unwrap();
            p
        };
        let (zip, to) = (make("a.zip", &[("app.exe", &big), ("sub/x.txt", b"new")]), dir.join("to"));
        unpack_zip(&zip, "a.zip", &to).unwrap();
        assert_eq!(std::fs::read(to.join("app.exe")).unwrap(), big);
        // the same size but another last byte: written again; its own settings beside it stay
        let mut other = big.clone();
        *other.last_mut().unwrap() ^= 1;
        std::fs::write(to.join("app.exe"), &other).unwrap();
        std::fs::write(to.join("settings.json"), b"mine").unwrap();
        // the same already: not written, so a program that is open is no error
        let kept = std::fs::metadata(to.join("sub/x.txt")).unwrap().modified().unwrap();
        unpack_zip(&zip, "a.zip", &to).unwrap();
        assert_eq!(std::fs::read(to.join("app.exe")).unwrap(), big);
        assert_eq!(std::fs::metadata(to.join("sub/x.txt")).unwrap().modified().unwrap(), kept);
        assert_eq!(std::fs::read(to.join("settings.json")).unwrap(), b"mine");
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 3); // no .part left
        // a name that leaves the folder: refused before anything is written
        let evil = make("b.zip", &[("ok.txt", b"1"), ("../out.txt", b"2")]);
        assert!(unpack_zip(&evil, "b.zip", &dir.join("to2")).unwrap_err().contains("unsafe"));
        assert!(!dir.join("to2").exists() && !dir.join("out.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn evo_version_gate() {
        // [version 01][progDep 01][2 entries][fingerprint 3 bytes] BTLD 001.002.003, SWFL 007.051.002
        let mut svk = vec![1, 1, 0, 2, 0xAA, 0xBB, 0xCC];
        svk.extend([6, 0, 0, 0x1F, 0xFD, 1, 2, 3]);
        svk.extend([8, 0, 0, 0x12, 0x34, 7, 51, 2]);
        let swfl = svk_swfl(&svk).unwrap();
        assert_eq!(swfl, vec![(7, 51, 2)]);
        assert!(evo_family_ok(&swfl).is_ok());
        assert!(evo_family_ok(&[(7, 51, 2), (1, 5, 3)]).unwrap_err().contains("001.005.003"));
        assert!(evo_family_ok(&[]).is_err());
        assert!(svk_swfl(&[1, 1, 0, 9, 0]).is_err());
    }

    #[test]
    fn hud_script_filled_like_the_release_does() {
        let ps1 = "x\r\n$remote = @'\r\nop=HUDPLUS_OPERATION p=HUDPLUS_REQUESTED_PROFILE r=RESTART_IDRIVE n=PAYLOAD_SIZE i=IMAGE_DB_OFFSET/IMAGE_DB_SIZE v=HUDPLUS_VERSION\r\ncase\r\nPROFILE_PAYLOAD_CASES\r\nesac\r\nMANIFEST_XML\r\n'@\r\nrest";
        let (s, payload) = hud_script(&hud_zip(ps1), "Install").unwrap();
        assert!(s.starts_with("op=Install p=Auto r=1 n="), "{s}");
        assert!(s.contains("        F15) plugin_offset=0; plugin_size=3; worker_offset=3; worker_size=8 ;;"), "{s}");
        assert!(s.contains("        F30) plugin_offset=11; plugin_size=3; worker_offset=14; worker_size=8 ;;"), "{s}");
        assert!(s.contains("v=V1.0.9") && s.contains("<plugin><id>230</id></plugin>") && !s.contains('\r'));
        assert!(s.contains(&format!("n={} i=22/{}", payload.len(), payload.len() - 22)));
        assert_eq!(&payload[..22], b"P15WORKER15P30WORKER30");
        let (s, payload) = hud_script(&hud_zip(ps1), "Uninstall").unwrap();
        assert!(s.starts_with("op=Uninstall p=Auto r=1 n=0 i=0/0") && payload.is_empty(), "{s}");
        assert!(hud_script(&hud_zip("no script here"), "Install").is_err());
    }

    #[test]
    fn real_releases_match() {
        // the real files, when a test run downloaded them next to the exe (skipped otherwise)
        let dir = std::env::current_dir().unwrap().join("packages");
        if let Ok(d) = std::fs::read(dir.join(HUD_PACKAGE.file)) {
            let (s, payload) = hud_script(&d, "Install").unwrap();
            assert!(s.contains("=== HUD Plus operation complete ===") && s.contains("F30) plugin_offset=") && payload.len() > 600_000);
        }
        for a in &EN_APPS {
            assert!(a.package.file.starts_with(a.package.prefix) && a.package.url.ends_with(a.package.file));
        }
    }
}
