// Wireless CarPlay bridge board (Radxa ZERO 3W, Radxa OS): get it ready with clicks.
//   radxa-sd     after flashing Radxa OS: put the home Wi-Fi + SSH + name into the card's first-boot file (/config)
//   radxa-setup  board on the home Wi-Fi (or on the laptop's USB): install the upstream bridge + nbt-light, it
//                finishes by itself and restarts as the car's CarPlay Wi-Fi
//   radxa-check  read-only status (home Wi-Fi, laptop USB at 10.42.0.1, or the car Wi-Fi)
// Scripts: the package's radxa/ scripts (GPL-3.0, their own headers kept) unchanged + radxa/nbt-light.sh (ours).
use crate::{Nbt, Opts, R};
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::time::Duration;

const DIR: &str = "/home/rock/nbt";
const NAME: &str = "BMW-CarPlay";
/// the one image the bridge was tried with; Radxa's older ones (kernel 5.10) cannot be a USB network card for the NBT
pub const IMAGE: &str = "https://github.com/radxa-build/radxa-zero3/releases/download/rsdk-b1/radxa-zero3_bookworm_kde_b1.output_512.img.xz";
const FILES: [(&str, &[u8]); 8] = [
    ("nbt-setup.sh", include_bytes!("../radxa/nbt-setup.sh")),
    ("nbt-net.sh", include_bytes!("../radxa/nbt-net.sh")),
    ("nbt-gadget.sh", include_bytes!("../radxa/nbt-gadget.sh")),
    ("nbt-bt-up.sh", include_bytes!("../radxa/nbt-bt-up.sh")),
    ("nbt-bridge.py", include_bytes!("../radxa/nbt-bridge.py")),
    ("nbt-gadget.service", include_bytes!("../radxa/nbt-gadget.service")),
    ("nbt-bridge.service", include_bytes!("../radxa/nbt-bridge.service")),
    ("nbt-light.sh", include_bytes!("../radxa/nbt-light.sh")),
];
const BEGIN: &str = "# nbt-aa begin";
const END: &str = "# nbt-aa end";

/// single-quote for sh
fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// rsetup splits first-boot lines on spaces and has no quoting: refuse what it would cut
pub(crate) fn wifi_ok(ssid: &str, pass: &str) -> R<()> {
    let plain = |s: &str| s.chars().all(|c| c.is_ascii_graphic());
    if ssid.is_empty() || !plain(ssid) {
        return Err("Home Wi-Fi name: needed, and without spaces or special letters (the Radxa's first-boot file cannot take them). Use the phone hotspot with a simple name if needed.".into());
    }
    if !pass.is_empty() && (!plain(pass) || pass.len() < 8 || pass.len() > 63) {
        return Err("Home Wi-Fi password: 8-63 characters without spaces.".into());
    }
    Ok(())
}

/// our block in before.txt: replaced on every run, put before the line that removes the first-boot package
fn edit_before(text: &str, ssid: &str, pass: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut skip = false;
    for l in text.lines() {
        let t = l.trim_end_matches('\r');
        if t == BEGIN {
            skip = true;
        } else if t == END {
            skip = false;
        } else if !skip {
            lines.push(t);
        }
    }
    let wifi = if pass.is_empty() { format!("connect_wi-fi {ssid}") } else { format!("connect_wi-fi {ssid} {pass}") };
    // rsetup may run before NetworkManager has scanned: each line retries ~10 s, three lines give it ~30-45 s
    let block = [BEGIN, "no_fail", "update_hostname BMW-CarPlay", "enable_service ssh", wifi.as_str(), wifi.as_str(), wifi.as_str(), END];
    let at = lines.iter().position(|l| l.starts_with("remove_packages")).unwrap_or(lines.len());
    let mut out: Vec<&str> = lines[..at].to_vec();
    out.extend(block);
    out.extend(&lines[at..]);
    out.join("\n") + "\n" // LF only: a CR would end up inside the Wi-Fi password
}

fn sd_dirs() -> Vec<PathBuf> {
    if let Ok(d) = std::env::var("NBT_SD_DIR") {
        return vec![PathBuf::from(d)];
    }
    ('D'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).filter(|p| p.join("config.txt").exists() && (p.join("before.txt").exists() || p.join("hw_intfc.conf").exists())).collect()
}

/// Make SD card: the Radxa's system onto the card (erases it), then the Wi-Fi like Prepare SD card
fn make_sd(o: &Opts) -> R<()> {
    // a Wi-Fi name that cannot work is said before anything is erased
    wifi_ok(&o.wifi.clone().unwrap_or_default(), &std::env::var("NBT_WIFI_PASSWORD").unwrap_or_default())?;
    crate::sdcard::make(o)?;
    println!("Waiting for Windows to show the card...");
    for _ in 0..60 {
        if !sd_dirs().is_empty() {
            return prepare_sd(o);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("SD card: the system is on it, but Windows does not show the card, so your Wi-Fi is not on it yet. Take the card out, put it in again, \
        then click Only add the Wi-Fi.".into())
}

fn prepare_sd(o: &Opts) -> R<()> {
    let ssid = o.wifi.clone().unwrap_or_default();
    let pass = std::env::var("NBT_WIFI_PASSWORD").unwrap_or_default();
    wifi_ok(&ssid, &pass)?;
    let dirs = sd_dirs();
    let dir = match dirs.as_slice() {
        [d] => d.clone(),
        [] => return Err("No Radxa SD card found: click Make SD card first. It is made already? Take the card out and put it in again.".into()),
        _ => return Err(format!("More than one Radxa SD card is in this laptop ({}): leave only one in.", dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", "))),
    };
    let before = dir.join("before.txt");
    let text = std::fs::read_to_string(&before).map_err(|_| format!("{} has no before.txt: this card already started once. Click Make SD card.", dir.display()))?;
    std::fs::write(&before, edit_before(&text, &ssid, &pass)).map_err(|e| format!("Cannot write {}: {e} (card write-protected?)", before.display()))?;
    println!("SD card {} ready: first start joins \"{ssid}\", turns SSH on, name {NAME}.", dir.display());
    println!("Next: SD card into the Radxa, power it (laptop USB or a phone charger, USB-C port marked OTG), wait 3 minutes, then Set up Radxa.");
    Ok(())
}

/// the SSH hello line, if a server answers
fn banner(host: &str, port: u16, ms: u64) -> Option<String> {
    let addr = (host, port).to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(ms)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).ok()?;
    let b = String::from_utf8_lossy(&buf[..n]).into_owned();
    b.starts_with("SSH-").then_some(b)
}

/// Debian SSH servers on this laptop's home network (/24 of the address the laptop goes out with)
fn scan(port: u16) -> Vec<String> {
    let Some(me) = UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| s.connect("192.0.2.1:9").ok().and(s.local_addr().ok())) else { return vec![] };
    let std::net::IpAddr::V4(ip) = me.ip() else { return vec![] };
    if !ip.is_private() {
        return vec![];
    }
    let o = ip.octets();
    let threads: Vec<_> = (1..=254u8)
        .filter(|&d| d != o[3])
        .map(|d| {
            let h = format!("{}.{}.{}.{d}", o[0], o[1], o[2]);
            std::thread::spawn(move || banner(&h, port, 400).filter(|b| b.contains("Debian")).map(|_| h))
        })
        .collect();
    threads.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
}

fn radxa_password() -> String {
    std::env::var("NBT_RADXA_PASSWORD").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "rock".into())
}

fn connect(o: &Opts) -> R<(Nbt, String)> {
    let pw = radxa_password();
    let mut hosts: Vec<String> = if o.host_given {
        vec![o.host.clone()]
    } else {
        // laptop USB (the board's own network) first, then its names on the home Wi-Fi
        vec!["10.42.0.1".into(), format!("{NAME}.local"), "radxa-zero3.local".into()]
    };
    let mut tried: Vec<String> = Vec::new();
    for round in 0..2 {
        if round == 1 {
            if o.host_given {
                break;
            }
            println!("Looking for the Radxa on this network ...");
            hosts = scan(o.port);
        }
        for h in &hosts {
            if tried.contains(h) || banner(h, o.port, 1500).is_none() {
                continue;
            }
            tried.push(h.clone());
            match Nbt::connect(h, o.port, "rock", &pw, &o.host_key) {
                Ok(n) => {
                    println!("Radxa found at {h}");
                    return Ok((n, h.clone()));
                }
                Err(e) if e.starts_with("Login failed") || e.starts_with(crate::KEY_MISMATCH) => continue, // another Debian machine
                Err(e) => return Err(e),
            }
        }
    }
    Err(if tried.is_empty() {
        "No Radxa found. Same Wi-Fi as this laptop (the one put on the SD card), or its OTG port on this laptop's USB? Give it 3 minutes after power-on.".into()
    } else {
        format!("Found SSH at {} but user rock did not log in (password changed?).", tried.join(", "))
    })
}

fn sudo(pw: &str, cmd: &str) -> String {
    format!("printf '%s\\n' {} | sudo -S -p '' sh -c {}", shq(pw), shq(cmd))
}

fn setup(o: &Opts) -> R<()> {
    let (r, host) = connect(o)?;
    let pw = radxa_password();
    let info = r.read("uname -sm; tr -d '\\000' < /proc/device-tree/model 2>/dev/null; echo; . /etc/os-release 2>/dev/null; echo \"$PRETTY_NAME\"; zcat /proc/config.gz 2>/dev/null | grep -q '^# CONFIG_USB_CONFIGFS_NCM is not set' && echo NO-NCM; true")?;
    println!("Board: {}", info.replace("NO-NCM", "").split_whitespace().collect::<Vec<_>>().join(" "));
    if !info.starts_with("Linux aarch64") {
        return Err("This is not a Radxa (64-bit ARM Linux): nothing changed.".into());
    }
    if !info.contains("ZERO 3") {
        // found by the network search: could be another board at home with the same default login - never touch it
        if !o.host_given {
            return Err(format!("{host} is not a Radxa ZERO 3W: nothing changed. (Sure it is the right board? Give its address with --host.)"));
        }
        println!("  note: not a ZERO 3W - tested setup is the Radxa ZERO 3W with Radxa OS bookworm");
    }
    if info.contains("NO-NCM") {
        return Err(format!("Wrong Radxa OS image on the SD card: this older one cannot work as the bridge. Flash this one: {IMAGE} Nothing changed."));
    }
    r.run(&sudo(&pw, "true"), b"", true).map_err(|_| "rock cannot use sudo with this password: nothing changed.".to_string())?;

    if !r.read("command -v avahi-browse >/dev/null && echo HAVE")?.contains("HAVE") {
        println!("Installing avahi-utils (needs the board's internet, 1-3 min) ...");
        r.run_t(&sudo(&pw, "apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq avahi-utils"), b"", true, 900)
            .map_err(|e| format!("Could not install avahi-utils: the Radxa needs internet for this one step (home Wi-Fi). {}", e.lines().last().unwrap_or("")))?;
    }

    r.run(&format!("mkdir -p {DIR}"), b"", true)?;
    for (name, data) in FILES {
        let text = String::from_utf8_lossy(data).replace("\r\n", "\n"); // Windows checkouts add CR; sh would choke
        println!("  copy {name}");
        r.run(&format!("cat > {DIR}/{name} && chmod 755 {DIR}/{name}"), text.as_bytes(), true)?;
    }
    let missing = r.read(
        "for t in python3 bluetoothctl sdptool avahi-publish avahi-browse avahi-daemon nmcli dnsmasq systemd-run; do \
         command -v $t >/dev/null 2>&1 || echo \"MISSING $t\"; done; \
         python3 -c 'import socket; socket.AF_BLUETOOTH' 2>/dev/null || echo 'MISSING python3 Bluetooth sockets'",
    )?;
    let missing: Vec<&str> = missing.lines().filter_map(|l| l.strip_prefix("MISSING ")).collect();
    if !missing.is_empty() {
        return Err(format!("The board's system lacks: {} (flash the Radxa OS image linked in step 1). Nothing set up yet.", missing.join(", ")));
    }

    println!("Making it light (no desktop, logs in RAM, fast boot) ...");
    let (_, out) = r.run_t(&sudo(&pw, &format!("sh {DIR}/nbt-light.sh")), b"", true, 300)?;
    print!("{}", String::from_utf8_lossy(&out));

    // the access point takes the Wi-Fi away from this SSH session: the board finishes on its own, then restarts
    let finish = format!("sh {DIR}/nbt-setup.sh > {DIR}/setup.log 2>&1; echo \"EXIT $?\" >> {DIR}/setup.log; sync; sleep 3; reboot");
    r.run(&sudo(&pw, &format!("systemctl reset-failed nbt-finish >/dev/null 2>&1; systemd-run --unit=nbt-finish --collect sh -c {}", shq(&finish))), b"", true)?;
    println!("\nThe Radxa ({host}) is finishing by itself and restarts in about 1 minute as the car Wi-Fi \"NBT-CarPlay\".");
    println!("Then: unplug it, plug it into the NBT USB port (cable into the Radxa's OTG port), ignition on.");
    println!("iPhone: Settings > Bluetooth > {NAME} (or \"BMW NBT\"; Check Radxa shows its exact name) > Pair (once). After that CarPlay starts by itself.");
    Ok(())
}

fn check(o: &Opts) -> R<()> {
    let (r, host) = connect(o)?;
    let pw = radxa_password();
    let script = "echo '== board'; tr -d '\\000' < /proc/device-tree/model 2>/dev/null; echo; uptime -p 2>/dev/null; \
        echo '== services'; for s in nbt-gadget nbt-bridge bluetooth avahi-daemon NetworkManager; do printf '%-14s %s\\n' $s $(systemctl is-active $s 2>/dev/null); done; \
        echo '== car Wi-Fi'; (grep -E '^(SSID|PSK|CHANNEL)=' /etc/nbt-bridge.conf 2>/dev/null || echo 'not set up') | sed 's/^PSK=.*/PSK=(set, not shown)/'; nmcli -t -f DEVICE,STATE,CONNECTION device 2>/dev/null; \
        echo '== USB to the NBT'; cat /sys/class/udc/*/state 2>/dev/null || echo none; \
        echo '== Bluetooth'; timeout 5 bluetoothctl show 2>/dev/null | grep -E 'Name|Powered|Discoverable|Pairable'; timeout 5 bluetoothctl devices Paired 2>/dev/null; \
        echo '== temperature'; awk '{printf \"%.0f C\\n\", $1/1000}' /sys/class/thermal/thermal_zone0/temp 2>/dev/null; \
        echo '== boot'; systemd-analyze 2>/dev/null | head -n 1; systemctl get-default 2>/dev/null; \
        echo '== setup log'; tail -n 4 /home/rock/nbt/setup.log 2>/dev/null; \
        echo '== bridge log'; journalctl -b -u nbt-bridge -n 10 --no-pager 2>/dev/null";
    let out = r.read(&sudo(&pw, script))?;
    println!("Radxa at {host}\n{out}");
    let active = |s: &str| out.lines().any(|l| l.starts_with(s) && l.trim_end().ends_with(" active"));
    let mut todo = Vec::new();
    if !out.contains("SSID=") {
        todo.push("not set up yet: click Set up Radxa".to_string());
    }
    for s in ["nbt-gadget", "nbt-bridge", "bluetooth", "avahi-daemon", "NetworkManager"] {
        if out.contains("SSID=") && !active(s) {
            todo.push(format!("{s} is not running: take the Radxa's power off, on again, wait 1 minute, click Check Radxa; still the same: click Set up Radxa again"));
        }
    }
    if out.contains("SSID=") && out.contains("== USB to the NBT\nnot attached") {
        todo.push("not plugged into the NBT (or the NBT is off): use the Radxa's OTG port".into());
    }
    for t in check_todo(&out) {
        todo.push(t);
    }
    // the name the iPhone lists: what Bluetooth itself says (the host name or main.conf's), not a guess
    let bt = out.lines().find_map(|l| l.trim().strip_prefix("Name: ")).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(NAME);
    if todo.is_empty() {
        println!("All good: plugged into the NBT, pair the iPhone with \"{bt}\" once (Settings > Bluetooth) and CarPlay starts by itself.");
    } else {
        println!("To do:\n{}", todo.iter().map(|t| format!("  - {t}")).collect::<Vec<_>>().join("\n"));
    }
    Ok(())
}

/// what else a check shows to do: a setup that ended with an error, a board running hot
fn check_todo(out: &str) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(code) = out.lines().filter_map(|l| l.trim().strip_prefix("EXIT ")).last().filter(|c| c.trim() != "0") {
        v.push(format!("the last Set up Radxa ended with error {code} (setup log above): put the Radxa on the home Wi-Fi and click Set up Radxa again"));
    }
    let temp = out.lines().skip_while(|l| *l != "== temperature").nth(1).and_then(|l| l.strip_suffix(" C")?.trim().parse::<i32>().ok());
    if let Some(t) = temp.filter(|t| *t >= 80) {
        v.push(format!("it runs hot ({t} C): give it air (not in a closed pocket or in the sun); it slows down or stops when too hot"));
    }
    v
}

pub fn run(o: &Opts) -> R<()> {
    match o.action.as_str() {
        "radxa-make" => make_sd(o),
        "radxa-sd" => prepare_sd(o),
        "radxa-setup" => setup(o),
        _ => check(o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_boot_block_goes_before_package_removal_and_replaces_itself() {
        let orig = "no_fail\nadd_user rock rock\nif headless enable_service ssh\nremove_packages rsetup-config-first-boot\n";
        let a = edit_before(orig, "Home", "secret123");
        let i_block = a.find(BEGIN).unwrap();
        assert!(i_block < a.find("remove_packages").unwrap());
        assert!(a.contains("enable_service ssh\nconnect_wi-fi Home secret123\n") && a.matches("connect_wi-fi Home secret123\n").count() == 3);
        let b = edit_before(&a, "Other", "");
        assert_eq!(b.matches(BEGIN).count(), 1);
        assert!(b.contains("connect_wi-fi Other\n") && !b.contains("Home"));
        assert!(!edit_before(&orig.replace('\n', "\r\n"), "H", "").contains('\r'));
    }

    #[test]
    fn wifi_values_rsetup_would_cut_are_refused() {
        assert!(wifi_ok("Home", "secret123").is_ok());
        assert!(wifi_ok("Home", "").is_ok());
        assert!(wifi_ok("My Home", "secret123").is_err());
        assert!(wifi_ok("Home", "with space1").is_err());
        assert!(wifi_ok("Home", "short").is_err());
        assert!(wifi_ok("", "secret123").is_err());
    }

    #[test]
    fn check_finds_failed_setup_and_heat() {
        let ok = "== temperature\n47 C\n== setup log\nnbt-setup: done.\nEXIT 0\n";
        assert!(check_todo(ok).is_empty());
        let bad = "== temperature\n85 C\n== setup log\nnbt-setup: missing: dnsmasq\nEXIT 1\n";
        let t = check_todo(bad);
        assert!(t.len() == 2 && t[0].contains("error 1") && t[1].contains("85 C"));
        assert!(check_todo("== temperature\n\n").is_empty()); // no sensor: nothing said
    }

    #[test]
    fn shell_quote() {
        assert_eq!(shq("a'b"), "'a'\\''b'");
    }
}
