//! A BMW CIC HIGH (iDrive 3, 2009-2013) installs its plugins by itself from a FAT32 USB stick, so this app only makes
//! that stick: the project's official release, its files unchanged, plus the user's OWN identity files.
//! - Android Auto: josemalm32's AAPlugin (github.com/josemalm32/bmw-cic-androidauto, PolyForm Noncommercial 1.0.0), with
//!   the user's Android Auto head-unit certificate. Its release zip also carries a certificate and key of another
//!   company: those two files are never copied, never kept and never used (and a certificate the same as them is refused).
//! - Apple CarPlay (--carplay): CPPlugin from github.com/wdijahah/bmw-cic-mmi (GPL-3.0; its cicaalive/dspload are
//!   josemalm32's PolyForm Noncommercial code), with the user's MFi identity (MFI/certificate.p7b + identity.pk8).
//! 1. cic-stick: every file of the release onto the stick, read back; the user's own files.
//! 2. In the car: plug it in after the CIC has fully started; it installs and restarts by itself.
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
pub(crate) const CPL_VERSION: &str = "2026.12.15";
pub(crate) const CPL_PROJECT: &str = "https://github.com/wdijahah/bmw-cic-mmi";
pub(crate) const CPL_PACKAGE: Package = Package {
    prefix: "cic_cpl-2", ext: ".zip", file: "cic_cpl-2026.12.15.zip",
    url: "https://github.com/wdijahah/bmw-cic-mmi/releases/download/2026.12.15/cic_cpl-2026.12.15.zip",
    sha256: "67d7f73034ffdf02eb4101325b0a7a7abb36d909a988e414a950cbbf5a6884a2",
    sha_hook: "NBT_TEST_CPL_SHA256", url_hook: "NBT_CPL_URL", what: "CIC CarPlay package",
};

/// the project's own stick that takes CarPlay off the CIC again (cic-remove)
pub(crate) const CPL_RECOVERY: Package = Package {
    prefix: "cic_cpl-recovery", ext: ".zip", file: "cic_cpl-recovery.zip",
    url: "https://github.com/wdijahah/bmw-cic-mmi/releases/download/2026.12.15/cic_cpl-recovery.zip",
    sha256: "c6a4d290e61107c18681a9841e371773d49c28a1c8f2bf2184162ee658a45be0",
    sha_hook: "NBT_TEST_CPLREC_SHA256", url_hook: "NBT_CPLREC_URL", what: "CIC CarPlay remove stick",
};

/// one plugin: its release, the names of the user's own files on the stick, and what the CIC writes back
struct Plugin {
    name: String,
    package: &'static Package,
    project: &'static str,
    crt: &'static str,
    key: &'static str,
    needs: [&'static str; 2],
    report: &'static str,
    logs: &'static str,
    dump: &'static str,
    carplay: bool,
    remove: bool,
}

fn plugin(o: &Opts) -> Plugin {
    plugin_for(&o.action, o.carplay)
}

fn plugin_for(action: &str, carplay: bool) -> Plugin {
    if action == "cic-remove" {
        Plugin { name: format!("The CarPlay remove stick {CPL_VERSION} (bmw-cic-mmi)"), package: &CPL_RECOVERY, project: CPL_PROJECT,
            crt: "MFI/certificate.p7b", key: "MFI/identity.pk8", needs: ["copie_scr.sh", "LICENSE"],
            report: "CPLRECOVERY.TXT", logs: "CPLRECOVERY", dump: "-", carplay: true, remove: true }
    } else if carplay {
        Plugin { name: format!("CarPlay {CPL_VERSION} (bmw-cic-mmi)"), package: &CPL_PACKAGE, project: CPL_PROJECT,
            crt: "MFI/certificate.p7b", key: "MFI/identity.pk8", needs: ["copie_scr.sh", "CPL/CPPlugin.so"],
            report: "CPLINSTALL.TXT", logs: "CPLOGS", dump: "CICVER", carplay: true, remove: false }
    } else {
        Plugin { name: format!("AAPlugin {VERSION} by josemalm32"), package: &PACKAGE, project: PROJECT,
            crt: "AAHU.CRT", key: "AAHU.KEY", needs: ["copie_scr.sh", "AAP/AAPlugin.so"],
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
    Ok(())
}

pub(crate) fn stick(o: &Opts) -> R<()> {
    let pl = plugin(o);
    let (crt, key) = (pl.crt, pl.key);
    let rel = read_release(&release(&o.exe_dir, pl.package)?, &pl)?;
    let cert = if pl.remove { None } else { own_cert(o, &rel.bundled)? };
    let (root, fs) = pick_stick(o)?;
    // with --format the app makes the stick ready itself (erases it, FAT32); the GUI gets a second click first.
    // the drive is one pick_stick() returned (DRIVE_REMOVABLE), never a laptop disk.
    if o.format && (!fs.eq_ignore_ascii_case("FAT32") || !stick_files(&root)?.is_empty()) {
        println!("Formatting the stick {root} as FAT32 (this erases it)...");
        format_fat32(&root)?;
        println!("Formatted {root} (FAT32, empty).");
    } else if !fs.eq_ignore_ascii_case("FAT32") {
        return Err(format!("The stick {root} is {fs}: the CIC reads only FAT32. Click Prepare CIC stick (it formats it for you), or format it yourself as FAT32."));
    }
    for (name, data) in &rel.files {
        put(&root, name, data)?;
    }
    println!("{} copied, unchanged: {} files, read back, same bytes.", pl.name, rel.files.len());
    if pl.remove {
        println!("Stick ready: {root}. Take it out the safe way (Eject).");
        println!("In the car: ignition on, wait until the CIC has fully started, then put the stick into the GLOVEBOX USB port.");
        println!("It takes CarPlay off the CIC and restarts it by itself: do not pull the stick before that restart.");
        println!("Your coding stays as it is. Then put the stick back in this laptop and click Read CIC result.");
        return Ok(());
    }
    if pl.carplay && o.rhd {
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
            println!("MFI/identity.pk8). This app has none and never gives one. Choose your two files on the CIC tab and click");
            println!("Prepare CIC stick again.");
        }
        None => {
            println!("No certificate on the stick: Android Auto will NOT connect until your own Android Auto head-unit");
            println!("certificate is on it ({crt} + {key}, PEM). This app has none and never gives one. Choose your two files");
            println!("on the CIC tab and click Prepare CIC stick again.");
        }
    }
    println!("Stick ready: {root}. Take it out the safe way (Eject).");
    let port = if pl.carplay { "the GLOVEBOX USB port" } else { "the car's USB port" };
    println!("In the car: ignition on, wait until the CIC has fully started, then put the stick into {port}.");
    println!("The CIC shows the installer, then restarts by itself: do not pull the stick before that restart.");
    if pl.carplay {
        println!("Then: stick out, CD/Multimedia > CarPlay > Connect, iPhone into the GLOVEBOX USB port with a data cable,");
        println!("accept the iPhone's CarPlay questions. The first connection takes 1-2 minutes.");
        println!("Needs CIC HIGH (Professional) and REMOTE_HMI = aktiv (SVS = aktiv for calls and Siri) in CIC / HU_CIC coding.");
    } else {
        println!("Then: stick out, phone in with a data cable, Multimedia > Android Auto > Conectar Android Auto.");
        println!("Only CIC HIGH with CIC software C1A or C16A: on any other the plugin changes nothing (\"HmiMain distinto\").");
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
            Err(format!("CarPlay was not fully removed. Plug the same stick in once more. Still like this? Ask at {}/issues with the stick's CPLRECOVERY.TXT.", pl.project))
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
        return Ok("The CIC ran the installer: its report is below. On CIC software C1A or C16A: Multimedia > Android Auto.".into());
    }
    if has("DSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE") {
        return Err(format!("This CIC's software is not supported by CarPlay {CPL_VERSION} yet: it cannot work on this car for now. \
            Nothing is broken. You can ask for it at {}/issues.", pl.project));
    }
    if ["NO_HELPER", "CPL_NO_PAYLOAD", "CP_FAIL", "VERIFY_FAIL", "MV_FAIL", "FINAL_FAIL", "CPL_INSTALL_STOPPED", "CPL_PLUGIN_WRITE_FAILED", "CPL_NO_HDD_DIR"]
        .iter().any(|w| has(w)) {
        return Err(format!("The install stopped half way. {again}"));
    }
    if has("WARNING no MFI") {
        return Err("Installed, but without MFi files: the iPhone cannot connect. Choose your certificate.p7b and identity.pk8 \
            (step 1), click Prepare CIC stick, plug it in again.".into());
    }
    if has("INSTALLED_REBOOTING") || has("UP_TO_DATE_NO_REBOOT") {
        return Ok("CarPlay is installed. Stick out, CD/Multimedia > CarPlay > Connect, iPhone into the glovebox USB. \
            No CarPlay in that menu? The coding is missing: REMOTE_HMI = aktiv.".into());
    }
    Err(format!("The installer did not finish (the CIC was switched off or the stick pulled too early?). {again}"))
}

/// what the CIC wrote back on the stick
pub(crate) fn result(o: &Opts) -> R<()> {
    let (root, _) = pick_stick(o)?;
    let dir = Path::new(&root);
    // which stick this is, from what is on it (the tab's choice only when the stick says nothing)
    let is = |p: &str| dir.join(p).exists();
    let removing = is("CPLRECOVERY.TXT") || (is("copie_scr.sh") && !is("CPL") && !is("AAP") && !is("CPLINSTALL.TXT"));
    let carplay = removing || is("CPL") || is("CPLINSTALL.TXT") || (o.carplay && !is("AAP"));
    let pl = plugin_for(if removing { "cic-remove" } else { "cic-result" }, carplay);
    let report = std::fs::read(dir.join(pl.report)).map(|d| String::from_utf8_lossy(&d).into_owned()).map_err(|_| {
        format!("No {} on the stick {root}: the CIC has not run the installer yet. In the car: wait until the CIC has fully started, \
            stick into the {}, and wait until it restarts by itself.", pl.report, if pl.carplay { "GLOVEBOX USB port" } else { "car's USB port" })
    })?;
    match verdict(&report, &pl) {
        Ok(v) => println!("RESULT: {v}"),
        Err(v) => println!("TO DO: {v}"),
    }
    println!("The CIC's own report ({}):", pl.report);
    for l in report.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
        println!("  {l}");
    }
    let count = |d: &str| std::fs::read_dir(dir.join(d)).map(|r| r.flatten().count()).unwrap_or(0);
    let (project, logs) = (pl.project, count(pl.logs));
    if logs > 0 {
        println!("{}: {logs} log files from the CIC (send them with an issue at {project}/issues if it does not work).", pl.logs);
    }
    if count(pl.dump) > 0 {
        println!("{}: this CIC's software is not known to {} yet. Its installer copied what is needed to the", pl.dump, pl.name);
        println!("stick's {} folder: open an issue at {project}/issues and attach it. Nothing was changed in the car.", pl.dump);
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
        assert!(mfi_check(&der, b"-----BEGIN PRIVATE KEY-----\nAAAA", "c", "k").unwrap_err().contains("openssl pkcs8"));
    }

    #[test]
    fn verdicts() {
        let cp = plugin_for("cic-stick", true);
        assert!(verdict("CarPlay installer 2026.12.15\nINSTALLED CPL/x\nINSTALLED_REBOOTING\n", &cp).unwrap().contains("CarPlay is installed"));
        assert!(verdict("x\nWARNING no MFI/ on the stick and none installed: CarPlay will not connect\nINSTALLED_REBOOTING", &cp).unwrap_err().contains("MFi"));
        assert!(verdict("x\nDSP_PATCH_FAILED_UNKNOWN_DSP_IMAGE rc=3\n", &cp).unwrap_err().contains("not supported"));
        assert!(verdict("x\nCP_FAIL CPL/libcicplay.so\nINSTALLED_REBOOTING", &cp).unwrap_err().contains("half way"));
        assert!(verdict("CarPlay installer 2026.12.15\n", &cp).unwrap_err().contains("did not finish"));
        let rm = plugin_for("cic-remove", true);
        assert!(verdict("=== CarPlay recovery / uninstall ===\nNOTHING_TO_REMOVE\n", &rm).unwrap().contains("nothing to remove"));
        assert!(verdict("=== x ===\nCPL_PLUGIN_REMOVED\nREMOVED a\n", &rm).unwrap().contains("CarPlay removed"));
        assert!(verdict("=== x ===\nREMOVE_FAILED a\n", &rm).unwrap_err().contains("not fully removed"));
    }
}
