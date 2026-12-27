//! Wireless CarPlay / Android Auto on the original NBT. Since 2026.12.25.154 the CarPlay package brings it itself (USB Wi-Fi stick or the
//! NBT's own module): this module only says for Check how it is doing, and takes off the add-on that did it before (nbt-wireless by
//! aurimelisprojects, https://github.com/aurimelisprojects/nbt-wireless), which works only next to CarPlay 2026.12.14.

use crate::{q, Entry, Nbt, LINK, NATIVE_DIR, R, RT_DIR};
use std::time::Duration;

/// the old add-on: its folder, the animation's folder, "start with the head unit" and the script CarPlay's boot.sh runs then
const HOME: &str = "nbt-wireless";
const ANIM: &str = "langas";
const AUTO: &str = "trace-cluster";
const RUN: &str = "cluster-trace.sh";
/// how its own cluster-trace.sh is told from somebody else's
const MARK: &str = "nbt-wireless-launcher";

fn at(name: &str) -> R<String> {
    q(&format!("{RT_DIR}/{name}"))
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

// ---------------------------------------------------------------------------------------------------------------
// the built-in one (reads only)

pub struct Built {
    /// phones ticked in iDrive > CarPlay's Settings > Connections
    pub usb: usize,
    pub wireless: usize,
    wifi: String,
}

/// None: this CarPlay version has no wireless of its own (and no ticks: it takes every phone)
pub fn built_in(nbt: &Nbt, slot: char) -> R<Option<Built>> {
    let rt = q(RT_DIR)?;
    let out = nbt.read(&format!(
        "test -f {rt}/slot-{slot}/nbt_wifi && echo HAS; echo USB `ls {rt}/usb 2>/dev/null | grep -c '[.]on$'`; echo BT `ls {rt}/bt 2>/dev/null | grep -c '[.]on$'`; \
         tail -400 {NATIVE_DIR}/wifi.log 2>/dev/null | sed 's/^/WIFI /'"))?;
    let n = |k: &str| out.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let wifi = out.lines().filter_map(|l| l.strip_prefix("WIFI ")).collect::<Vec<_>>().join("\n");
    Ok(out.lines().any(|l| l.trim() == "HAS").then(|| Built { usb: n("USB "), wireless: n("BT "), wifi }))
}

impl Built {
    /// the last thing its Wi-Fi log says that matters: (what, all right)
    fn wifi_state(&self) -> (&'static str, bool) {
        self.wifi.lines().rev().find_map(|l| Some(if l.contains("on the network") || l.contains("handshake done") {
            ("a phone is on the car's Wi-Fi", true)
        } else if l.contains("access point \"") && l.contains(" up on channel") {
            ("the car's Wi-Fi is on, waiting for the phone", true)
        } else if l.contains("waiting for a stick") {
            ("no supported USB Wi-Fi stick found", false)
        } else if l.contains("chip's start failed") || l.contains("chip did not answer") {
            ("the USB Wi-Fi stick does not start", false)
        } else {
            return None;
        })).unwrap_or(("not started yet", true))
    }
    pub fn line(&self) -> String {
        match self.wireless {
            0 => "built in, no phone ticked for it".into(),
            n => format!("built in, {n} phone(s) ticked, {}", self.wifi_state().0),
        }
    }
    pub fn todo(&self) -> Option<&'static str> {
        if self.usb + self.wireless == 0 {
            return Some("no phone is ticked yet, so none is used: in the car hold BACK, press OPTION, Settings > Connections. Cable: plug the phone in, then tick it under Wired. \
                No cable: pair it with the car's Bluetooth, then tick it under Wireless");
        }
        (self.wireless > 0 && !self.wifi_state().1).then_some("wireless: the USB Wi-Fi stick is missing, does not start or is another model. Only these work: TP-Link Archer T3U, T3U Nano, T2U Nano, \
            Mercusys MA30N. Straight into the NBT's USB port, no hub; take it out and put it in again")
    }
}

// ---------------------------------------------------------------------------------------------------------------
// the old add-on nbt-wireless

/// its version, None: not there
pub fn old_addon(nbt: &Nbt) -> R<Option<String>> {
    let v = nbt.read(&format!("cat {}/version 2>/dev/null", at(HOME)?))?.trim().trim_start_matches('v').to_string();
    Ok((!v.is_empty()).then_some(v))
}

/// the programs that stay in the background: ended by their own pid files, only if the pid is still theirs
fn stop_helpers() -> String {
    [("langas", "/fs/ram3/nbt-aa-langas.pid"), ("touchpad", "/fs/ram3/nbt-touchpad.pid")].iter()
        .map(|(name, pid)| format!("if [ -f {pid} ]; then read p < {pid}; case \"`pidin -p $p ar 2>/dev/null`\" in *{name}*) kill $p;; esac; rm -f {pid}; fi; "))
        .collect::<String>() + "rm -f /fs/ram3/nbt-aa-langas"
}

/// No start with the car any more, and the running program ended (it gives the Bluetooth and the iPod program back itself).
pub fn stop(nbt: &Nbt) -> R<()> {
    let h = at(HOME)?;
    nbt.run(&format!("grep -q {MARK} {} 2>/dev/null && rm -f {}", at(RUN)?, at(AUTO)?), b"", false)?;
    let (_, out) = nbt.run_t(&format!("test -f {h}/wireless.sh && sh {h}/wireless.sh stop 2>&1; {}", stop_helpers()), b"", false, 260)?;
    let runs = nbt.read("pidin ar 2>/dev/null | grep -q 'wireless[.]sh run' && echo RUNNING")?.contains("RUNNING");
    if runs || String::from_utf8_lossy(&out).contains("DID NOT STOP") {
        return Err("The old wireless CarPlay add-on does not stop. It no longer starts with the car: restart the head unit, wait 3 minutes, then click the same button again.".into());
    }
    Ok(())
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

/// Takes the add-on off; somebody else's cluster-trace.sh stays. CarPlay and its settings are not touched.
pub fn remove(nbt: &Nbt) -> R<()> {
    let names = [HOME, "nbt-wireless.new", "nbt-wireless.old", ANIM, "langas.new", "langas.old"];
    let folders = names.iter().map(|n| at(n)).collect::<R<Vec<_>>>()?.join(" ");
    let (run, auto) = (at(RUN)?, at(AUTO)?);
    let seen = nbt.read(&format!("for d in {folders}; do test -e $d && echo THERE; done; grep -q {MARK} {run} 2>/dev/null && echo OURS"))?;
    let has = |k: &str| seen.lines().any(|l| l.trim() == k);
    if !has("THERE") && !has("OURS") {
        println!("The old wireless add-on (nbt-wireless) is not installed: nothing to remove.");
        return Ok(());
    }
    stop(nbt)?;
    let start = if has("OURS") { format!("{auto} {run}") } else { String::new() };
    if nbt.read(&format!("rm -rf {folders} {start}; for d in {folders} {start}; do test -e $d && echo LEFT; done"))?.contains("LEFT") {
        return Err("Some files of the old wireless CarPlay add-on could not be removed: restart the head unit and click the same button again.".into());
    }
    clean_label(nbt)?;
    // the NBT has no "sync"; its disk writes everything out about every 10 seconds
    println!("Waiting 12 seconds until the head unit has written everything ...");
    std::thread::sleep(Duration::from_secs(12));
    println!("wireless removed: the old add-on nbt-wireless is off this head unit.");
    Ok(())
}

/// After a CarPlay install: the new version does wireless itself. Never fails the install, except on a lost link (which resumes).
pub fn replaced(nbt: &Nbt) -> R<()> {
    if old_addon(nbt)?.is_none() {
        return Ok(());
    }
    println!("Taking off the old wireless add-on (nbt-wireless): this CarPlay has wireless built in ...");
    match remove(nbt) {
        Err(e) if e.starts_with(LINK) => Err(e),
        Err(e) => Ok(println!("  {e}\n  CarPlay itself is installed; the old add-on does not run next to it.")),
        ok => ok,
    }
}

/// for Save logs: both wireless parts' logs without Wi-Fi passwords and without whole Bluetooth addresses
pub fn logs(nbt: &Nbt) -> R<Vec<(String, Vec<u8>)>> {
    let h = at(HOME)?;
    let secrets = [conf(&nbt.read(&format!("cat {h}/conf 2>/dev/null"))?, "PASS").unwrap_or_default(), nbt.read(&format!("cat {} 2>/dev/null", at("wifi.psk")?))?];
    let secrets: Vec<&str> = secrets.iter().flat_map(|s| s.lines()).map(str::trim).filter(|s| s.len() >= 8).collect();
    let native = ["wifi.log", "wifi.log.1", "iapgate.log", "btlink.log"].map(|n| (n.to_string(), format!("{NATIVE_DIR}/{n}")));
    let ram = ["nbt-keygen.log", "nbt-wl/log", "nbt-wl/log.prev", "nbt-wl/wifi.log", "nbt-wl/wifi.prev", "nbt-wl/bt.log", "nbt-wl/aabt.log", "nbt-bmw/log", "nbt-aa-langas.log"]
        .map(|n| (n.to_string(), format!("/fs/ram3/{n}")));
    let old = ["version", "gave-up", "starts"].map(|n| (n.to_string(), format!("{RT_DIR}/{HOME}/{n}")));
    let mut out = Vec::new();
    for (name, path) in native.into_iter().chain(ram).chain(old) {
        let mut text = nbt.read(&format!("cat {path} 2>/dev/null"))?;
        for s in &secrets {
            text = text.replace(s, "***");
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
    fn the_wifi_log_tells_what_to_do() {
        let b = |usb, wireless, wifi: &str| Built { usb, wireless, wifi: wifi.into() };
        let wait = "wifi: waiting for a stick, supported 2357:011e TP-Link";
        let up = "wifi: access point \"BMW 12345\" up on channel 36, BSSID 00:11:22:33:44:55, WPA2-PSK (CCMP)";
        assert!(b(0, 0, "").todo().unwrap().contains("no phone is ticked"));
        assert!(b(1, 0, wait).todo().is_none()); // the cable only: a missing stick is no fault
        assert!(b(0, 1, wait).todo().unwrap().contains("T3U Nano"));
        assert!(b(0, 1, &format!("{wait}\n{up}")).todo().is_none());
        assert!(b(0, 1, &format!("{wait}\n{up}")).line().contains("waiting for the phone"));
        assert!(b(0, 1, &format!("{up}\nwifi: station x joined, handshake done\nwifi: 5 frames in")).line().contains("on the car's Wi-Fi"));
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
        assert_eq!(n, 1);
    }

    #[test]
    fn label_of_the_authors_installer() {
        assert_eq!(without_label("2026.12.14-W12203\n"), "2026.12.14\n");
        assert_eq!(without_label("2026.12.14.48-W12203-be19f03\n"), "2026.12.14.48-be19f03\n");
        assert_eq!(without_label("2026.12.14\n"), "2026.12.14\n");
        assert_eq!(without_label("test-W1"), "test-W1");
    }
}
