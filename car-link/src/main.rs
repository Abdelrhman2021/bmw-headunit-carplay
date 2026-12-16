//! car-link: for a remote install. Lets the installer (somewhere else, on the same VPN) reach the BMW NBT head
//! unit on this laptop's ENET cable, for this session only. Run it, read the code and this laptop's VPN address to
//! the installer. Every connection must start with the code; 10 wrong codes stop it. Closing the window ends it,
//! and it ends by itself after 3 hours. It changes nothing on this laptop. GPL-3.0-only (see LICENSE).
//!
//! It only ever connects to the head unit it found on the ENET cable (a link-local address, ports 22 and 31):
//! never to an address the other side names.
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const HU: &str = "169.254.199.99";
const MAX_WRONG: u32 = 10;
const MAX_OPEN: usize = 16; // connections at once (one install uses a few); more are closed at once
const CODE_SECONDS: u64 = 10; // the code line must arrive within this
const HOURS: u64 = 3;

static STOPPED: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicUsize = AtomicUsize::new(0);

/// Test settings (a fake head unit, another port, a fixed code). Only in test builds (debug assertions on):
/// a release build never reads them.
fn test_hook(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
}

fn ssh_at(addr: &SocketAddr) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(addr, Duration::from_millis(1500)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
    let mut b = [0u8; 4];
    s.read_exact(&mut b).is_ok() && &b == b"SSH-"
}

/// a Windows program by its full path (never a same-named exe next to this one), no console window of its own
fn system_output(rel: &str, arg: &str) -> String {
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(std::path::PathBuf::from(windir).join(rel));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.arg(arg).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

fn ipv4s(text: &str) -> Vec<Ipv4Addr> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter_map(|w| w.parse().ok()).collect()
}

/// the head unit: its usual address, then every link-local neighbour on the ENET cable; port 22, then 31 (HU Tool)
fn head_units() -> Vec<SocketAddr> {
    if let Some(t) = test_hook("CARLINK_TARGET") {
        return t.parse().into_iter().collect(); // tests: the fake head unit
    }
    let mut hosts: Vec<Ipv4Addr> = vec![HU.parse().unwrap()];
    for ip in ipv4s(&system_output(r"System32\arp.exe", "-a")) {
        if link_local(ip) && !hosts.contains(&ip) {
            hosts.push(ip);
        }
    }
    hosts.iter().flat_map(|h| [22u16, 31].map(|p| SocketAddr::from((*h, p)))).collect()
}

fn link_local(ip: Ipv4Addr) -> bool {
    ip.octets()[..2] == [169, 254] && ip.octets()[2..] != [255, 255]
}

fn find_unit() -> Option<SocketAddr> {
    head_units().into_iter().find(ssh_at)
}

fn new_code() -> String {
    if let Some(c) = test_hook("CARLINK_CODE") {
        return c;
    }
    let mut h = RandomState::new().build_hasher(); // keyed from the OS random source
    h.write_u128(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    format!("{:06}", h.finish() % 1_000_000)
}

/// this laptop's addresses other people can reach (the VPN one among them)
fn my_addresses() -> Vec<Ipv4Addr> {
    let mut v: Vec<Ipv4Addr> = Vec::new();
    for ip in ipv4s(&system_output(r"System32\ipconfig.exe", "/all")) {
        let o = ip.octets();
        let skip = ip.is_loopback() || ip.is_unspecified() || ip.is_broadcast() || o[0] >= 224 || link_local(ip) || o[3] == 0 || o[3] == 255;
        if !skip && !v.contains(&ip) {
            v.push(ip);
        }
    }
    v
}

fn now() -> String {
    let s = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) % 86400;
    format!("{:02}:{:02}:{:02} UTC", s / 3600, s / 60 % 60, s % 60)
}

/// the first line of a connection: "NBTLINK <code>", whole within CODE_SECONDS (a slow drip is cut off)
fn read_line(s: &mut TcpStream) -> Option<String> {
    let start = Instant::now();
    let mut line = Vec::new();
    let mut b = [0u8; 1];
    while line.len() < 64 {
        let left = Duration::from_secs(CODE_SECONDS).checked_sub(start.elapsed())?;
        s.set_read_timeout(Some(left.max(Duration::from_millis(1)))).ok()?;
        s.read_exact(&mut b).ok()?;
        if b[0] == b'\n' {
            return String::from_utf8(line).ok();
        }
        line.push(b[0]);
    }
    None
}

/// same time whatever digit differs
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// One code check at a time, counted before the next one starts: however many connections arrive together, at
/// most MAX_WRONG wrong codes are ever compared. Some(true) = right code; None = the link has stopped.
/// A connection that does not even start with "NBTLINK " (a network scanner, a stray app) is closed without
/// counting, so it cannot stop the link for the installer.
fn check_code(got: Option<&str>, code: &str, wrong: &Mutex<u32>) -> Option<bool> {
    let mut n = wrong.lock().unwrap_or_else(|e| e.into_inner());
    if *n >= MAX_WRONG || STOPPED.load(Ordering::SeqCst) || !got.is_some_and(|g| g.starts_with("NBTLINK ")) {
        return None;
    }
    if got.is_some_and(|g| same(g, &format!("NBTLINK {code}"))) {
        return Some(true);
    }
    *n += 1;
    if *n >= MAX_WRONG {
        STOPPED.store(true, Ordering::SeqCst);
    }
    Some(false)
}

fn serve(mut c: TcpStream, code: &str, unit: SocketAddr, wrong: &Mutex<u32>) {
    let peer = c.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let line = read_line(&mut c);
    match check_code(line.as_deref().map(str::trim), code, wrong) {
        None => return, // stopped, or not a car link client: closed without a word
        Some(false) => {
            let _ = c.write_all(b"NBTLINK BADCODE\n");
            let n = *wrong.lock().unwrap_or_else(|e| e.into_inner());
            println!("{} wrong code from {peer} ({n} of {MAX_WRONG})", now());
            if n >= MAX_WRONG {
                println!("Too many wrong codes: car link stopped. Start it again for a new code.");
                wait_enter();
                std::process::exit(3);
            }
            return;
        }
        Some(true) => {}
    }
    // the unit may have moved between 22 and 31 (HU Tool stick out after the install): the found port first.
    // Only the address found at the start: never a new search, so no other device can take the session.
    let alt = SocketAddr::new(unit.ip(), if unit.port() == 22 { 31 } else { 22 });
    let to = [unit, alt].into_iter().find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).ok().map(|s| (a, s)));
    let Some((a, hu)) = to else {
        println!("{} the installer connected, but the head unit does not answer (ignition on, NBT started, cable in?)", now());
        return;
    };
    println!("{} installer {peer} connected to the head unit ({a})", now());
    let _ = c.set_read_timeout(None);
    let _ = (c.set_nodelay(true), hu.set_nodelay(true));
    let (mut c2, mut hu2) = match (c.try_clone(), hu.try_clone()) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };
    let up = std::thread::spawn(move || {
        let _ = std::io::copy(&mut c2, &mut hu2);
        let _ = hu2.shutdown(Shutdown::Write);
    });
    let (mut hu, mut c) = (hu, c);
    let _ = std::io::copy(&mut hu, &mut c);
    let _ = c.shutdown(Shutdown::Write);
    let _ = up.join();
}

fn wait_enter() {
    if test_hook("CARLINK_TARGET").is_none() {
        println!("Press Enter to close.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

fn main() {
    println!("Car link - lets your installer reach the car's head unit through this laptop, for this session only.\n");
    let unit = loop {
        if let Some(u) = find_unit() {
            break u;
        }
        println!("Looking for the head unit on the ENET cable ... (cable in, ignition on, iDrive started)");
        std::thread::sleep(Duration::from_secs(3));
    };
    let port: u16 = test_hook("CARLINK_PORT").and_then(|p| p.parse().ok()).unwrap_or(2222);
    // every address: the VPN's is not known beforehand; the code guards it
    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            println!("Cannot open port {port} ({e}). Is car link already open in another window?");
            wait_enter();
            std::process::exit(2);
        }
    };
    let code = new_code();
    println!("Head unit found ({unit}).\n");
    println!("Tell your installer:");
    println!("    Code:     {code}");
    let mine = my_addresses();
    match mine.len() {
        0 => println!("    Address:  the address your VPN app shows for this laptop"),
        _ => println!("    Address:  your VPN app's address for this laptop - one of: {}", mine.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ")),
    }
    if port != 2222 {
        println!("    Port:     {port}");
    }
    println!("\nIf Windows asks about network access: click Allow. Keep this window open until the installer says done.");
    println!("Closing it ends the link; it also ends by itself in {HOURS} hours.\n");
    // by the clock, checked twice a minute: a timer alone may not count the time the laptop slept
    let end = SystemTime::now() + Duration::from_secs(HOURS * 3600);
    std::thread::spawn(move || {
        while SystemTime::now() < end {
            std::thread::sleep(Duration::from_secs(30));
        }
        println!("{HOURS} hours are up: car link closed.");
        std::process::exit(0);
    });
    let code = Arc::new(code);
    let wrong = Arc::new(Mutex::new(0u32));
    for c in listener.incoming().flatten() {
        if STOPPED.load(Ordering::SeqCst) || OPEN.load(Ordering::SeqCst) >= MAX_OPEN {
            continue; // dropped: closed at once
        }
        OPEN.fetch_add(1, Ordering::SeqCst);
        let (code, wrong) = (code.clone(), wrong.clone());
        std::thread::spawn(move || {
            serve(c, &code, unit, &wrong);
            OPEN.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_six_digits() {
        for _ in 0..50 {
            let c = new_code();
            assert!(c.len() == 6 && c.chars().all(|d| d.is_ascii_digit()), "{c}");
        }
    }
    #[test]
    fn ipv4_from_text() {
        assert_eq!(ipv4s("IPv4 Address. . : 100.101.2.3(Preferred)\n 169.254.199.99  aa-bb").len(), 2);
    }
    #[test]
    fn at_most_ten_wrong_codes_are_ever_compared() {
        let wrong = Mutex::new(0);
        assert_eq!(check_code(Some("NBTLINK 123456"), "123456", &wrong), Some(true));
        for _ in 0..9 {
            assert_eq!(check_code(Some("NBTLINK 000000"), "123456", &wrong), Some(false));
        }
        assert!(!STOPPED.load(Ordering::SeqCst));
        assert_eq!(check_code(None, "123456", &wrong), None); // no code line at all: not counted
        assert_eq!(check_code(Some("GET / HTTP/1.1"), "123456", &wrong), None); // a scanner: not counted
        assert_eq!(check_code(Some("NBTLINK "), "123456", &wrong), Some(false)); // the 10th
        assert!(STOPPED.load(Ordering::SeqCst));
        // stopped: even the right code is no longer compared
        assert_eq!(check_code(Some("NBTLINK 123456"), "123456", &wrong), None);
        assert!(same("NBTLINK 1", "NBTLINK 1") && !same("NBTLINK 1", "NBTLINK 2") && !same("a", "ab"));
    }
}
