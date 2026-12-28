//! A BMW CIC HIGH (iDrive 3, 2009-2013) installs its plugins by itself from a FAT32 USB stick, so this app only makes
//! that stick: the project's official release, its files unchanged, plus the user's OWN identity files.
//! - Android Auto: josemalm32's AAPlugin (github.com/josemalm32/bmw-cic-androidauto, PolyForm Noncommercial 1.0.0), with
//!   the user's Android Auto head-unit certificate. Its release zip also carries a certificate and key of another
//!   company: those two files are never copied, never kept and never used (and a certificate the same as them is refused).
//! - Apple CarPlay (--carplay): CPPlugin from github.com/wdijahah/bmw-cic-mmi (GPL-3.0; its cicaalive/dspload are
//!   josemalm32's PolyForm Noncommercial code), with the user's MFi identity (MFI/certificate.p7b + identity.pk8).
//! 1. cic-stick: every file of the release onto the stick, read back; the user's own files.
//! 2. In the car: plug it in after the CIC has fully started. Android Auto installs by itself; CarPlay (since 2026.12.16)
//!    shows a menu on the CIC: Install CarPlay, chosen with the iDrive knob. Then the CIC restarts.
//! 3. cic-result: what the CIC wrote back on the stick (its install report, logs, dumps).
use crate::sshopen::{format_fat32, pick_stick, stick_files};
use crate::{local_package, sha256_hex, system_cmd, test_hook, Opts, Package, R};
use std::io::Read;
use std::path::Path;

pub(crate) const VERSION: &str = "1.1.2";
pub(crate) const PROJECT: &str = "https://github.com/josemalm32/bmw-cic-androidauto";
pub(crate) const PACKAGE: Package = Package {
    prefix: "aaplugin-", ext: ".zip", file: "AAPlugin-1.1.2-usb.zip",
    url: "https://github.com/josemalm32/bmw-cic-androidauto/releases/download/1.1.2/AAPlugin-1.1.2-usb.zip",
    sha256: "a313910725e2f279836c92a078ebedb55bd27a686c1a494a8ebc86f9ba64c9bc",
    sha_hook: "NBT_TEST_CIC_SHA256", url_hook: "NBT_CIC_URL", what: "CIC Android Auto package",
};
/// the newest release, only when it is asked for (--newest): it knows many more CIC versions, but its author has confirmed a
/// picture bug (issue 182).
/// shortcut: two versions side by side, back to one when the release after 1.1.3 is out
pub(crate) const NEW_VERSION: &str = "1.1.3";
pub(crate) const NEW_PACKAGE: Package = Package {
    prefix: "aaplugin-", ext: ".zip", file: "AAPlugin-1.1.3.zip",
    url: "https://github.com/josemalm32/bmw-cic-androidauto/releases/download/1.1.3/AAPlugin-1.1.3.zip",
    sha256: "aa186519c56946203c95786815c6e589d07cbd34d2d445f24f9f47b7a801dc9e",
    sha_hook: "NBT_TEST_CICNEW_SHA256", url_hook: "NBT_CICNEW_URL", what: "CIC Android Auto package",
};
pub(crate) const CPL_VERSION: &str = "2026.12.16";
pub(crate) const CPL_PROJECT: &str = "https://github.com/wdijahah/bmw-cic-mmi";
pub(crate) const CPL_PACKAGE: Package = Package {
    prefix: "cic_install-2", ext: ".zip", file: "cic_install-2026.12.16.zip",
    url: "https://github.com/wdijahah/bmw-cic-mmi/releases/download/2026.12.16/cic_install-2026.12.16.zip",
    sha256: "6199277b1ae6190f34f132b78c424fb382edde3bd5d58c75f1a4b37ddf956a34",
    sha_hook: "NBT_TEST_CPL_SHA256", url_hook: "NBT_CPL_URL", what: "CIC CarPlay package",
};

/// the project's own stick that takes CarPlay off the CIC again (cic-remove). 2026.12.16 has no new one (its menu can
/// uninstall too): this one empties the same three folders, and works without the menu, on any CIC software.
pub(crate) const CPL_RECOVERY: Package = Package {
    prefix: "cic_cpl-recovery", ext: ".zip", file: "cic_cpl-recovery.zip",
    url: "https://github.com/wdijahah/bmw-cic-mmi/releases/download/2026.12.15/cic_cpl-recovery.zip",
    sha256: "c6a4d290e61107c18681a9841e371773d49c28a1c8f2bf2184162ee658a45be0",
    sha_hook: "NBT_TEST_CPLREC_SHA256", url_hook: "NBT_CPLREC_URL", what: "CIC CarPlay remove stick",
};

/// settings the project's installer only changes when the stick has them
const CAR_KEEPS: [&str; 3] = ["CPLSET/drive.txt", "CPLSET/name.txt", "CPLSET/buttons.txt"];

/// one plugin: its release, the names of the user's own files on the stick, and what the CIC writes back
struct Plugin {
    name: String,
    package: &'static Package,
    project: &'static str,
    crt: &'static str,
    key: &'static str,
    needs: &'static [&'static str],
    report: &'static str,
    logs: &'static str,
    dump: &'static str,
    carplay: bool,
    remove: bool,
}

fn plugin(o: &Opts) -> Plugin {
    let pl = plugin_for(&o.action, o.carplay || o.action == "cic-update");
    if o.newest && !pl.carplay { newest(pl) } else { pl }
}

fn newest(pl: Plugin) -> Plugin {
    Plugin { name: format!("AAPlugin {NEW_VERSION} by josemalm32"), package: &NEW_PACKAGE,
        needs: &["copie_scr.sh", "AAP/AAPlugin.so", "AAP/libaahmi.so"], ..pl }
}

fn plugin_for(action: &str, carplay: bool) -> Plugin {
    if action == "cic-remove" {
        Plugin { name: "The CarPlay remove stick (bmw-cic-mmi)".into(), package: &CPL_RECOVERY, project: CPL_PROJECT,
            crt: "MFI/certificate.p7b", key: "MFI/identity.pk8", needs: &["copie_scr.sh", "LICENSE"],
            report: "CPLRECOVERY.TXT", logs: "CPLRECOVERY", dump: "-", carplay: true, remove: true }
    } else if carplay {
        Plugin { name: format!("CarPlay {CPL_VERSION} (bmw-cic-mmi)"), package: &CPL_PACKAGE, project: CPL_PROJECT,
            crt: "MFI/certificate.p7b", key: "MFI/identity.pk8", needs: &["copie_scr.sh", "CPL/CPPlugin.so", "INSTMENU/instmenu"],
            report: "CPLINSTALL.TXT", logs: "CPLOGS", dump: "CICVER", carplay: true, remove: false }
    } else {
        Plugin { name: format!("AAPlugin {VERSION} by josemalm32"), package: &PACKAGE, project: PROJECT,
            crt: "AAHU.CRT", key: "AAHU.KEY", needs: &["copie_scr.sh", "AAP/AAPlugin.so"],
            report: "AAINSTALL.TXT", logs: "AALOGS", dump: "AADUMP", carplay: false, remove: false }
    }
}

/// the official release zip, checked; downloaded into memory only (the Android Auto one holds a key that is not ours: never saved)
fn release(exe_dir: &std::path::PathBuf, pk: &Package) -> R<Vec<u8>> {
    let want = test_hook(pk.sha_hook).unwrap_or_else(|| pk.sha256.to_string());
    if let (Some(p), _) = local_package(exe_dir, pk) {
        return std::fs::read(&p).map_err(|e| format!("Cannot read {}: {e}", p.display()));
    }
    let from = test_hook(pk.url_hook).unwrap_or_else(|| pk.url.to_string());
    println!("Downloading the official {} {} from the project's GitHub release...", pk.what, pk.file);
    let part = std::env::temp_dir().join(format!("nbt-cic-{}.part", std::process::id()));
    let mut curl = system_cmd(r"System32\curl.exe");
    curl.args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "-o"]).arg(&part).arg(&from).stdin(std::process::Stdio::null());
    let fetched = curl.status().map(|s| s.success()).unwrap_or(false);
    let data = std::fs::read(&part).unwrap_or_default();
    let _ = std::fs::remove_file(&part);
    if !fetched || data.is_empty() {
        return Err(format!("Payload missing: the {} could not be downloaded (internet on?). Nothing was copied.", pk.what));
    }
    if sha256_hex(&data) != want {
        return Err(format!("Payload damaged: the downloaded {} is not the official release (sha256 differs). Nothing was copied.", pk.file));
    }
    println!("Downloaded and checked: sha256 {want}");
    Ok(data)
}

/// a file name inside the release: plain parts only
fn safe(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && name.split('/').all(|p| !p.is_empty() && p != ".." && p != "." && !p.contains(':'))
}

/// the release's files (name, bytes), and its own certificate and key apart
struct Release {
    files: Vec<(String, Vec<u8>)>,
    bundled: Vec<Vec<u8>>,
}

fn read_release(data: &[u8], pl: &Plugin) -> R<Release> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("Payload damaged: {} is not a zip ({e})", pl.package.file))?;
    let mut r = Release { files: Vec::new(), bundled: Vec::new() };
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| format!("Payload damaged: {e}"))?;
        let name = f.name().map_err(|e| format!("Payload damaged: {e}"))?.replace('\\', "/");
        if f.is_dir() {
            continue;
        }
        if !safe(&name) {
            return Err(format!("Refused, nothing copied: odd file name in the package: {name}"));
        }
        let mut d = Vec::new();
        f.read_to_end(&mut d).map_err(|e| format!("Payload damaged: {name} ({e})"))?;
        if name.eq_ignore_ascii_case(pl.crt) || name.eq_ignore_ascii_case(pl.key) {
            r.bundled.push(d); // not ours to give: left out
        } else {
            r.files.push((name, d));
        }
    }
    for need in pl.needs {
        if !r.files.iter().any(|(n, _)| n == need) {
            return Err(format!("Payload damaged: {need} is not in {}. Nothing was copied.", pl.package.file));
        }
    }
    Ok(r)
}

/// PEM text without line breaks and spaces: the same certificate written another way compares equal
fn plain(d: &[u8]) -> Vec<u8> {
    d.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect()
}

/// the user's own certificate and key, read and checked (both or none)
fn own_cert(o: &Opts, bundled: &[Vec<u8>]) -> R<Option<(Vec<u8>, Vec<u8>)>> {
    let (crt, key) = match (&o.cert, &o.cert_key) {
        (None, None) => return Ok(None),
        (Some(c), Some(k)) => (c, k),
        _ if o.carplay => return Err("Give both files of your MFi identity: certificate.p7b and identity.pk8. Nothing was copied.".into()),
        _ => return Err("Give both files of your Android Auto head-unit certificate: the certificate and its key. Nothing was copied.".into()),
    };
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("Cannot read {}: {e}", p.display()));
    let (c, k) = (read(crt)?, read(key)?);
    if o.carplay {
        mfi_check(&c, &k, &crt.display().to_string(), &key.display().to_string())?;
        return Ok(Some((c, k)));
    }
    let text = |d: &[u8]| String::from_utf8_lossy(d).into_owned();
    if !text(&c).contains("-----BEGIN CERTIFICATE-----") {
        return Err(format!("{} is not a PEM certificate (-----BEGIN CERTIFICATE-----). Nothing was copied.", crt.display()));
    }
    if !(text(&k).contains("-----BEGIN") && text(&k).contains("PRIVATE KEY-----")) {
        return Err(format!("{} is not a PEM private key (-----BEGIN ... PRIVATE KEY-----). Nothing was copied.", key.display()));
    }
    if bundled.iter().any(|b| plain(b) == plain(&c) || plain(b) == plain(&k)) {
        return Err("That certificate is the one inside the project's download: it belongs to another company, not to you. \
            Use your own Android Auto head-unit certificate. Nothing was copied.".into());
    }
    Ok(Some((c, k)))
}

/// does this key belong to this certificate? None: not a kind this can tell (an RSA key, an odd file)
fn same_pair(c: &[u8], k: &[u8]) -> Option<bool> {
    use aws_lc_rs::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, k).ok()?;
    let point = pair.public_key().as_ref();
    Some(c.windows(point.len()).any(|w| w == point)) // the certificate holds the public half byte for byte
}

/// CarPlay's MFi identity as the plugin reads it: DER files (a PKCS#7 certificate, an unencrypted PKCS#8 key)
fn mfi_check(c: &[u8], k: &[u8], cname: &str, kname: &str) -> R<()> {
    let der = |d: &[u8]| d.len() >= 32 && d[0] == 0x30;
    if !der(c) {
        return Err(format!("{cname} is not a certificate.p7b (a DER PKCS#7 file). Nothing was copied."));
    }
    if k.starts_with(b"-----BEGIN") {
        return Err(format!("{kname} is a PEM text file: CarPlay reads identity.pk8 as DER. Convert it once with \
            openssl pkcs8 -topk8 -nocrypt -outform DER -in {kname} -out identity.pk8, then choose that file. Nothing was copied."));
    }
    if !der(k) {
        return Err(format!("{kname} is not an identity.pk8 (an unencrypted DER PKCS#8 key). Nothing was copied."));
    }
    if same_pair(c, k) == Some(false) {
        return Err(format!("{cname} and {kname} do not belong together, so the iPhone would never connect. Choose the certificate.p7b and \
            identity.pk8 of the same MFi identity. Nothing was copied."));
    }
    Ok(())
}

/// write a file on the stick and read it back
fn put(root: &str, name: &str, data: &[u8]) -> R<()> {
    let target = Path::new(root).join(name);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot write {}: {e}", dir.display()))?;
    }
    std::fs::write(&target, data).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
    if std::fs::read(&target).ok().as_deref() != Some(data) {
        return Err(format!("The copy on the stick ({}) is not the same as the file: try another stick.", target.display()));
    }
    // the file's own and its folders'
    target.ancestors().take_while(|p| *p != Path::new(root)).for_each(crate::sshopen::no_mac_double);
    Ok(())
}

pub(crate) fn stick(o: &Opts) -> R<()> {
    let pl = plugin(o);
    let (crt, key) = (pl.crt, pl.key);
    let rel = read_release(&release(&o.exe_dir, pl.package)?, &pl)?;
    let update = o.action == "cic-update";
    let cert = if pl.remove || update { None } else { own_cert(o, &rel.bundled)? };
    let (mut root, fs) = pick_stick(o)?;
    // with --format the app makes the stick ready itself (erases it, FAT32); the GUI gets a second click first.
    // the drive is one pick_stick() returned (DRIVE_REMOVABLE), never a laptop disk.
    if o.format && (!fs.eq_ignore_ascii_case("FAT32") || !stick_files(&root)?.is_empty()) {
        println!("Formatting the stick {root} as FAT32 (this erases it)...");
        root = format_fat32(&root)?;
        println!("Formatted {root} (FAT32, empty).");
    } else if !fs.eq_ignore_ascii_case("FAT32") {
        return Err(format!("The stick {root} is {fs}: the CIC reads only FAT32. Click Prepare CIC stick (it formats it for you), or format it yourself as FAT32."));
    }
    // an update: the release's own LHD, name and button settings would replace the car's; not on the stick = the car keeps its own
    let files: Vec<_> = rel.files.iter().filter(|(n, _)| !(update && CAR_KEEPS.contains(&n.as_str()))).collect();
    for (name, data) in &files {
        put(&root, name, data)?;
    }
    println!("{} copied, unchanged: {} files, read back, same bytes.", pl.name, files.len());
    if pl.remove {
        println!("Stick ready: {root}. Take it out the safe way (Eject).");
        println!("In the car: ignition on, wait until the CIC has fully started, then put the stick into the GLOVEBOX USB port.");
        println!("It takes CarPlay off the CIC and restarts it by itself: do not pull the stick before that restart.");
        println!("Your coding stays as it is. Then put the stick back in this laptop and click Read CIC result.");
        return Ok(());
    }
    if pl.carplay && o.rhd && !update {
        put(&root, "CPLSET/drive.txt", b"1\n")?;
        println!("Right-hand drive car: set (CPLSET/drive.txt = 1).");
    }
    // a certificate already on the stick that is the release's own (the stick was made by hand from the zip): removed
    for name in [crt, key] {
        let p = Path::new(&root).join(name);
        if std::fs::read(&p).is_ok_and(|d| rel.bundled.iter().any(|b| plain(b) == plain(&d))) {
            std::fs::remove_file(&p).map_err(|e| format!("Cannot remove {}: {e}", p.display()))?;
            println!("Removed {name} from the stick: it was the certificate inside the project's download, which is not yours.");
        }
    }
    match cert {
        None if update => println!("Update: your MFi files and settings (right-hand drive, name, buttons) are in the CIC already and stay there."),
        Some((c, k)) => {
            put(&root, crt, &c)?;
            put(&root, key, &k)?;
            println!("Your {} copied as {crt} + {key}.", if pl.carplay { "MFi identity" } else { "certificate" });
        }
        None if Path::new(&root).join(crt).exists() && Path::new(&root).join(key).exists() => {
            println!("Your {} already on the stick ({crt} + {key}) stays.", if pl.carplay { "MFi identity" } else { "certificate" });
        }
        None if pl.carplay => {
            println!("No MFi identity on the stick: CarPlay will NOT connect until your own is on it (MFI/certificate.p7b +");
            println!("MFI/identity.pk8). This app has none and never gives one. Choose your two files on the CIC page and click");
            println!("Prepare CIC stick again.");
        }
        None => {
            println!("No certificate on the stick: Android Auto will NOT connect until your own Android Auto head-unit");
            println!("certificate is on it ({crt} + {key}, PEM). This app has none and never gives one. Choose your two files");
            println!("on the CIC page and click Prepare CIC stick again.");
        }
    }
    println!("Stick ready: {root}. Take it out the safe way (Eject).");
    let port = if pl.carplay { "the GLOVEBOX USB port" } else { "the car's USB port" };
    println!("In the car: ignition on, wait until the CIC has fully started, then put the stick into {port}.");
    if pl.carplay {
        println!("A menu comes up on the CIC: turn the iDrive knob to {} and press it.", if update { "Update CarPlay" } else { "Install CarPlay (or Update CarPlay)" });
        println!("It installs, then restarts by itself: do not pull the stick before that restart.");
        println!("Then: stick out, CD/Multimedia > CarPlay > Connect, iPhone into the GLOVEBOX USB port with a data cable,");
        println!("accept the iPhone's CarPlay questions. The first connection takes 1-2 minutes.");
        println!("Needs CIC HIGH (Professional) and REMOTE_HMI = aktiv (SVS = aktiv for calls and Siri) in CIC / HU_CIC coding.");
    } else {
        println!("The CIC shows the installer, then restarts by itself: do not pull the stick before that restart.");
        println!("Then: stick out, phone in with a data cable, Multimedia > Android Auto > {}.", if o.newest { "Connect" } else { "Conectar Android Auto" });
        if o.newest {
            println!("Only CIC HIGH. The installer checks the CIC software first and puts everything back when it does not know it.");
        } else {
            println!("Only CIC HIGH with CIC software C1A or C16A: on any other the plugin changes nothing (\"HmiMain distinto\").");
        }
    }
    println!("Put the stick back in this laptop and click Read CIC result to see what the CIC did.");
    Ok(())
}

/// what the CIC's report means, in one line: Ok = done, Err = what to do
fn verdict(report: &str, pl: &Plugin) -> Result<String, String> {
    let has = |w: &str| report.lines().any(|l| l.trim_start().starts_with(w));
    let again = "Make the stick again with this app and plug it in once more. Same again? Try another USB stick (USB 2, 32 GB or less).";
    if pl.remove {
        return if has("REMOVE_FAILED") || has("CPL_PLUGIN_REMOVE_FAILED") || has("REMOUNT_RW_FAIL") || has("HDD_DIR_REMOVE_FAILED") {
            Err(format!("CarPlay was not fully removed. Plug the same stick in once more. Still like this? Click Remove CarPlay here again with another USB stick (USB 2, 32 GB or less)."))
        } else if has("NOTHING_TO_REMOVE") || has("ALREADY_CLEAN") {
            Ok("CarPlay was not on this CIC: nothing to remove.".into())
        } else {
            Ok("CarPlay removed. The CIC restarted and is as before (your coding stays).".into())
        };
    }
    if !pl.carplay {
        // the plugin's own words when the CIC software is not C1A / C16A: it changed nothing
        if report.contains("HmiMain distinto") {
            return Err("This CIC's software is not C1A or C16A: Android Auto cannot work on it, and nothing was changed.".into());
        }
        // since 1.1.3 the report says how it ended
        let back = if has("ROLLBACK_OK") { " The installer put everything back as it was." } else { "" };
        if has("DSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE") {
            return Err(format!("This CIC's software is not supported by {} yet: Android Auto cannot work on this car for now.{back} \
                A newer version of this app may bring support for it.", pl.name));
        }
        if has("INSTALL_ERROR") {
            return Err(format!("The install failed.{back} {again}"));
        }
        if has("REMOTE_HMI=nicht") {
            return Err("Installed, but the coding is missing: set REMOTE_HMI = aktiv in CIC / HU_CIC. Without it there is no Android Auto \
                in the Multimedia menu.".into());
        }
        if has("RESULT OK") {
            return Ok("Android Auto is installed. Stick out, phone in with a data cable, Multimedia > Android Auto. Not in that menu? \
                Turn the CIC's split screen off and look again.".into());
        }
        if pl.package.file == NEW_PACKAGE.file {
            return Err(format!("The installer did not finish (the CIC was switched off or the stick pulled too early?). {again}"));
        }
        return Ok("The CIC ran the installer: its report is below. On CIC software C1A or C16A: Multimedia > Android Auto.".into());
    }
    if has("DSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE") {
        return Err(format!("This CIC's software is not supported by CarPlay {CPL_VERSION} yet: it cannot work on this car for now. \
            Nothing is broken. A newer version of this app may bring support for it."));
    }
    if has("CPL_PLUGIN_NO_SPACE") {
        return Err(format!("There is no room left on this CIC for the plugin: nothing is broken, but trying again will not help."));
    }
    if ["NO_HELPER", "HELPER_BAD", "CPL_REMOUNT_RW_FAIL_NO_CHANGE", "CPL_NO_PAYLOAD", "CP_FAIL", "VERIFY_FAIL", "MV_FAIL", "FINAL_FAIL", "CPL_INSTALL_STOPPED", "CPL_PLUGIN_WRITE_FAILED", "CPL_NO_HDD_DIR"]
        .iter().any(|w| has(w)) {
        return Err(format!("The install stopped half way. {again}"));
    }
    if has("WARNING no MFI") {
        return Err("Installed, but without MFi files: the iPhone cannot connect. Pick First install, choose your certificate.p7b and \
            identity.pk8, click Prepare CIC stick, plug it in again.".into());
    }
    if has("INSTALLED_REBOOTING") || has("INSTALLED_REBOOT_DEFERRED") || has("UP_TO_DATE_NO_REBOOT") {
        return Ok(format!("CarPlay is installed. Stick out, CD/Multimedia > CarPlay > Connect, iPhone into the glovebox USB. \
            No CarPlay in that menu? Check the coding: REMOTE_HMI = aktiv. It is on already? Then it is a known bug on some CIC \
            software (B1003-500-0947B), being worked on: {}/issues/33.", pl.project));
    }
    Err(format!("The installer did not finish (the CIC was switched off or the stick pulled too early?). {again}"))
}

/// the install menu's own reports (INSTALL.TXT, INSTMENU.TXT; each run writes them anew). None: CarPlay's installer ran,
/// or it did earlier and this run only looked: its CPLINSTALL.TXT says the rest.
fn menu_verdict(menu: &str, screen: &str, installed_before: bool) -> Option<Result<String, String>> {
    let has = |w: &str| menu.lines().any(|l| l.trim_start().starts_with(w));
    let unknown = screen.contains("CarPlay has no profile");
    let coded = !screen.contains("support: CIC Unsupported");
    if has("UNINSTALL_FAILED") {
        return Some(Err("CarPlay was not fully removed. Click Remove CarPlay here, and plug that stick in.".into()));
    }
    if has("UNINSTALLED cpl") {
        return Some(Ok("CarPlay removed. The CIC restarted and is as before (your coding stays).".into()));
    }
    if unknown {
        return Some(Err(format!("This CIC's software is not supported by CarPlay {CPL_VERSION} yet: the menu offers no install. \
            Nothing was changed. A newer version of this app may bring support for it.")));
    }
    if has("CHOICE cpl") || has("CHOICE both") {
        // installed, but the HMI loads no plugin without the coding
        return (!coded && has("INSTALLED_REBOOTING")).then(|| Err("Installed, but the CIC did not answer that REMOTE_HMI is \
            aktiv: without that coding (CIC / HU_CIC) there is no CarPlay in the CD/Multimedia menu.".into()));
    }
    if installed_before && menu.lines().any(|l| l.starts_with("ON_CIC") && l.contains("has-cpl")) {
        return None;
    }
    Some(Err("Nothing was installed yet: the menu came up, but Install CarPlay was not chosen. Stick into the GLOVEBOX USB port again, \
        turn the iDrive knob to Install CarPlay and press it. No menu on the screen? Wait 2 minutes after ignition on, then plug in.".into()))
}

/// what the CIC wrote back on the stick
pub(crate) fn result(o: &Opts) -> R<()> {
    let (root, _) = pick_stick(o)?;
    let dir = Path::new(&root);
    // which stick this is, from what is on it (the tab's choice only when the stick says nothing)
    let is = |p: &str| dir.join(p).exists();
    let removing = is("CPLRECOVERY.TXT") || (is("copie_scr.sh") && !is("CPL") && !is("AAP") && !is("CPLINSTALL.TXT"));
    let carplay = removing || is("CPL") || is("CPLINSTALL.TXT") || (o.carplay && !is("AAP"));
    let mut pl = plugin_for(if removing { "cic-remove" } else { "cic-result" }, carplay);
    if !carplay && is("AAP/libaahmi.so") {
        pl = newest(pl);
    }
    let text = |n: &str| std::fs::read(dir.join(n)).ok().map(|d| String::from_utf8_lossy(&d).into_owned());
    let menu = if pl.carplay && !pl.remove { text("INSTALL.TXT") } else { None };
    let own = text(pl.report);
    let by_menu = menu.as_deref().and_then(|m| menu_verdict(m, &text("INSTMENU.TXT").unwrap_or_default(), own.is_some()));
    let report = own.or_else(|| menu.as_ref().map(|_| String::new())).ok_or_else(|| {
        format!("No {} on the stick {root}: the CIC has not run the installer yet. In the car: wait until the CIC has fully started, \
            stick into the {}, and wait until it restarts by itself.", pl.report,
            if pl.remove { "GLOVEBOX USB port" } else if pl.carplay { "GLOVEBOX USB port, choose Install CarPlay with the iDrive knob" } else { "car's USB port" })
    })?;
    match by_menu.unwrap_or_else(|| verdict(&report, &pl)) {
        Ok(v) => println!("RESULT: {v}"),
        Err(v) => println!("TO DO: {v}"),
    }
    for (name, t) in [("INSTALL.TXT", menu.as_deref().unwrap_or("")), (pl.report, report.as_str())] {
        if t.trim().is_empty() {
            continue;
        }
        println!("The CIC's own report ({name}):");
        for l in t.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
            println!("  {l}");
        }
    }
    let count = |d: &str| std::fs::read_dir(dir.join(d)).map(|r| r.flatten().count()).unwrap_or(0);
    let logs = count(pl.logs);
    if logs > 0 {
        println!("{}: {logs} log files from the CIC.", pl.logs);
    }
    if pl.carplay && count(pl.dump) > 0 {
        println!("{}: a copy of this CIC's software. Never post its fs0.img: it holds your car's and your own data.", pl.dump);
        println!("The project's page lists the CIC software it knows: {}/blob/main/cpl/README.md", pl.project);
    } else if count(pl.dump) > 0 {
        println!("{}: this CIC's software is not known to {} yet. Nothing was changed in the car.", pl.dump, pl.name);
        println!("A newer version of this app may bring it.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_certificates() {
        assert!(safe("AAP/AAPlugin.so") && safe("copie_scr.sh"));
        assert!(!safe("../x") && !safe("/etc/x") && !safe("C:/x") && !safe("AAP//x"));
        assert_eq!(plain(b"-----BEGIN X-----\r\nAB C\nD\n"), plain(b"-----BEGIN X-----\nABCD"));
        let der = [0x30u8; 40];
        assert!(mfi_check(&der, &der, "c", "k").is_ok());
        assert!(mfi_check(b"-----BEGIN PKCS7-----", &der, "c", "k").is_err());
        // two made-up identities: the halves of one belong together, mixed ones are refused
        use aws_lc_rs::{rand::SystemRandom, signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as ALG}};
        let make = || {
            let k = EcdsaKeyPair::generate_pkcs8(&ALG, &SystemRandom::new()).unwrap();
            let mut c = vec![0x30u8; 40];
            c.extend_from_slice(EcdsaKeyPair::from_pkcs8(&ALG, k.as_ref()).unwrap().public_key().as_ref());
            (c, k.as_ref().to_vec())
        };
        let (a, b) = (make(), make());
        assert!(mfi_check(&a.0, &a.1, "c", "k").is_ok());
        assert!(mfi_check(&a.0, &b.1, "c", "k").unwrap_err().contains("do not belong together"));
        assert!(mfi_check(&der, b"-----BEGIN PRIVATE KEY-----\nAAAA", "c", "k").unwrap_err().contains("openssl pkcs8"));
    }

    #[test]
    fn verdicts() {
        let aa = newest(plugin_for("cic-stick", false));
        assert!(verdict("AAPlugin installer 1.1.3\nREMOTE_HMI=aktiv\nRESULT OK: Android Auto menu enabled\n", &aa).unwrap().contains("is installed"));
        let e = verdict("IMAGE unknown (2021600 bytes)\nDSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE\nROLLBACK_START\nROLLBACK_OK\nINSTALL_ERROR rc=83\n", &aa).unwrap_err();
        assert!(e.contains("AAPlugin 1.1.3") && e.contains("not supported") && e.contains("put everything back"));
        assert!(!verdict("CP_FAIL\nINSTALL_ERROR rc=5\n", &aa).unwrap_err().contains("put everything back"));
        assert!(verdict("AAPlugin installer 1.1.3\nSPLASH_STARTED\n", &aa).unwrap_err().contains("did not finish"));
        assert!(verdict("REMOTE_HMI=nicht_aktiv\n", &aa).unwrap_err().contains("coding is missing"));
        assert!(verdict("AAPlugin 1.1.2\nreboot\n", &plugin_for("cic-stick", false)).unwrap().contains("report is below"));
        let cp = plugin_for("cic-stick", true);
        assert!(verdict("CarPlay installer 2026.12.15\nINSTALLED CPL/x\nINSTALLED_REBOOTING\n", &cp).unwrap().contains("CarPlay is installed"));
        assert!(verdict("x\nWARNING no MFI/ on the stick and none installed: CarPlay will not connect\nINSTALLED_REBOOTING", &cp).unwrap_err().contains("MFi"));
        assert!(verdict("x\nDSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE rc=3\n", &cp).unwrap_err().contains("not supported"));
        assert!(verdict("x\nCP_FAIL CPL/libcicplay.so\nINSTALLED_REBOOTING", &cp).unwrap_err().contains("half way"));
        assert!(verdict("CarPlay installer 2026.12.15\n", &cp).unwrap_err().contains("did not finish"));
        // 2026.12.16: the install menu restarts the CIC itself
        assert!(verdict("CarPlay installer 2026.12.16\nINSTALLED x\nINSTALLED_REBOOT_DEFERRED (the install menu reboots)\n", &cp).unwrap().contains("CarPlay is installed"));
        assert!(verdict("x\nCPL_PLUGIN_NO_SPACE CPPlugin.so (needs 20 KB)\nCPL_PLUGIN_WRITE_FAILED\n", &cp).unwrap_err().contains("no room"));
        let ok = "support: CIC Supported\nbuild: CarPlay's HmiMain profile X\n";
        assert!(menu_verdict("ON_CIC\nCHOICE cpl\nCARPLAY_EXIT 0\nINSTALLED_REBOOTING\n", ok, true).is_none());
        assert!(menu_verdict("ON_CIC\nCHOICE cpl\nINSTALLED_REBOOTING\n", "support: CIC Unsupported\n", true).unwrap().unwrap_err().contains("REMOTE_HMI"));
        assert!(menu_verdict("ON_CIC\nCHOICE cancel\nNOTHING_INSTALLED\n", ok, false).unwrap().unwrap_err().contains("not chosen"));
        assert!(menu_verdict("ON_CIC has-cpl\nCHOICE cancel\nNOTHING_INSTALLED\n", ok, true).is_none());
        assert!(menu_verdict("CHOICE cancel\n", "build: CarPlay has no profile for this HmiMain: only Extract FS0 and Close", false).unwrap().unwrap_err().contains("not supported"));
        assert!(menu_verdict("CHOICE uncpl\nUNINSTALLED cpl\n", ok, true).unwrap().unwrap().contains("removed"));
        assert!(menu_verdict("CHOICE uncpl\nUNINSTALL_FAILED PLUGIN NOT REMOVED\n", ok, true).unwrap().unwrap_err().contains("not fully"));
        let rm = plugin_for("cic-remove", true);
        assert!(verdict("=== CarPlay recovery / uninstall ===\nNOTHING_TO_REMOVE\n", &rm).unwrap().contains("nothing to remove"));
        assert!(verdict("=== x ===\nCPL_PLUGIN_REMOVED\nREMOVED a\n", &rm).unwrap().contains("CarPlay removed"));
        assert!(verdict("=== x ===\nREMOVE_FAILED a\n", &rm).unwrap_err().contains("not fully removed"));
    }
}
