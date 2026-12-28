//! NBT CarPlay: a free one-click installer for the nbt-android-auto CarPlay / Android Auto
//! package (https://github.com/valinet/nbt-aacp) - a Rust rewrite of that package's Python installer, plus
//! check, auto-resume and a gateway reboot. GPL-3.0-only (see LICENSE and NOTICE.md). The CarPlay package itself is
//! never part of this program: it is the project's official release zip, downloaded and checked against its sha256,
//! and installed byte for byte as it came, under its own licences.
//! Same files, same A/B slots, same safety order as the original; faster: one SSH call per file (write + cksum
//! together, no full read-back), batched chmod/mv/mkdir, one preflight call, unchanged files never re-sent.
//!
//! Double-click: asks the root password, installs into the free slot (resumes by itself if the link drops), offers a
//! reboot. CLI: NBT-CarPlay [install|check|logs|reboot|uninstall|stick-normal|off-stick|ssh-stick|ssh-open|cic-stick|cic-update|cic-remove|cic-result|id6-installer|mynbt-apps|mgu-first-install|mgu-uninstall|mgu-status|mgu-ssh|evo-ssh|bav-ssh|online-fix|online-undo|knob-fix|knob-unfix|wireless-remove|radxa-sd|radxa-setup|radxa-check] [--host IP] [--port 22] [--user root] [--password PW]
//!      [--slot a|b] [--force] [--payload DIR] [--gateway IP] [--carplay (EntryNav2: Apple CarPlay, not Android Auto)]
#![windows_subsystem = "windows"]
mod cic;
mod encarplay;
mod evoaa;
mod entrynav2;
mod extras;
mod gui;
mod nbtevo;
mod privacy;
mod radxa;
mod sdcard;
mod sshopen;
mod wifi;
mod wireless;

use sha2::{Digest, Sha256};
use russh::{cipher, client, kex, mac, ChannelMsg, Preferred};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const DEFAULT_HOST: &str = "169.254.199.99";
/// where EntryNav2 head units answer on the ENET cable (the EntryNav2-Android-Auto guide's reference car)
const EN_HOST: &str = "169.254.1.0";
const WIFI_ADAPTER: &str = "No connection: the car is reached through a Wi-Fi ENET adapter or a router";
const RT_DIR: &str = "/var/opt/hmi/data/rw/NbtAndroidAutoRT";
const PLUGIN_DIR: &str = "/var/opt/hmi/data/rw/Plugins/NbtAndroidAuto";
/// the authors' own installer puts a whole install here and the head unit applies it at its next start (file `request`)
const UPDATE_DIR: &str = "/var/opt/hmi/data/rw/NbtAndroidAutoUpdate";
/// the package's optional start file in BMW's system folder ("Install with SRM"): this app never writes or removes it
const SRM_GUARD: &str = "/var/opt/sys/libnbt_aa_guard.so";
const SRM_FILES: [&str; 2] = [SRM_GUARD, "/var/opt/sys/srm.cfg"];
const SLOT_INFO: &str = "/fs/ram3/nbt-aa-slot-info";
const SLOT_LINK: &str = "/fs/ram3/nbt-aa-slot";
const NATIVE_DIR: &str = "/fs/ram3/nbt-aa-native";
/// the package's restart guard for this start of the head unit: "blocked" = started without the service
const GUARD_RAM: &str = "/fs/ram3/nbt-aa-guard";
pub const DEFAULT_PASSWORD: &str = "ts&SK412";
/// the public default EntryNav2 root password (published in shinjy0720 MINI-Custom-App-Installer), tried after the NBT one
pub const ENTRYNAV2_PASSWORD: &str = "Entry0?Evo!1";
const SLOT_MARK: &str = "unproven";
const SLOT_PROVEN: &str = "proven";
const TRIES: u32 = 3;

pub(crate) type R<T> = Result<T, String>;

/// errors of the link itself (cable, ignition, a restart of the unit): worth reconnecting and resuming
pub(crate) const LINK: &str = "Link lost";
/// the start of the error when the head unit's SSH key is not the one given
pub(crate) const KEY_MISMATCH: &str = "Not the head unit expected: its SSH key differs:";
/// the head unit's SSH key fingerprint this run saw (printed once)
static SEEN_KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

// ---------------------------------------------------------------------------------------------------------------
// safety: every path that goes into a command is checked here, so no command can touch anything outside our folders

pub(crate) fn safe_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn safe_path(p: &str) -> bool {
    let inside = [RT_DIR, PLUGIN_DIR, UPDATE_DIR, SLOT_LINK].iter().any(|d| p == *d || p.starts_with(&format!("{d}/")));
    inside && p[1..].split('/').all(safe_name)
}

/// read-only paths (logs, status) may also be the project's own RAM files
fn safe_read_path(p: &str) -> bool {
    safe_path(p)
        || [NATIVE_DIR, SLOT_INFO, "/fs/ram3/nbt-aa-plugin.log", "/fs/ram3/nbt-aa-boot.log", "/fs/ram3/nbt-aa-state",
            "/fs/ram3/nbt-cluster.log", "/fs/ram3/nbt-reboot.log", GUARD_RAM]
            .iter()
            .any(|d| p == *d || p.starts_with(&format!("{d}/")) && p[1..].split('/').all(safe_name))
}

fn q(p: &str) -> R<String> {
    if safe_path(p) {
        Ok(format!("'{p}'"))
    } else {
        Err(format!("Refused, nothing sent (outside our folders or odd characters): {p}"))
    }
}

fn qr(p: &str) -> R<String> {
    if safe_read_path(p) {
        Ok(format!("'{p}'"))
    } else {
        Err(format!("Refused read: {p}"))
    }
}

/// POSIX `cksum` CRC (CRC-32/CKSUM over the data, then its length).
pub(crate) fn posix_cksum(data: &[u8]) -> u32 {
    fn feed(crc: u32, b: u8) -> u32 {
        let mut c = crc ^ ((b as u32) << 24);
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        c
    }
    let mut crc = data.iter().fold(0u32, |c, &b| feed(c, b));
    let mut n = data.len();
    while n > 0 {
        crc = feed(crc, (n & 0xff) as u8);
        n >>= 8;
    }
    !crc
}

/// "crc size path" lines of cksum -> {path: (crc, size)}
fn parse_cksum(out: &[u8]) -> HashMap<String, (u32, usize)> {
    String::from_utf8_lossy(out)
        .lines()
        .filter_map(|l| {
            // QNX pads with "%10lu %10lu %s": leading spaces and runs of spaces between fields
            let l = l.trim_start();
            let (crc, rest) = l.split_once(char::is_whitespace)?;
            let rest = rest.trim_start();
            let (size, path) = rest.split_once(char::is_whitespace)?;
            Some((path.trim().to_string(), (crc.parse().ok()?, size.parse().ok()?)))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// payload (from the upstream release zip: payload/manifest.json + files)

struct Entry {
    path: String,
    mode: String,
    data: Vec<u8>,
}

fn load_payload(dir: &PathBuf) -> R<(String, Vec<(String, String, Vec<u8>)>)> {
    let text = std::fs::read_to_string(dir.join("manifest.json")).map_err(|e| {
        format!("Payload missing: {} ({e}). Put the 'payload' folder from the release next to this exe.", dir.display())
    })?;
    // the manifest is the official release's (pinned sha256), and every file is chained to it by its own sha256 below:
    // a payload folder from anywhere else is never installed
    let want = test_hook("NBT_TEST_MANIFEST_SHA256").unwrap_or_else(|| MANIFEST_SHA256.to_string());
    if sha256_hex(text.as_bytes()) != want {
        return Err(format!("Refused, nothing sent: {} is not the official {PACKAGE_FILE} payload (manifest.json sha256 differs). \
            Delete that folder; the official release is then downloaded and checked.", dir.display()));
    }
    let m: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("Payload damaged: manifest.json ({e})"))?;
    if m["layout"] != "slots" {
        return Err("The package is from before the slots: download the current release.".into());
    }
    let version = m["version"].as_str().unwrap_or("?").to_string();
    if !version.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Payload damaged: odd version text".into());
    }
    let mut files = Vec::new();
    for f in m["files"].as_array().ok_or("Payload damaged: manifest has no files")? {
        let bad = || "Payload damaged: bad manifest entry".to_string();
        let (src, target, mode, sha) = (
            f["source"].as_str().ok_or_else(bad)?,
            f["target"].as_str().ok_or_else(bad)?,
            f["mode"].as_str().ok_or_else(bad)?,
            f["sha256"].as_str().ok_or_else(bad)?,
        );
        if !src.split('/').all(safe_name) || mode.is_empty() || mode.len() > 4 || !mode.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
            return Err(format!("Payload damaged: bad manifest entry {src} {mode}"));
        }
        // optional ("Install with SRM"), and srm.cfg would replace the one that opens SSH on port 31: left out, as its own installer does
        if SRM_FILES.contains(&target) {
            continue;
        }
        if !safe_path(&target.replace("{slot}", &format!("{RT_DIR}/slot-a"))) {
            return Err(format!("Refused, nothing sent: the payload wants to write outside its folders ({target})"));
        }
        let data = std::fs::read(dir.join(src)).map_err(|e| format!("Payload missing: {src} ({e})"))?;
        let got: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if got != sha.to_ascii_lowercase() {
            return Err(format!("Payload damaged: {src} (download the release again)"));
        }
        files.push((target.to_string(), mode.to_string(), data));
    }
    if files.is_empty() {
        return Err("Payload damaged: no files".into());
    }
    // byte for byte as the release has it: its About page and notices are never changed
    Ok((version, files))
}

// ---------------------------------------------------------------------------------------------------------------
// SSH (exec channels only: the NBT's sshd has no reliable SFTP)

struct Client {
    expected: String,                         // the SHA256 fingerprint given (--host-key / NBT_HOST_KEY / the window), or empty
    rejection: Arc<std::sync::OnceLock<String>>,
    seen: Arc<std::sync::OnceLock<String>>,   // the fingerprint the head unit showed
}

impl client::Handler for Client {
    type Error = russh::Error;
    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let observed = key.public_key().fingerprint(russh::keys::HashAlg::Sha256).to_string();
        let _ = self.seen.set(observed.clone());
        // a fingerprint given is checked before any password is sent; none given: taken, and shown so it can be pinned next time
        if self.expected.is_empty() || observed == self.expected {
            return Ok(true);
        }
        let _ = self.rejection.set(format!("{KEY_MISMATCH} it shows {observed}, the one given is {}. Login stopped before the password was sent.", self.expected));
        Ok(false)
    }
}

/// SSH settings, tried in turn until the head unit accepts one (other units may differ):
///   0  modern + old fixed groups, no group exchange (car 2026-12-15, port 31: the NBT answered group exchange with a
///      1024-bit group, which russh refuses: "Key exchange init failed")
///   1  only what old OpenSSH / dropbear speak (SHA-1 groups, ssh-rsa / ssh-dss, CBC / 3DES, hmac-sha1)
///   2  russh's defaults (group exchange included) for a unit that offers nothing else
const SSH_PROFILES: usize = 3;
static SSH_OK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn ssh_config(profile: usize) -> client::Config {
    let d = Preferred::default();
    fn plus<T: Clone + PartialEq>(base: &[T], old: &[T]) -> Vec<T> {
        let mut v = base.to_vec();
        v.extend(old.iter().filter(|o| !base.contains(o)).cloned());
        v
    }
    let old_kex = [kex::DH_G14_SHA1, kex::DH_G1_SHA1];
    let old_key = [russh::keys::Algorithm::Rsa { hash: None }, russh::keys::Algorithm::Dsa];
    let old_cipher = [cipher::AES_128_CTR, cipher::AES_192_CTR, cipher::AES_256_CTR, cipher::AES_128_CBC, cipher::AES_192_CBC, cipher::AES_256_CBC, cipher::TRIPLE_DES_CBC];
    let old_mac = [mac::HMAC_SHA1, mac::HMAC_SHA256, mac::HMAC_SHA512];
    let preferred = match profile {
        0 => {
            let modern: Vec<_> = d.kex.iter().filter(|k| **k != kex::DH_GEX_SHA256 && **k != kex::DH_GEX_SHA1).cloned().collect();
            Preferred {
                kex: Cow::Owned(plus(&modern, &old_kex)),
                key: Cow::Owned(plus(&d.key, &old_key)),
                cipher: Cow::Owned(plus(&d.cipher, &old_cipher)),
                mac: Cow::Owned(plus(&d.mac, &old_mac)),
                ..d
            }
        }
        1 => Preferred {
            kex: Cow::Owned(old_kex.to_vec()),
            key: Cow::Owned(old_key.to_vec()),
            cipher: Cow::Owned(old_cipher.to_vec()),
            mac: Cow::Owned(old_mac.to_vec()),
            ..d
        },
        _ => Preferred {
            kex: Cow::Owned(plus(&d.kex, &old_kex)),
            key: Cow::Owned(plus(&d.key, &old_key)),
            cipher: Cow::Owned(plus(&d.cipher, &old_cipher)),
            mac: Cow::Owned(plus(&d.mac, &old_mac)),
            ..d
        },
    };
    client::Config {
        inactivity_timeout: Some(Duration::from_secs(150)),
        keepalive_interval: Some(Duration::from_secs(15)),
        preferred,
        ..Default::default()
    }
}

/// Remote install: the customer's car-link window shows a 6-digit code; it is sent first on every connection, before SSH.
fn link_code() -> Option<String> {
    std::env::var("NBT_LINK_CODE").ok().map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

fn open_tcp(addr: &SocketAddr, t: Duration) -> std::io::Result<TcpStream> {
    open_tcp_code(addr, t, link_code().as_deref())
}

/// A connection to the cable (169.254.x.x) leaves from the laptop address where the car's gateway answered: with a
/// second link-local network (Wi-Fi, another adapter) Windows may send it out the wrong one, and nothing answers
/// (2026-12-18 report: gateway on 169.254.1.10, a second adapter on 169.254.228.199, no head unit reached).
fn tcp_connect(addr: &SocketAddr, t: Duration) -> std::io::Result<TcpStream> {
    let from = match addr {
        SocketAddr::V4(a) if a.ip().octets()[..2] == [169, 254] => {
            let mut ifs: Vec<Ipv4Addr> = car_networks().into_iter().map(|c| c.0).filter(|l| l.octets()[..2] == [169, 254]).collect();
            ifs.dedup();
            (ifs.len() == 1).then(|| ifs[0])
        }
        _ => None,
    };
    match from {
        Some(from) => connect_from(from, addr, t),
        None => TcpStream::connect_timeout(addr, t),
    }
}

fn connect_from(from: Ipv4Addr, addr: &SocketAddr, t: Duration) -> std::io::Result<TcpStream> {
    let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, Some(socket2::Protocol::TCP))?;
    s.bind(&SocketAddr::new(IpAddr::V4(from), 0).into())?;
    s.connect_timeout(&(*addr).into(), t)?;
    Ok(s.into())
}

fn open_tcp_code(addr: &SocketAddr, t: Duration, code: Option<&str>) -> std::io::Result<TcpStream> {
    let mut s = tcp_connect(addr, t)?;
    if let Some(c) = code {
        s.write_all(format!("NBTLINK {c}\n").as_bytes())?;
    }
    Ok(s)
}

/// What the head unit offers (its KEXINIT, sent in clear before any encryption): kex, host key, cipher, mac.
/// Only for the error text when no settings worked.
fn ssh_offer(addr: &std::net::SocketAddr) -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let go = || -> std::io::Result<String> {
        let mut tcp = open_tcp(addr, Duration::from_secs(10))?;
        tcp.set_read_timeout(Some(Duration::from_secs(10)))?;
        tcp.write_all(b"SSH-2.0-nbt-aa\r\n")?;
        let mut r = BufReader::new(tcp);
        let mut banner = String::new();
        for _ in 0..20 {
            banner.clear();
            r.read_line(&mut banner)?;
            if banner.starts_with("SSH-") {
                break;
            }
        }
        let mut len = [0u8; 4];
        r.read_exact(&mut len)?;
        let n = u32::from_be_bytes(len) as usize;
        if !(17..=65536).contains(&n) {
            return Ok(format!("{} (no readable offer)", banner.trim()));
        }
        let mut pkt = vec![0u8; n];
        r.read_exact(&mut pkt)?;
        let mut i = 1 + 1 + 16; // padding length, message 20, cookie
        let mut lists = Vec::new();
        for _ in 0..5 {
            if i + 4 > pkt.len() {
                break;
            }
            let l = u32::from_be_bytes([pkt[i], pkt[i + 1], pkt[i + 2], pkt[i + 3]]) as usize;
            i += 4;
            lists.push(String::from_utf8_lossy(pkt.get(i..i + l).unwrap_or_default()).to_string());
            i += l;
        }
        let name = ["kex", "host key", "cipher", "cipher back", "mac"];
        Ok(format!("{}\n{}", banner.trim(), lists.iter().zip(name).map(|(l, n)| format!("  {n}: {l}")).collect::<Vec<_>>().join("\n")))
    };
    go().unwrap_or_else(|e| format!("(could not read the offer: {e})"))
}

pub(crate) struct Nbt {
    rt: tokio::runtime::Runtime,
    h: client::Handle<Client>,
}

impl Nbt {
    pub(crate) fn connect(host: &str, port: u16, user: &str, password: &str, host_key: &str) -> R<Nbt> {
        let addr = (host, port).to_socket_addrs().map_err(|e| format!("Bad address {host}: {e}"))?.next().ok_or("bad address")?;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let mut last = String::new();
        let mut handle = None;
        let first = SSH_OK.load(std::sync::atomic::Ordering::Relaxed);
        for profile in (first..SSH_PROFILES).chain(0..first) {
            let tcp = open_tcp(&addr, Duration::from_secs(20))
                .map_err(|e| format!("No connection to {host}:{port} ({e}). Cable, IP address and ignition?"))?;
            let _ = tcp.set_nodelay(true);
            tcp.set_nonblocking(true).map_err(|e| e.to_string())?;
            let (rejection, seen) = (Arc::new(std::sync::OnceLock::new()), Arc::new(std::sync::OnceLock::new()));
            let verifier = Client { expected: host_key.trim().to_owned(), rejection: rejection.clone(), seen: seen.clone() };
            let got = rt.block_on(async {
                let tcp = tokio::net::TcpStream::from_std(tcp).map_err(|e| e.to_string())?;
                tokio::time::timeout(Duration::from_secs(60), client::connect_stream(Arc::new(ssh_config(profile)), tcp, verifier))
                    .await
                    .map_err(|_| format!("{LINK} (SSH handshake timed out)"))?
                    .map_err(|e| format!("SSH handshake failed: {e}"))
            });
            if let Some(reason) = rejection.get() { return Err(reason.clone()); }
            match got {
                Ok(h) => {
                    SSH_OK.store(profile, std::sync::atomic::Ordering::Relaxed);
                    if let Some(k) = seen.get() {
                        if SEEN_KEY.set(k.clone()).is_ok() {
                            println!("Head unit SSH key {k}{}", if host_key.trim().is_empty() { "" } else { " (as given)" });
                        }
                    }
                    if profile > 0 && profile != first {
                        println!("SSH settings {} of {SSH_PROFILES} accepted", profile + 1);
                    }
                    handle = Some(h);
                    break;
                }
                Err(e) if e.starts_with("SSH handshake failed") => {
                    if profile + 1 < SSH_PROFILES {
                        println!("{e}: trying other SSH settings ({} of {SSH_PROFILES})", profile + 2);
                    }
                    last = e;
                }
                Err(e) => return Err(e),
            }
        }
        let Some(h) = handle else {
            return Err(format!("{last}. No SSH settings matched the head unit:\n{}", ssh_offer(&addr)));
        };
        let h = rt.block_on(async {
            let mut h = h;
            let mut ok = h.authenticate_password(user, password).await.map_err(|e| format!("{LINK} (login: {e})"))?.success();
            if !ok {
                // no root password at all (an NBT EVO after its SSH unlock): the "none" login
                ok = h.authenticate_none(user).await.map(|r| r.success()).unwrap_or(false);
            }
            if !ok {
                // some sshd builds take the password only as "keyboard-interactive": answer each prompt with it
                use russh::client::KeyboardInteractiveAuthResponse as K;
                if let Ok(mut r) = h.authenticate_keyboard_interactive_start(user, None::<String>).await {
                    for _ in 0..4 {
                        match r {
                            K::Success => { ok = true; break; }
                            K::InfoRequest { ref prompts, .. } => {
                                let answers = vec![password.to_string(); prompts.len()];
                                match h.authenticate_keyboard_interactive_respond(answers).await { Ok(n) => r = n, Err(_) => break }
                            }
                            K::Failure { .. } => break,
                        }
                    }
                }
            }
            if !ok {
return Err("Login failed: the head unit did not accept this root password. The app also tried the public NBT default (ts&SK412): this unit uses its own password - the one that came with its SSH unlock (NBT: HU Tool / FeatureInstaller; EntryNav2: the unlock service). Saved a wrong one? Delete password.txt next to the exe. No password? Do NBT Open SSH's steps 1-3 and leave the stick in: the app then uses the stick's SSH.".to_string());
            }
            Ok(h)
        })?;
        println!("SSH {user}@{host}:{port} connected");
        Ok(Nbt { rt, h })
    }

    pub(crate) fn run(&self, cmd: &str, stdin: &[u8], check: bool) -> R<(i32, Vec<u8>)> {
        self.run_t(cmd, stdin, check, 180)
    }
    pub(crate) fn run_t(&self, cmd: &str, stdin: &[u8], check: bool, secs: u64) -> R<(i32, Vec<u8>)> {
        let (code, out, err) = self.rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(secs), async {
                let link = |what: &str, e: russh::Error| format!("{LINK} ({what}: {e})");
                let mut ch = self.h.channel_open_session().await.map_err(|e| link("open", e))?;
                // an sshd started by an unlock tool may come with a bare PATH: the system's folders first
                // the HU Tool stick's SSH on an F10 NBT has PATH=/usr/bin:/bin:/usr/sbin:/sbin and no `head`; the unit's
                // own login adds /boot/bin and /opt/sys/bin (added last: the tools found first stay the same)
                let cmd = format!("PATH=/bin:/usr/bin:/sbin:/usr/sbin:/proc/boot:$PATH:/boot/bin:/opt/sys/bin; export PATH; {cmd}");
                ch.exec(true, cmd.as_str()).await.map_err(|e| link("exec", e))?;
                if !stdin.is_empty() {
                    ch.data(stdin).await.map_err(|e| link("send", e))?;
                }
                ch.eof().await.map_err(|e| link("eof", e))?;
                let (mut out, mut err, mut code) = (Vec::new(), Vec::new(), None);
                // done when the channel closes, not at the exit status: output can still follow it
                while let Some(msg) = ch.wait().await {
                    match msg {
                        ChannelMsg::Data { ref data } => out.extend_from_slice(data),
                        ChannelMsg::ExtendedData { ref data, .. } => err.extend_from_slice(data),
                        ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                        _ => {}
                    }
                }
                let code = code.ok_or_else(|| format!("{LINK} (no exit status)"))?;
                Ok::<_, String>((code as i32, out, err))
            })
            .await
            .map_err(|_| format!("{LINK} (timeout: {cmd})"))?
        })?;
        if check && code != 0 {
            let msg = String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).into_owned();
            return Err(format!("Command failed ({code}): {cmd}\n{}", msg.trim()));
        }
        Ok((code, out))
    }

    pub(crate) fn read(&self, cmd: &str) -> R<String> {
        Ok(String::from_utf8_lossy(&self.run(cmd, b"", false)?.1).into_owned())
    }

    /// Write data to path.tmp and verify it in the same call (cksum); read back in full only if cksum is missing.
    fn upload(&self, path: &str, data: &[u8]) -> R<()> {
        let tmp = q(&format!("{path}.tmp"))?;
        // big files over a slow remote link: at least 20 KB/s before it counts as a dropped link
        let (code, out) = if data.len() > PIECE && SMALL_PIECES.load(std::sync::atomic::Ordering::Relaxed) {
            let mut code = 0;
            for (i, piece) in data.chunks(PIECE).enumerate() {
                code = self.run(&format!("cat {} {tmp}", if i == 0 { ">" } else { ">>" }), piece, false)?.0;
                if code != 0 {
                    break;
                }
            }
            if code == 0 { self.run_t(&format!("cksum {tmp}"), b"", false, 180)? } else { (code, Vec::new()) }
        } else {
            self.run_t(&format!("cat > {tmp} && cksum {tmp}"), data, false, 180 + data.len() as u64 / 20_000)?
        };
        let ok = match parse_cksum(&out).into_values().next() {
            // a cksum that counts differently is no failure: then the full read-back decides
            Some(sum) => sum == (posix_cksum(data), data.len()) || self.run(&format!("cat {tmp}"), b"", false)?.1 == data,
            None if code == 127 || code == 0 => self.run(&format!("cat {tmp}"), b"", false)?.1 == data,
            None => {
                let _ = self.run(&format!("rm -f {tmp}"), b"", false);
                return Err(format!("Cannot write {path} (code {code}): head unit storage full or read-only?"));
            }
        };
        if !ok {
            let _ = self.run(&format!("rm -f {tmp}"), b"", false);
            return Err(format!("Read-back mismatch: {path}"));
        }
        Ok(())
    }

    /// chmod + rename every uploaded .tmp into place
    fn finalize(&self, entries: &[&Entry]) -> R<()> {
        if entries.is_empty() {
            return Ok(());
        }
        // a few files per call: one line for a whole release (28+ files, ~9 KB) was cut off. Safe in parts: the
        // slot stays "unproven" until every file is in place, so the loader never starts a half-moved slot
        for chunk in entries.chunks(6) {
            let mut parts = Vec::new();
            for e in chunk {
                let (t, p) = (q(&format!("{}.tmp", e.path))?, q(&e.path)?);
                parts.push(format!("chmod {} {t} && mv {t} {p}", e.mode));
            }
            self.run(&parts.join(" && "), b"", true)?;
        }
        Ok(())
    }

    fn put(&self, e: &Entry) -> R<()> {
        self.upload(&e.path, &e.data)?;
        self.finalize(&[e])
    }

    fn sums(&self, paths: &[&str]) -> R<HashMap<String, (u32, usize)>> {
        let mut all = HashMap::new();
        for chunk in paths.chunks(40) {
            // keep each command line short for QNX's shell
            let list = chunk.iter().map(|p| q(p)).collect::<R<Vec<_>>>()?.join(" ");
            all.extend(parse_cksum(&self.run(&format!("cksum {list} 2>/dev/null"), b"", false)?.1));
        }
        Ok(all)
    }

    fn listing(&self, dir: &str) -> R<Vec<String>> {
        Ok(self.read(&format!("ls {} 2>/dev/null", qr(dir)?))?.split_whitespace().filter(|n| safe_name(n)).map(String::from).collect())
    }
}

fn same(sums: &HashMap<String, (u32, usize)>, e: &Entry) -> bool {
    sums.get(&e.path) == Some(&(posix_cksum(&e.data), e.data.len()))
}

fn name_of(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

// ---------------------------------------------------------------------------------------------------------------

pub(crate) const PRIVACY_NOTE: &str = "Street names, phone names and numbers, positions, the VIN, Wi-Fi names and passwords are taken out where the app knows them. Please still look through the zip before you post it.";
/// some cars do not react to the button at all (owners' reports, 26 Dec 2026)
const NO_REACTION: &str = "Nothing happens? Some cars do not react to it: lock the car, keep the key away until it sleeps (10 to 30 minutes), then ignition on.";
/// set after a lost link: big files then go in small pieces (issue 64: one 1 MB file stalled at the same place on every try)
static SMALL_PIECES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const PIECE: usize = 64 * 1024;

/// Checks it is an original NBT; with `write`, also creates our folders and proves they are writable.
const MARGIN_KB: u64 = 30 * 1024; // never leave the HMI data partition with less than this

/// free KB on the HMI data partition (df -k: the "available" column is third from the end, also when df wraps)
fn free_kb(nbt: &Nbt) -> Option<u64> {
    if let Some(k) = nbt.read("df -k /var/opt/hmi/data/rw 2>/dev/null").ok().and_then(|o| parse_df_avail(&o)) {
        return Some(k);
    }
    // a df without -k counts 512-byte blocks
    let out = nbt.read("df /var/opt/hmi/data/rw 2>/dev/null").ok()?;
    parse_df_avail(&out).map(|b| if out.lines().next().is_some_and(|h| h.contains("512")) { b / 2 } else { b }) // header only: 1512340 is no block size
}

pub(crate) fn parse_df_avail(out: &str) -> Option<u64> {
    let f: Vec<&str> = out.lines().rev().find(|l| !l.trim().is_empty())?.split_whitespace().collect();
    if f.len() < 4 || !f[f.len() - 2].ends_with('%') {
        return None;
    }
    f[f.len() - 3].parse().ok()
}

/// a second check after the NBT EVO one, on the NBT way's own reads: QNX, and no part of an iDrive 5 / 6 unit
fn nbt_family(out: &str) -> R<()> {
    if !out.lines().any(|l| l.trim() == "QNX") {
        return Err("This is not a QNX head unit: check the IP address.".into());
    }
    if out.lines().any(|l| l.trim() == "EVO_SIGN") {
        return Err("This head unit has parts of an NBT EVO (iDrive 5 / 6), so the NBT package is not for it. Nothing was written. \
            If iDrive just started: wait 2 minutes, then try again. Still this? Click Check and use the apps listed under NBT EVO.".into());
    }
    Ok(())
}

fn preflight(nbt: &Nbt, write: bool) -> R<Vec<String>> {
    let probe = q(&format!("{RT_DIR}/.write-test"))?;
    let cmd = "uname -s; uname -r; \
         test -d /var/opt/hmi/data/rw && echo OK_HMI; \
         test -x /opt/mm/bin/NmeCmdLine && echo OK_NME; \
         test -f /opt/mm/lib/cinemo/cinemo_classes.xml && echo OK_CINEMO; \
         test -f /opt/sys/lib/libsys_dsi_colibry.so.3 && echo OK_DSI; \
         test -e '/dev/DisplayManager:0' && echo OK_DM; \
         test -d /var/opt/hmi/data/rw/Plugins/NbtAad && echo AAD; \
         test -d /opt/hmi/ID5 && echo EVO_SIGN; test -d /net/hu-omap && echo EVO_SIGN"
        .to_string();
    let out = nbt.read(&cmd)?;
    let has = |k: &str| out.lines().any(|l| l.trim() == k);
    println!("System: {}", out.lines().take(2).collect::<Vec<_>>().join(" "));
    nbt_family(&out)?;
    let mut warnings = Vec::new();
    for (k, what, required) in [
        ("OK_HMI", "HMI data directory", true),
        ("OK_NME", "Cinemo NmeCmdLine (video decoder)", true),
        ("OK_CINEMO", "Cinemo configuration", true),
        ("OK_DSI", "DSI library (iDrive controller)", false),
        ("OK_DM", "DisplayManager (picture)", false),
    ] {
        let ok = has(k);
        println!("  {} {what}", if ok { "ok     " } else if required { "MISSING" } else { "warning" });
        if required && !ok {
            return Err(format!("Unsupported head unit: {what} not found. Only the original NBT (iDrive 4, not EVO) works."));
        }
        if !ok {
            warnings.push(format!("{what} not found: if the controller or picture fails, click Reboot head unit once; still the same: this head unit lacks a part CarPlay needs, click Remove"));
        }
    }
    if has("AAD") {
        warnings.push("another Android Auto add-on (NbtAad) is installed: do not run both at once".into());
    }
    // only now, on a unit that passed: create our folders and prove they are writable
    if write && !nbt.read(&format!("mkdir -p {} {} && touch {probe} && rm -f {probe} && echo OK_WRITE", q(RT_DIR)?, q(PLUGIN_DIR)?))?.contains("OK_WRITE") {
        return Err("The HMI data directory is read-only: restart the head unit and try again.".into());
    }
    Ok(warnings)
}

fn slot_state(nbt: &Nbt) -> R<(Option<char>, char)> {
    let out = nbt.read(&format!("cat {} 2>/dev/null; echo ---; cat {} 2>/dev/null", qr(SLOT_INFO)?, q(&format!("{RT_DIR}/slot"))?))?;
    let (info, file) = out.split_once("---").unwrap_or((&out, ""));
    let running = info.lines().find_map(|l| l.trim().strip_prefix("running=")).and_then(|r| r.chars().next()).filter(|c| "ab".contains(*c));
    let selected = if file.trim().to_lowercase().starts_with('b') { 'b' } else { 'a' };
    Ok((running, selected))
}

fn install(nbt: &Nbt, version: &str, files: &[(String, String, Vec<u8>)], slot: Option<char>, force: bool) -> R<()> {
    let r = install_steps(nbt, version, files, slot, force);
    if let Err(e) = &r {
        // stopped for good (not a dropped link, which resumes): never leave half-written files filling the HMI storage
        if !e.starts_with(LINK) {
            let rt = q(RT_DIR)?;
            let _ = nbt.run(&format!("rm -f {rt}/slot-a/*.tmp {rt}/slot-b/*.tmp; rm -rf {rt}/plugin.new"), b"", false);
        }
    }
    r
}

fn install_steps(nbt: &Nbt, version: &str, files: &[(String, String, Vec<u8>)], slot: Option<char>, force: bool) -> R<()> {
    println!("Package {version}, {} files", files.len());
    for w in preflight(nbt, true)? {
        println!("  warning: {w}");
    }
    // a full HMI data partition is what could really upset iDrive: refuse before one byte is written
    let need_kb = files.iter().map(|f| f.2.len() as u64).sum::<u64>() / 1024 + MARGIN_KB;
    let free = free_kb(nbt);
    match free {
        Some(f) if f < need_kb => {
            return Err(format!("Not enough space on the head unit: {} MB free, {} MB needed. Nothing was written.", f / 1024, need_kb / 1024 + 1));
        }
        Some(f) => println!("  ok      space: {} MB free", f / 1024),
        None => println!("  warning space: could not be read, going on (each file is checked as it is written)"),
    }
    // an install or uninstall still waiting for the next start would undo this one
    nbt.run(&format!("chmod 700 {}; rm -rf {}", q(RT_DIR)?, q(UPDATE_DIR)?), b"", false)?;
    let (running, selected) = slot_state(nbt)?;
    // default: the slot NOT running, so the working version stays as fallback
    let target = slot.unwrap_or(match running { Some('a') => 'b', Some('b') => 'a', _ => selected });
    if Some(target) == running && !force {
        return Err(format!("Refused: slot {} is the one running now (no fallback). Pick the other slot, or add --force.", target.to_ascii_uppercase()));
    }
    println!("Installing into slot {} (running: {})", target.to_ascii_uppercase(), running.map_or("none".into(), |c| c.to_ascii_uppercase().to_string()));
    let slot_dir = format!("{RT_DIR}/slot-{target}");

    let (mut plugin, mut rest) = (Vec::new(), Vec::new());
    let mut seen = BTreeSet::new();
    for (t, mode, data) in files {
        let path = t.replace("{slot}", &slot_dir);
        q(&path)?; // refuse anything outside our folders before a single byte is sent
        if !seen.insert(path.clone()) {
            return Err(format!("Payload damaged: {path} twice"));
        }
        let e = Entry { path, mode: mode.clone(), data: data.clone() };
        if e.path.starts_with(&format!("{PLUGIN_DIR}/")) { plugin.push(e) } else { rest.push(e) }
    }
    if plugin.is_empty() || rest.is_empty() {
        return Err("Payload damaged: the loader or the slot files are missing".into());
    }

    // 1. mark the slot unproven first, and create every folder, in one call
    let dirs: BTreeSet<&str> = rest.iter().map(|e| e.path.rsplit_once('/').unwrap().0).collect();
    let dirs = dirs.iter().map(|d| q(d)).collect::<R<Vec<_>>>()?.join(" ");
    let (sd, mark, proven) = (q(&slot_dir)?, q(&format!("{slot_dir}/{SLOT_MARK}"))?, q(&format!("{slot_dir}/{SLOT_PROVEN}"))?);
    nbt.run(&format!("mkdir -p {sd} {dirs} && touch {mark} && rm -f {proven}"), b"", true)?;

    // 2. files: skip the ones already there, upload the rest, then chmod+rename all in one call
    let sums = if force { HashMap::new() } else { nbt.sums(&rest.iter().map(|e| e.path.as_str()).collect::<Vec<_>>())? };
    let (unchanged, changed): (Vec<&Entry>, Vec<&Entry>) = rest.iter().partition(|e| same(&sums, e));
    let mut by_mode: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for e in &unchanged {
        println!("  same  {:<46} {:>8} bytes", name_of(&e.path), e.data.len());
        by_mode.entry(&e.mode).or_default().push(q(&e.path)?);
    }
    if !by_mode.is_empty() {
        let cmd = by_mode.iter().map(|(m, ps)| format!("chmod {m} {}", ps.join(" "))).collect::<Vec<_>>().join(" && ");
        nbt.run(&cmd, b"", true)?;
    }
    for e in &changed {
        println!("  write {:<46} {:>8} bytes", name_of(&e.path), e.data.len());
        nbt.upload(&e.path, &e.data)?;
    }
    nbt.finalize(&changed)?;
    println!("  {} of {} files unchanged, not written again", unchanged.len(), rest.len());

    // files of an older version this package does not have (boot.sh would still start a program it finds)
    let in_slot: Vec<&Entry> = rest.iter().filter(|e| e.path.starts_with(&format!("{slot_dir}/"))).collect();
    let moved: BTreeSet<String> = in_slot.iter().map(|e| name_of(&e.path).to_string()).collect();
    // top level of the slot: a lib/x.so keeps lib, not only x.so
    let mut keep: BTreeSet<String> = in_slot.iter().filter_map(|e| e.path[slot_dir.len() + 1..].split('/').next().map(str::to_string)).collect();
    keep.extend([SLOT_MARK.to_string(), "version".to_string()]);
    for name in nbt.listing(&slot_dir)? {
        if !keep.contains(&name) {
            println!("  remove {name} (not in this package)");
            nbt.run(&format!("rm -rf {}", q(&format!("{slot_dir}/{name}"))?), b"", false)?;
        }
    }
    nbt.put(&Entry { path: format!("{slot_dir}/version"), mode: "644".into(), data: format!("{version}\n").into_bytes() })?;

    // 3. complete: mark goes, then the slot file names the slot (last step of the slot)
    nbt.run(&format!("rm -f {mark}"), b"", true)?;
    nbt.put(&Entry { path: format!("{RT_DIR}/slot"), mode: "644".into(), data: format!("{target}\n").into_bytes() })?;
    println!("Slot {} complete", target.to_ascii_uppercase());

    // 4. loader + manifest: swapped in together, never one of each
    let names: BTreeSet<String> = plugin.iter().map(|e| name_of(&e.path).to_string()).collect();
    let present: BTreeSet<String> = nbt.listing(PLUGIN_DIR)?.into_iter().collect();
    let psums = if force { HashMap::new() } else { nbt.sums(&plugin.iter().map(|e| e.path.as_str()).collect::<Vec<_>>())? };
    if present == names && plugin.iter().all(|e| same(&psums, e)) {
        names.iter().for_each(|n| println!("  same  {n}"));
    } else {
        let (staging, old) = (format!("{RT_DIR}/plugin.new"), format!("{RT_DIR}/plugin.old"));
        let (st, ol, pd) = (q(&staging)?, q(&old)?, q(PLUGIN_DIR)?);
        nbt.run(&format!("rm -rf {st} {ol} && mkdir -p {st}"), b"", true)?;
        let staged: Vec<Entry> = plugin.iter().map(|e| Entry { path: format!("{staging}/{}", name_of(&e.path)), mode: e.mode.clone(), data: e.data.clone() }).collect();
        for e in &staged {
            println!("  write {:<46} {:>8} bytes", name_of(&e.path), e.data.len());
            nbt.upload(&e.path, &e.data)?;
        }
        nbt.finalize(&staged.iter().collect::<Vec<_>>())?;
        // one command: the head unit finishes it even if the connection drops right after
        nbt.run(&format!("(test ! -d {pd} || mv {pd} {ol}) && mv {st} {pd}"), b"", true)?; // plugin.old stays as a fallback until the next install
        println!("  loader and manifest swapped in");
    }

    // 5. tidy-up of pre-slot installs (same names in the package folder itself) + small flags, one call
    let moved = moved.iter().chain(std::iter::once(&"VERSION".to_string())).map(|n| q(&format!("{RT_DIR}/{n}"))).collect::<R<Vec<_>>>()?.join(" ");
    let dpi = q(&format!("{RT_DIR}/vid.dpi"))?;
    let rt = q(RT_DIR)?;
    nbt.run(
        &format!(
            // the package's own diagnostics that nothing trims: graphics-hang recordings (newest 3 kept), guard log tail
            "rm -f {moved}; rm -f {}; test -f {dpi} || echo 100 > {dpi}; rm -f {} {}; {}; \
             n=0; for f in `ls -dt {rt}/freeze-* 2>/dev/null`; do n=$((n+1)); test $n -gt 3 && rm -rf \"$f\"; done; \
             G={rt}/boot.guard.log; test -f $G && tail -200 $G > $G.t && mv $G.t $G; true",
            q(&format!("{SLOT_LINK}/{SLOT_MARK}"))?,
            q(&format!("{RT_DIR}/disabled"))?,
            q(&format!("{RT_DIR}/gateway"))?,
            // the car's own settings (carplay.off, decoder.off, session-logs) stay as they are
            ":".to_string()
        ),
        b"",
        false,
    )?;
    wireless::replaced(nbt)?;
    println!("\nDone. Reboot the head unit, then keep the ignition on 2 minutes (red countdown turns green).");
    println!("Then tick your phone once: hold BACK, press OPTION, Settings > Connections > Wired (plug the phone in first) or Wireless (pair it with the car's Bluetooth first).");
    Ok(())
}

/// Some(()) when it was removed, None when nothing of it was there (then no restart is needed)
fn uninstall(nbt: &Nbt) -> R<Option<()>> {
    let rt = q(RT_DIR)?;
    let seen = nbt.read(&format!("uname -s; test -d /opt/hmi/ID5 && echo EVO_SIGN; test -d /net/hu-omap && echo EVO_SIGN; \
        test -e {rt} && echo OURS; test -e {} && echo OURS; test -e {} && echo OURS; \
        test -e {SRM_GUARD} && echo SRM", q(PLUGIN_DIR)?, q(UPDATE_DIR)?))?;
    nbt_family(&seen)?;
    // its start file in BMW's system folder must go together with its setting: only its own installer does that in the right order
    if seen.lines().any(|l| l.trim() == "SRM") {
        return Err("This CarPlay was put in with \"Install with SRM\" of its authors' own installer, which also takes it off: click Uninstall there. Nothing was changed.".into());
    }
    if !seen.lines().any(|l| l.trim() == "OURS") {
        println!("Not installed: nothing to remove.");
        return Ok(None);
    }
    // its programs live in this folder and may be running: ended first, by its own stop
    if wireless::old_addon(nbt)?.is_some() {
        println!("  stopping the old wireless add-on (it is removed too)");
        wireless::stop(nbt)?;
    }
    nbt.run(&format!("test -d {rt} && touch {}", q(&format!("{RT_DIR}/disabled"))?), b"", false)?;
    println!("  stopping the Android Auto service");
    nbt.run("slay -f -Q -s TERM native_service; slay -f -Q -s TERM nbt_cluster; slay -f -Q -s TERM nbt_remote", b"", false)?;
    std::thread::sleep(Duration::from_secs(3));
    nbt.run(&format!("rm -f {} {}", q(SLOT_LINK)?, qr(SLOT_INFO)?), b"", false)?;
    for dir in [PLUGIN_DIR, RT_DIR, UPDATE_DIR] {
        let d = q(dir)?;
        let (code, _) = nbt.run(&format!("rm -r {d} 2>/dev/null; test -e {d}"), b"", false)?;
        if code == 0 {
            return Err(format!("Could not remove {dir}"));
        }
        println!("  removed {dir}");
    }
    println!("Uninstalled. Reboot the head unit now.");
    Ok(Some(()))
}

/// What is on the unit and what to do next. Reads only.
/// What other owners' logs taught (public issue reports, 2026-12): the log pattern -> the fix to try
fn iphone_hint(log: &str, ehci_errors: usize) -> Option<&'static str> {
    let last = |s: &str| log.rfind(s);
    if log.contains("does not start like a certificate") || log.contains("acp: certificate 0 bytes") {
        return Some("the car's Apple chip read went wrong (known bug, fixed in a newer CarPlay build): click Install again with the newest version of this app, then Reboot head unit");
    }
    if ehci_errors >= 3 || log.contains("lockdown: no answer") {
        return Some("USB errors on the cable: use a short, good data cable straight into the armrest USB port (no hub, no extension). Owners' 1 m cables kept dropping where a 20 cm one did not");
    }
    if let (Some(p), Some(u)) = (last("may draw 1000 mA"), last("the iPhone was unplugged")) {
        if u > p && !log[p..u].contains("airplay") {
            return Some("the iPhone drops right after the car offers 1 A: hold BACK, press OPTION, Settings > Connections > Wired > tick 'Limit supplied power for connected device', plug in again");
        }
    }
    if log.contains("no CarPlay configuration") {
        return Some("the iPhone did not offer CarPlay: iPhone unlocked, Screen Time allows CarPlay, restart the iPhone once");
    }
    if log.contains("Tap Trust on the iPhone") && !log.contains("authentication succeeded") {
        return Some("tap Trust on the iPhone and enter its code (keep it unlocked while connecting)");
    }
    None
}

/// Android Auto's steps (capture-N.log `AA_STEP` lines), the service state (status.txt) and the USB errors -> the fix to try.
/// YouTube comments 2026-12-19: a phone stuck at "version exchange" and a loop back to "phone connected".
fn android_hint(steps: &str, state: &str, ehci_errors: usize) -> Option<&'static str> {
    if state.contains("unsupported_device") {
        return Some("the device on the NBT's USB port did not offer Android Auto: take out USB sticks; the phone must be unlocked when you plug it in and have Android Auto (built in, or from the Play Store)");
    }
    if steps.contains("Protocol refused") {
        return Some("the phone's Android Auto refused the car: update Android Auto and Google Play services on the phone (Play Store), restart the phone, plug in again");
    }
    let last = steps.lines().rev().find_map(|l| l.split_once("AA_STEP ").map(|(_, s)| s.trim())).unwrap_or("");
    if last == "ready" {
        return None;
    }
    if ehci_errors >= 3 {
        return Some("USB errors on the cable: use a short, good data cable straight into the armrest USB port (no hub, no extension)");
    }
    if last.ends_with("version exchange") {
        return Some("the phone never answered Android Auto (stuck at 'version exchange'): unlock the phone and answer every Android Auto question on its screen; in the phone's Android Auto settings turn on 'Add new cars to Android Auto' and remove this car under 'Previously connected cars'; force-stop Android Auto (Settings > Apps > Android Auto) or restart the phone, plug in again; still stuck: another short data cable");
    }
    if last.ends_with("TLS handshake") {
        return Some("the phone stopped at Android Auto's secure handshake: check the date and time in iDrive, update Android Auto and Google Play services on the phone, plug in again");
    }
    if state.contains("replug_required") {
        return Some("the phone stopped answering three times in a row: unplug it, force-stop Android Auto on the phone or restart the phone, plug in again; still the same: another short data cable");
    }
    None
}

/// The iDrive controller fix (upstream issues #93, #203): older NBT software serves its control link (DSYSMOSTServer) as
/// version 4.3, while the CarPlay package opens 4.4, so the controller and the audio source switch never attach. The
/// package's nbt_knob takes NBT_MOST_MINOR from the environment; this one line in the slots' boot.sh sets it to 3.
/// Added only when knob.log shows exactly that (4.4 opened, link detached); removed again by knob-unfix.
const KNOB_FIX: &str = "export NBT_MOST_MINOR=3 # NBT CarPlay: iDrive controller fix for older NBT software";

/// knob.log of this boot: what the controller part opened and whether its link is up (`None`: no log yet)
fn knob_state(log: &str) -> Option<(String, String)> {
    let opened = log.lines().filter(|l| l.contains("[MOST] opening")).last()?.trim().to_string();
    let link = log.lines().filter_map(|l| l.split_once("link=").map(|(_, r)| r.split_whitespace().next().unwrap_or("").to_string())).last()
        .unwrap_or_else(|| if log.contains("link not up") { "detached".into() } else { String::new() });
    Some((opened, link))
}

/// Check's one fix line for a controller that does not reach CarPlay (None: works, or no log yet). A dead controller link
/// also leaves the phone's sound without its source in MEDIA, so the line says that too.
fn knob_hint(log: &str) -> Option<&'static str> {
    if log.contains("DSI open FAILED") {
        return Some("the iDrive controller part could not open the head unit's controller link (so no controller and no sound source in MEDIA): reboot the head unit once; still the same: click Remove, reboot, then Install again");
    }
    if log.contains("REGISTRATION REFUSED") {
        return Some("another add-on already holds the iDrive controller (an older Android Auto / NbtAad install): uninstall it, then reboot the head unit");
    }
    let (opened, link) = knob_state(log)?;
    if link == "up" || link.is_empty() {
        return None;
    }
    Some(if opened.ends_with(" 4.4") {
        "the iDrive controller does not reach CarPlay (older NBT software; this also hides CarPlay's sound in MEDIA): click Fix iDrive controller"
    } else {
        "the iDrive controller still does not reach CarPlay with the older-software setting: reboot the head unit once; still the same: click Remove, reboot, then Install again"
    })
}

/// true = a start file changed (restart needed)
fn knob_fix(nbt: &Nbt, undo: bool) -> R<bool> {
    let mut slots = Vec::new();
    for s in ['a', 'b'] {
        let path = format!("{RT_DIR}/slot-{s}/boot.sh");
        let data = nbt.run(&format!("cat {} 2>/dev/null", q(&path)?), b"", false)?.1;
        if data.starts_with(b"#!") {
            slots.push((s, path, String::from_utf8_lossy(&data).into_owned()));
        }
    }
    if slots.is_empty() {
        return Err("CarPlay is not installed on this head unit (no start file in slot A or B). Click Install first. Nothing was changed.".into());
    }
    let has = |t: &str| t.lines().any(|l| l == KNOB_FIX);
    if undo {
        if !slots.iter().any(|(_, _, t)| has(t)) {
            println!("The iDrive controller fix is not on this head unit: nothing to remove.");
            return Ok(false);
        }
    } else {
        if slots.iter().all(|(_, _, t)| has(t)) {
            println!("The iDrive controller fix is already on. Still not working? Restart the head unit once (Reboot head unit).");
            return Ok(false);
        }
        let log = nbt.read(&format!("tail -400 {} 2>/dev/null", qr(&format!("{NATIVE_DIR}/knob.log"))?))?;
        let Some((opened, link)) = knob_state(&log) else {
            return Err("No iDrive controller log yet: CarPlay has not started since the head unit started. Wait until iDrive has \
                started, plug the phone in, wait 1 minute, then click Fix iDrive controller again. Nothing was changed.".into());
        };
        println!("Controller log: {opened}; link={}", if link.is_empty() { "?" } else { &link });
        if link == "up" {
            println!("The iDrive controller link works on this head unit: this fix is not needed. Nothing was changed.");
            return Ok(false);
        }
        if !opened.ends_with(" 4.4") || link != "detached" {
            return Err("The controller log shows another problem than the one this fix is for. Nothing was changed. \
                Click Check: its To do list says what this head unit needs.".into());
        }
    }
    for (s, path, text) in &slots {
        if undo != has(text) {
            continue; // nothing to add or take away in this slot
        }
        let new: String = if undo {
            text.lines().filter(|l| *l != KNOB_FIX).map(|l| format!("{l}\n")).collect()
        } else {
            let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
            format!("{first}\n{KNOB_FIX}\n{rest}")
        };
        if new == *text {
            continue;
        }
        nbt.put(&Entry { path: path.clone(), mode: "700".into(), data: new.clone().into_bytes() })?;
        if nbt.run(&format!("cat {}", q(path)?), b"", false)?.1 != new.as_bytes() {
            return Err(format!("Read-back mismatch: slot {} start file. Click the button again.", s.to_ascii_uppercase()));
        }
        println!("Slot {}: controller fix {}", s.to_ascii_uppercase(), if undo { "removed" } else { "added" });
    }
    println!("{}", if undo { "Controller fix removed. The head unit restarts now." } else {
        "Controller fix added. The head unit restarts now; then the iDrive controller should work in CarPlay. (After a CarPlay update click Fix iDrive controller again.)" });
    Ok(true)
}

fn check(nbt: &Nbt, on_stick: bool) -> R<()> {
    let warnings = preflight(nbt, false)?;
    // the unlock file of the Open SSH step, still starting with the head unit: it takes BMW's online services down
    let online = sshopen::online_blocked(nbt)?.then_some(if on_stick {
        "My BMW, remote lock or the automatic clock not working? The SSH unlock file blocks BMW's online connection. Click Make SSH permanent (NBT Open SSH page), let the car sleep once, then click Fix at BMW online services"
    } else {
        "My BMW, remote lock or the automatic clock not working? The SSH unlock file blocks BMW's online connection, and SSH no longer needs it: click Fix at BMW online services"
    });
    let (running, selected) = slot_state(nbt)?;
    let rt = |n: &str| q(&format!("{RT_DIR}/{n}"));
    let out = nbt.read(&format!(
        "test -d {} && echo HAS_RT; ls {} 2>/dev/null | sed 's/^/PLUGIN /'; \
         for s in a b; do echo SLOT_$s `cat {}/slot-$s/version 2>/dev/null` `test -f {}/slot-$s/{SLOT_MARK} && echo UNPROVEN` `test -f {}/slot-$s/{SLOT_PROVEN} && echo PROVEN`; done; \
         test -f {} && echo DISABLED; test -s {}/request && echo WAITING; \
         cat {} 2>/dev/null | grep '^version ' | tail -1 | sed 's/^/BOOTED /'; \
         pidin 2>/dev/null | grep -e native_service -e nbt_carplay -e nbt_decoder | sed 's/^/PROC /'; \
         test -f {} && echo CPOFF; \
         L=`ls -t {}/carplay-*.log {}/logs/carplay-*.log 2>/dev/null | sed -n 1p`; test -n \"$L\" && tail -4 \"$L\" | sed 's/^/CPLOG /' && tail -300 \"$L\" | sed 's/^/CPFULL /'; \
         A=`ls -t {NATIVE_DIR}/capture-*.log {RT_DIR}/logs/capture-*.log 2>/dev/null | sed -n 1p`; test -n \"$A\" && grep -e AA_STEP -e 'Protocol refused' \"$A\" | tail -8 | sed 's/^/AASTEP /'; \
         N={NATIVE_DIR}/native.log; test -f $N || N={RT_DIR}/logs/native.log; echo AAPHONE `grep -c 'step: Android phone found' $N 2>/dev/null`; \
         grep '^state=' {NATIVE_DIR}/status.txt 2>/dev/null | sed 's/^/AASTATE /'; echo HUYEAR `date +%Y 2>/dev/null`; \
         echo EHCI `sloginfo 2>/dev/null | grep -c 'Error on Control Transfer'`; \
         echo DIAGKB `du -sk {}/logs {}/logs.prev {}/snapshots {}/freeze-* 2>/dev/null | awk '{{s+=$1}} END {{print s+0}}'`; \
         grep -q 'CarPlay: nbt_carplay' {} 2>/dev/null && echo CPSTART; \
         cat {} 2>/dev/null | sed 's/^/GUARDRAM /'",
        q(RT_DIR)?, q(PLUGIN_DIR)?, q(RT_DIR)?, q(RT_DIR)?, q(RT_DIR)?, rt("disabled")?, q(UPDATE_DIR)?, qr("/fs/ram3/nbt-aa-boot.log")?,
        rt("carplay.off")?, qr(NATIVE_DIR)?, q(RT_DIR)?, q(RT_DIR)?, q(RT_DIR)?, q(RT_DIR)?, q(RT_DIR)?, qr("/fs/ram3/nbt-aa-boot.log")?, qr(GUARD_RAM)?
    ))?;
    let line = |p: &str| out.lines().find_map(|l| l.strip_prefix(p).map(str::trim));
    println!();
    if !out.contains("HAS_RT") {
        println!("CarPlay is not installed: click Install.");
        if let Some(t) = online {
            println!("\nNotes:\n  - {t}");
        }
        return Ok(());
    }
    let mut todo = Vec::new();
    for s in ['a', 'b'] {
        let info = line(&format!("SLOT_{s}")).unwrap_or("");
        let mark = if Some(s) == running { "  <- running" } else if s == selected { "  <- starts next boot" } else { "" };
        println!("Slot {}: {}{mark}", s.to_ascii_uppercase(), if info.is_empty() { "empty" } else { info });
        if info.contains("UNPROVEN") && s == selected && Some(s) != running {
            todo.push(format!("slot {} is new or its first start failed: reboot, keep ignition on 2 minutes", s.to_ascii_uppercase()));
        }
    }
    let plugin: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("PLUGIN ")).collect();
    println!("Loader: {}", if plugin.is_empty() { "MISSING".to_string() } else { plugin.join(", ") });
    if plugin.is_empty() {
        todo.push("loader missing: run install again".into());
    }
    let wireless = wireless::built_in(nbt, running.unwrap_or(selected))?;
    if let Some(w) = &wireless {
        println!("Phones ticked for the cable: {}", w.usb);
        println!("Wireless CarPlay / Android Auto: {}", w.line());
        todo.extend(w.todo().map(String::from));
    }
    if let Some(v) = wireless::old_addon(nbt)? {
        println!("Old wireless add-on (nbt-wireless): {v}");
        todo.push("the old wireless add-on is still on the head unit: click Install at CarPlay + Android Auto, the new version has wireless built in and takes the old one off".into());
    }
    let procs: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("PROC ")).collect();
    println!("Service running: {}", if procs.is_empty() { "no" } else { "yes" });
    // the iDrive controller part of this boot (knob.log in RAM): dead on older NBT software, which the fix button mends
    let klog = nbt.read(&format!("tail -400 {} 2>/dev/null", qr(&format!("{NATIVE_DIR}/knob.log"))?))?;
    if let Some((_, link)) = knob_state(&klog) {
        println!("iDrive controller in CarPlay: {}", if link == "up" { "works" } else { "not connected" });
    }
    if let Some(h) = knob_hint(&klog) {
        todo.push(h.into());
    }
    if line("GUARDRAM ") == Some("blocked") {
        todo.push("the restart guard started the head unit WITHOUT CarPlay this time (3 quick restarts with the phone in): unplug the phone, click Reboot head unit, plug the phone in once iDrive has started".into());
    }
    // "Service running: no" and then "All good" sent the owner looking at the phone and the cable
    if running.is_some() && procs.is_empty() && line("GUARDRAM ") != Some("blocked") && !out.contains("DISABLED") {
        todo.push("the CarPlay service is not running: wait 2 minutes after iDrive has started, then click Check again. Still not: click Reboot head unit once; still the same after that: click Install again".into());
    }
    if out.contains("DISABLED") {
        todo.push("the project is switched off (file 'disabled'): run install to switch it on".into());
    }
    if let Some(kb) = line("DIAGKB ").and_then(|k| k.parse::<u64>().ok()) {
        println!("Logs on the head unit: {} MB (kept under ~20 MB, old ones deleted by themselves)", kb / 1024);
    }
    if out.lines().any(|l| l.trim() == "WAITING") {
        todo.push("an install or uninstall of the authors' own installer waits for the next start: reboot the head unit once".into());
    }
    match (running, line("BOOTED ")) {
        (None, _) => todo.push("no slot started this boot: click Reboot head unit once (ignition off and on is not enough). Still this after a reboot? iDrive does not load CarPlay: code HU_NBT REMOTE_HMI = aktiv (E-Sys MAX or any coding tool; save the old coding first), reboot; TERMINAL_UI = aktiv too if your NBT has it, but never force it; still nothing: add 6NR to the FA and code HU_NBT again".into()),
        (Some(r), Some(b)) => {
            let installed = line(&format!("SLOT_{r}")).unwrap_or("").split_whitespace().next().unwrap_or("");
            if r != selected || (!installed.is_empty() && !b.contains(installed)) {
                todo.push("a newer install is waiting: reboot the head unit".into());
            }
        }
        _ => {}
    }
    // iPhone: does nbt_carplay ever see it? (its session log appears only once an Apple device is on the NBT's USB)
    let cplog: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("CPLOG ")).collect();
    // Android phone: native.log counts its plug-ins, the newest capture-N.log has the session's steps
    let aa_steps: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("AASTEP ")).collect();
    let android = !aa_steps.is_empty() || line("AAPHONE ").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0) > 0;
    let ehci: usize = line("EHCI ").and_then(|n| n.parse().ok()).unwrap_or(0);
    if out.contains("CPOFF") {
        todo.push(format!("CarPlay is switched off (file {RT_DIR}/carplay.off): uninstall + install, or delete that file"));
    } else if !procs.is_empty() && !out.contains("CPSTART") {
        todo.push("CarPlay did not start this boot: reboot the head unit once (after an install it starts from the next boot)".into());
    } else if cplog.is_empty() {
        // an Android phone on USB instead: the iPhone lines would send its owner the wrong way
        if !android && wireless.as_ref().is_none_or(|w| w.usb > 0) {
            println!("iPhone: never seen on the cable since the last start");
            if !procs.is_empty() {
                todo.push("iPhone not seen on the cable. HU Tool USB stick still in? It takes the NBT's only USB port: click Make SSH permanent first (NBT Open SSH page), then stick out (CarPlay runs without it), iPhone in. NBT's own USB port (armrest, not the 12 V socket adapter), a data cable, no hub; iPhone unlocked; Settings > Screen Time > Content & Privacy > Allowed Apps: CarPlay on".into());
            }
        }
    } else {
        println!("iPhone, last CarPlay try:");
        cplog.iter().for_each(|l| println!("  {l}"));
        let full: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("CPFULL ")).collect();
        if let Some(h) = iphone_hint(&full.join("\n"), ehci) {
            todo.push(h.to_string());
        }
    }
    if android {
        println!("Android phone, last Android Auto try:");
        if aa_steps.is_empty() {
            println!("  plugged in, Android Auto did not start");
        }
        aa_steps.iter().skip(aa_steps.len().saturating_sub(4)).for_each(|l| println!("  {}", l.trim_start_matches("AA_STEP ")));
        if let Some(h) = android_hint(&aa_steps.join("\n"), line("AASTATE ").unwrap_or(""), ehci) {
            todo.push(h.into());
        }
    }
    // upstream (2 reports): with the head unit's clock at 1 January 2000 Android Auto breaks off its session
    if let Some(y) = line("HUYEAR ").and_then(|y| y.parse::<u32>().ok()).filter(|y| *y < 2020) {
        todo.push(format!("the head unit's clock is at {y}: Android Auto breaks off with a wrong date. Set the date and time in iDrive (Settings > Time / Date), then plug the phone in again"));
    }
    if let Some(t) = online {
        todo.push(t.into());
    }
    if !warnings.is_empty() {
        println!("\nNotes:");
        warnings.iter().for_each(|w| println!("  - {w}"));
    }
    if todo.is_empty() {
        println!("\nAll good. Plug the phone into the NBT's own USB port; hold BACK to open CarPlay / Android Auto.");
        println!("There is no CarPlay row in iDrive's menus on purpose: hold BACK on any screen. In MEDIA most cars show no row of its own: the sound switches to the phone by itself when it plays.");
    } else {
        println!("\nTo do:");
        todo.iter().for_each(|t| println!("  - {t}"));
    }
    Ok(())
}

/// Logs ZIP for bug hunting (same set as upstream's "Save diagnostic logs").
fn save_logs(nbt: &Nbt, target: &PathBuf) -> R<()> {
    let mut sources = Vec::new();
    for dir in [format!("{RT_DIR}/logs"), format!("{RT_DIR}/logs.prev"), format!("{RT_DIR}/snapshots")] {
        sources.extend(nbt.listing(&dir)?.into_iter().map(|n| format!("{dir}/{n}")));
    }
    for p in ["/fs/ram3/nbt-aa-plugin.log", "/fs/ram3/nbt-aa-boot.log", "/fs/ram3/nbt-aa-state", "/fs/ram3/nbt-cluster.log",
              "/fs/ram3/nbt-aa-native/native.log", "/fs/ram3/nbt-aa-native/switch.log", "/fs/ram3/nbt-aa-native/reset.log",
              "/fs/ram3/nbt-aa-native/status.txt", SLOT_INFO, "/fs/ram3/nbt-reboot.log", GUARD_RAM] {
        sources.push(p.to_string());
    }
    for n in ["slot", "slot-a/version", "slot-b/version", "vid.dpi", "boot.guard", "boot.guard.log"] {
        sources.push(format!("{RT_DIR}/{n}"));
    }
    let native = nbt.listing(NATIVE_DIR)?;
    for kind in ["carplay", "nbt_decoder", "capture"] {
        let mut found: Vec<(u64, &String)> = native.iter().filter_map(|n| {
            n.strip_prefix(&format!("{kind}-"))?.strip_suffix(".log")?.parse().ok().map(|k| (k, n))
        }).collect();
        found.sort();
        sources.extend(found.iter().rev().take(2).map(|(_, n)| format!("{NATIVE_DIR}/{n}")));
    }
    let file = std::fs::File::create(target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> R<()> {
        zip.start_file(name, opt).map_err(|e| e.to_string())?;
        zip.write_all(&crate::privacy::scrub(data)).map_err(|e| e.to_string())
    };
    let mut count = 0;
    for p in &sources {
        let (code, data) = nbt.run(&format!("cat {}", qr(p)?), b"", false)?;
        if code == 0 {
            add(p.trim_start_matches('/'), &data)?;
            count += 1;
        }
    }
    let tail = nbt.run(&format!("tail -4000 {}", qr(&format!("{NATIVE_DIR}/knob.log"))?), b"", false)?;
    if tail.0 == 0 && !tail.1.is_empty() {
        add("fs/ram3/nbt-aa-native/knob.log", &tail.1)?;
    }
    for (name, data) in wireless::logs(nbt)? {
        add(&name, &data)?;
        count += 1;
    }
    let overview = nbt.run(&format!(
        "uname -a; date; ls -l {} {}/slot-a {}/slot-b {}; pidin 2>&1 | grep -e native_service -e nbt_ -e NmeCmdLine; echo; echo USB:; usb -v 2>&1 | sed -n 1,300p; ls -l /dev/usb* /dev/io-usb* 2>&1; echo; echo UNLOCK:; ls -l /var/opt/sys/libsrm* /var/opt/sys/srm.cfg 2>&1",
        q(RT_DIR)?, q(RT_DIR)?, q(RT_DIR)?, q(PLUGIN_DIR)?), b"", false)?.1;
    add("overview.txt", &overview)?;
    add("slog.txt", &nbt.run("sloginfo 2>/dev/null | tail -3000", b"", false)?.1)?;
    // this laptop's side: the window's earlier jobs (their errors, the SSH key, package checks), the last 300 KB
    if let Some(h) = std::env::current_exe().ok().and_then(|e| std::fs::read(e.with_file_name("nbt-aa-history.txt")).ok()) {
        add("laptop-history.txt", &h[h.len().saturating_sub(300_000)..])?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    println!("{count} log files saved: {}", target.display());
    println!("{}", crate::PRIVACY_NOTE);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// reboot: nbt_reset on the unit, else UDS 11 01 for ECU 0x63 through the car's gateway (HSFZ, port 6801)

fn ssh_reboot(nbt: &Nbt) -> R<bool> {
    let cmd = format!(
        "R='{RT_DIR}'; S='{SLOT_LINK}'; test -x $S/nbt_reset || S=$R/slot-`sed 1q $R/slot 2>/dev/null`; \
         test -x $S/nbt_reset || S=$R; test -x $S/nbt_reset || exit 127; \
         LD_LIBRARY_PATH=/opt/sys/lib:/lib:/usr/lib $S/nbt_reset"
    );
    match nbt.run_t(&cmd, b"", false, 60) {
        Ok((127, _)) => Ok(false),
        Ok((0, _)) => Ok(true),
        Err(e) if e.starts_with(LINK) => {
            // the link drops as the unit goes down (or nbt_reset hung)
            println!("If the screen did not restart within a minute: hold the NBT's power button about 30 s.");
            println!("{NO_REACTION}");
            Ok(true)
        }
        Ok((c, out)) => Err(format!("nbt_reset failed ({c}): {}", String::from_utf8_lossy(&out).trim())),
        Err(e) => Err(e),
    }
}

fn enet_source(host: &str) -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect((host, 9)).ok()?;
    let ip = s.local_addr().ok()?.ip();
    matches!(ip, IpAddr::V4(v) if v.octets()[..2] == [169, 254]).then_some(ip)
}

fn discover_gateway(source: Option<IpAddr>) -> Option<IpAddr> {
    let s = UdpSocket::bind(SocketAddr::new(source.unwrap_or([0, 0, 0, 0].into()), 0)).ok()?;
    s.set_broadcast(true).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    s.send_to(&[0, 0, 0, 0, 0, 0x11], "169.254.255.255:6811").ok()?;
    let mut buf = [0u8; 512];
    s.recv_from(&mut buf).ok().map(|(_, a)| a.ip())
}

/// 6801 on a car; test builds may move it (NBT_TEST_GATEWAY_PORT) so the fake never meets a Fake Car on 6801
fn gateway_port() -> u16 {
    test_hook("NBT_TEST_GATEWAY_PORT").and_then(|p| p.parse().ok()).unwrap_or(6801)
}

fn hsfz_frame(ctrl: u16, payload: &[u8]) -> Vec<u8> {
    let mut f = (payload.len() as u32).to_be_bytes().to_vec();
    f.extend(ctrl.to_be_bytes());
    f.extend(payload);
    f
}

/// the car's gateway (HSFZ, port 6801): --gateway, else the one that answered on this laptop's ENET address
pub(crate) fn find_gateway(host: Option<&str>, gateway: Option<&str>) -> R<IpAddr> {
    let source = host.and_then(enet_source);
    match gateway {
        Some(g) => g.parse().map_err(|_| format!("bad gateway address {g}")),
        None => {
            println!("Looking for the car's gateway on ENET ...");
            let cars = car_networks();
            cars.iter().find(|(l, _)| source == Some(IpAddr::V4(*l))).or(cars.first()).map(|(_, g)| IpAddr::V4(*g))
                .or_else(|| discover_gateway(source))
                .ok_or_else(|| "No gateway answered: ENET cable and ignition? Or hold the power button ~30 s.".to_string())
        }
    }
}

/// one UDS read through the gateway (HSFZ, tester F4): the ECU's answer, positive or 7F (never a write)
pub(crate) fn gateway_read(gw: IpAddr, ecu: u8, uds: &[u8]) -> R<Vec<u8>> {
    let addr = SocketAddr::new(gw, 6801);
    let mut sock = tcp_connect(&addr, Duration::from_secs(5)).map_err(|e| format!("cannot reach the gateway {gw}: {e}"))?;
    let mut payload = vec![0xF4, ecu];
    payload.extend(uds);
    sock.write_all(&hsfz_frame(0x0001, &payload)).map_err(|e| e.to_string())?;
    let mut deadline = Instant::now() + Duration::from_secs(6);
    let read = |sock: &mut TcpStream, n: usize, deadline: Instant| -> R<Vec<u8>> {
        let mut buf = vec![0u8; n];
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        sock.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
        sock.read_exact(&mut buf).map_err(|_| "no answer from the head unit through the gateway".to_string())?;
        Ok(buf)
    };
    loop {
        let hdr = read(&mut sock, 6, deadline)?;
        let len = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
        let ctrl = u16::from_be_bytes([hdr[4], hdr[5]]);
        if len > 65536 {
            return Err(format!("invalid HSFZ frame length ({len})"));
        }
        let body = read(&mut sock, len, deadline)?;
        match ctrl {
            0x0012 => {
                let _ = sock.write_all(&hsfz_frame(0x0013, &[0xF4])); // alive check
            }
            0x0001 if body.len() >= 3 && body[0] == ecu => {
                let r = body[2..].to_vec();
                if r.len() >= 3 && r[0] == 0x7F && r[2] == 0x78 {
                    deadline = Instant::now() + Duration::from_secs(6); // still working
                    continue;
                }
                return Ok(r);
            }
            _ => {} // 0x0002: the gateway's ack of the request
        }
    }
}

pub(crate) fn gateway_reboot(host: &str, gateway: Option<&str>) -> R<()> {
    if link_code().is_some() {
        return Err("Remote reboot stopped. The car link cannot forward a gateway restart.".into());
    }
    let gw = find_gateway(Some(host), gateway)?;
    println!("Reboot through the gateway {gw}");
    let addr = SocketAddr::new(gw, gateway_port());
    let mut sock = tcp_connect(&addr, Duration::from_secs(5)).map_err(|e| format!("cannot reach the gateway {gw}: {e}"))?;
    let request = hsfz_frame(0x0001, &[0xF4, 0x63, 0x11, 0x01]);
    sock.write_all(&request).map_err(|e| e.to_string())?;
    let (mut deadline, mut retries) = (Instant::now() + Duration::from_secs(5), 0);
    let read_exact = |sock: &mut TcpStream, n: usize, deadline: Instant| -> R<Vec<u8>> {
        let mut buf = vec![0u8; n];
        let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        sock.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
        sock.read_exact(&mut buf).map_err(|_| "no answer from the gateway".to_string())?;
        Ok(buf)
    };
    loop {
        if Instant::now() > deadline {
            return Err("no answer from the gateway".into());
        }
        let hdr = read_exact(&mut sock, 6, deadline)?;
        let len = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
        let ctrl = u16::from_be_bytes([hdr[4], hdr[5]]);
        if len > 4096 {
            return Err(format!("invalid HSFZ frame length ({len})"));
        }
        let body = read_exact(&mut sock, len, deadline)?;
        match ctrl {
            0x0002 => continue, // ack of our request
            0x0012 => {
                let _ = sock.write_all(&hsfz_frame(0x0013, &[0xF4])); // alive check
                continue;
            }
            0x0001 if body.len() >= 4 => {}
            _ => continue,
        }
        let uds = &body[2..];
        if uds[..2] == [0x51, 0x01] {
            println!("The head unit accepted the reset, it is rebooting now.");
            return Ok(());
        }
        if uds.len() >= 3 && uds[0] == 0x7F && uds[1] == 0x11 {
            match uds[2] {
                0x78 => deadline = Instant::now() + Duration::from_secs(5),
                0x21 if retries < 3 => {
                    retries += 1;
                    std::thread::sleep(Duration::from_millis(250));
                    sock.write_all(&request).map_err(|e| e.to_string())?;
                    deadline = Instant::now() + Duration::from_secs(5);
                }
                c => return Err(format!("the head unit refused the reset (7F 11 {c:02X})")),
            }
            continue;
        }
        return Err(format!("unexpected answer from the gateway: {uds:02X?}"));
    }
}

// ---------------------------------------------------------------------------------------------------------------

pub(crate) fn ask(prompt: &str) -> String {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
    s.trim().to_string()
}

pub(crate) struct Opts {
    host_key: String,
    pub(crate) port_given: bool,
    pub(crate) host_given: bool,
    pub(crate) exe_dir: PathBuf,
    pub(crate) action: String,
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) user: String,
    pub(crate) password: Option<String>,
    pub(crate) slot: Option<char>,
    pub(crate) force: bool,
    pub(crate) payload: PathBuf,
    pub(crate) gateway: Option<String>,
    pub(crate) yes: bool,
    pub(crate) wifi: Option<String>,
    pub(crate) carplay: bool, // EntryNav2: Apple CarPlay instead of Android Auto
    pub(crate) android_auto: bool, // NBT EVO: Android Auto (NBT-AAD) instead of CarPlay Advanced Settings
    pub(crate) file: Option<PathBuf>, // ssh-stick: the user's own unlock file
    pub(crate) drive: Option<String>, // ssh-stick: which USB stick
    pub(crate) format: bool, // ssh-stick / cic-stick: format the stick FAT32 first (erases it)
    pub(crate) cert: Option<PathBuf>, // cic-stick: the user's own Android Auto head-unit certificate (PEM)
    pub(crate) cert_key: Option<PathBuf>, // cic-stick: its private key (PEM)
    pub(crate) rhd: bool, // cic-stick --carplay: a right-hand-drive car (CPLSET/drive.txt = 1)
    pub(crate) newest: bool, // cic-stick, Android Auto: the project's newest release instead of the one before
    pub(crate) for_unit: Option<String>, // install / uninstall from the Apps list: nbt, evo or entrynav2 only
    pub(crate) app: Option<String>, // install / uninstall of one more app (extras.rs): hudplus, boostdeck, shiftdeck, engine-codes
}

fn parse(args: Vec<String>, exe_dir: PathBuf) -> R<Opts> {
    let mut o = Opts {
        host_key: std::env::var("NBT_HOST_KEY").unwrap_or_default(),
        port_given: false, host_given: false, exe_dir: exe_dir.clone(), action: "install".into(), host: DEFAULT_HOST.into(),
        port: 22, user: "root".into(), password: std::env::var("NBT_PASSWORD").ok(), slot: None, force: false,
        payload: exe_dir.join("payload"), gateway: None, yes: false, wifi: None, carplay: false, android_auto: false, file: None, drive: None, format: false, cert: None, cert_key: None, rhd: false, newest: false, for_unit: None, app: None,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "install" | "uninstall" | "reboot" | "check" | "logs" | "radxa-make" | "radxa-sd" | "radxa-setup" | "radxa-check" | "stick-normal" | "off-stick" | "ssh-stick" | "ssh-open" | "prefetch" | "cic-stick" | "cic-update" | "cic-remove" | "cic-result" | "online-fix" | "online-undo" | "knob-fix" | "knob-unfix" | "id6-installer" | "mynbt-apps" | "mgu-first-install" | "mgu-uninstall" | "mgu-status" | "mgu-ssh" | "evo-ssh" | "bav-ssh" | "wireless-remove" => o.action = a,
            "--file" => o.file = Some(PathBuf::from(val("--file")?)),
            "--drive" => o.drive = Some(val("--drive")?),
            "--format" => o.format = true,
            "--cert" => o.cert = Some(PathBuf::from(val("--cert")?)),
            "--key" => o.cert_key = Some(PathBuf::from(val("--key")?)),
            "--rhd" => o.rhd = true,
            "--app" => o.app = Some(match val("--app")?.to_lowercase().as_str() {
                a @ ("hudplus" | "boostdeck" | "shiftdeck" | "engine-codes") => a.to_string(),
                _ => return Err("--app must be hudplus, boostdeck, shiftdeck or engine-codes".into()),
            }),
            "--for" => o.for_unit = Some(match val("--for")?.to_lowercase().as_str() {
                u @ ("nbt" | "evo" | "entrynav2") => u.to_string(),
                _ => return Err("--for must be nbt, evo or entrynav2".into()),
            }),
            "--wifi" => o.wifi = Some(val("--wifi")?),
            "--host" => {
                o.host = val("--host")?;
                o.host_given = true;
            }
            "--port" => {
                o.port = val("--port")?.parse().map_err(|_| "--port must be a number")?;
                o.port_given = true;
            }
            "--user" => o.user = val("--user")?,
            "--host-key" => o.host_key = val("--host-key")?,
            "--password" => o.password = Some(val("--password")?),
            "--slot" => o.slot = Some(match val("--slot")?.to_lowercase().as_str() { "a" => 'a', "b" => 'b', _ => return Err("--slot must be a or b".into()) }),
            "--payload" => o.payload = PathBuf::from(val("--payload")?),
            "--gateway" => o.gateway = Some(val("--gateway")?),
            "--force" => o.force = true,
            "--carplay" => o.carplay = true,
            "--newest" => o.newest = true,
            "--android-auto" => o.android_auto = true,
            "--yes" | "-y" => o.yes = true,
            _ => return Err(format!("unknown option {a}")),
        }
    }
    Ok(o)
}

// ---------------------------------------------------------------------------------------------------------------
// finding things by themselves: the head unit on the cable, the release download, the password

/// true when an SSH server greets us there
fn ssh_answers(host: &str, port: u16) -> bool {
    hello(host, port).as_ref() == Some(b"SSH-")
}

/// the first 4 bytes the address sends: "SSH-" from a head unit, "NBTL" when a car link refused the code
fn hello(host: &str, port: u16) -> Option<[u8; 4]> {
    hello_code(host, port, link_code().as_deref())
}

pub(crate) fn hello_code(host: &str, port: u16, code: Option<&str>) -> Option<[u8; 4]> {
    let addr = (host, port).to_socket_addrs().ok()?.next()?;
    let ms = if code.is_some() { 8000 } else { 1500 }; // over the internet
    let mut s = open_tcp_code(&addr, Duration::from_millis(ms), code).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(if code.is_some() { 15 } else { 4 })));
    let mut buf = [0u8; 4];
    s.read_exact(&mut buf).ok().map(|_| buf)
}

/// A Windows program by its full path (never a same-named exe next to this one), with no console window:
/// this exe is windows_subsystem, so every console child would flash its own window.
/// On macOS: maps Windows program names to their macOS equivalents.
pub(crate) fn system_cmd(rel: &str) -> std::process::Command {
    #[cfg(windows)]
    {
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let mut c = std::process::Command::new(PathBuf::from(windir).join(rel));
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        return c;
    }
    #[cfg(not(windows))]
    {
        // Windows callers pass paths like "System32\notepad.exe"; backslash is not a separator on Unix
        let basename = rel.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(rel);
        let name = basename.strip_suffix(".exe").or(basename.strip_suffix(".EXE")).unwrap_or(basename).to_lowercase();
        let program = match name.as_ref() {
            "explorer" => "open",
            "notepad" => "open",
            "arp" => "arp",
            "curl" => "curl",
            "cmd" => "echo", // `cmd /c ver` has no macOS equivalent; connection_report handles this
            _ => rel,
        };
        std::process::Command::new(program)
    }
}

/// where a head unit may answer: the NBT's usual address, the EntryNav2's, then every link-local neighbour
pub(crate) fn car_hosts() -> Vec<String> {
    let mut v = vec![DEFAULT_HOST.to_string()];
    // tests list their own addresses only (NBT_SCAN_HOSTS)
    if std::env::var("NBT_SCAN_HOSTS").is_err() {
        v.push(EN_HOST.to_string());
    }
    for h in neighbours() {
        if !v.contains(&h) {
            v.push(h);
        }
    }
    v
}

/// What one address does on a port: the SSH greeting, a refusal (a device is there, that port closed) or nothing.
fn port_state(host: &str, port: u16) -> &'static str {
    let Some(addr) = (host, port).to_socket_addrs().ok().and_then(|mut a| a.next()) else { return "bad address" };
    // Windows tries a refused connect again twice: "refused" comes after ~2.1 s, so 1.5 s called a closed SSH port "no answer"
    match tcp_connect(&addr, Duration::from_millis(3000)) {
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => "refused (a device is there, this port is closed)",
        Err(_) => "no answer",
        Ok(mut s) => {
            let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
            let mut b = [0u8; 4];
            match s.read_exact(&mut b) {
                Ok(()) if &b == b"SSH-" => "SSH open",
                _ => "open, but not SSH",
            }
        }
    }
}

/// an arp -a block header ("Interface: 169.254.3.4 --- 0x5"; the word changes with the language, " --- 0x" does
/// not): the laptop's address of that block (Windows format only)
fn arp_header(l: &str) -> Option<Ipv4Addr> {
    l.contains(" --- 0x").then(|| l.split_whitespace().find_map(|w| w.parse().ok()))?
}

/// a block of the cable: link-local, or a laptop address where a BMW gateway answered the vehicle discovery
fn car_block(ip: Ipv4Addr, car_ifs: &[Ipv4Addr]) -> bool {
    ip.octets()[..2] == [169, 254] || car_ifs.contains(&ip)
}

/// parse an IP from macOS arp -a format: "? (169.254.1.2) at a0:b1:c2:d3:e4:f5 on en0 ..."
fn arp_macos_ip(l: &str) -> Option<Ipv4Addr> {
    let start = l.find('(')? + 1;
    let end = l[start..].find(')')? + start;
    l[start..end].parse().ok()
}

/// the cable's blocks of arp -a: the laptop's ENET address and what answered on the cable (no other network)
fn enet_arp(text: &str, car_ifs: &[Ipv4Addr]) -> String {
    let mut out = String::new();
    if cfg!(windows) {
        let mut on = false;
        for l in text.lines() {
            let t = l.trim();
            if t.contains(" --- 0x") {
                on = arp_header(t).is_some_and(|ip| car_block(ip, car_ifs));
            }
            if on && !t.is_empty() {
                out.push_str(t);
                out.push('\n');
            }
        }
    } else {
        // macOS: "? (IP) at MAC on iface" — no block headers, each line stands alone.
        // Include lines whose IP is link-local or shares a /24 with a car interface.
        for l in text.lines() {
            if let Some(ip) = arp_macos_ip(l) {
                let o = ip.octets();
                let on_car = o[..2] == [169, 254] || car_ifs.iter().any(|c| c.octets()[..3] == o[..3]);
                if on_car {
                    out.push_str(l.trim());
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// the devices of the cable's blocks (arp -a): no broadcast or multicast, not the laptop itself
fn arp_neighbours(text: &str, car_ifs: &[Ipv4Addr]) -> Vec<String> {
    let mut v = Vec::new();
    if cfg!(windows) {
        let mut on = false;
        for l in text.lines().map(str::trim) {
            if let Some(ip) = arp_header(l) {
                on = car_block(ip, car_ifs);
                continue;
            }
            let Some(ip) = l.split_whitespace().next().and_then(|w| w.parse::<Ipv4Addr>().ok()) else { continue };
            let o = ip.octets();
            let broadcast = if o[..2] == [169, 254] { o[2..] == [255, 255] } else { o[3] == 255 };
            if on && !ip.is_multicast() && !ip.is_broadcast() && !broadcast && !v.contains(&ip.to_string()) {
                v.push(ip.to_string());
            }
        }
    } else {
        // macOS: "? (IP) at MAC on iface" — flat list, no Interface headers.
        // An entry is on a car network when it is link-local, or shares a /24 with a car interface.
        let on_car_net = |ip: Ipv4Addr| -> bool {
            let o = ip.octets();
            o[..2] == [169, 254] || car_ifs.iter().any(|c| c.octets()[..3] == o[..3])
        };
        for l in text.lines() {
            let Some(ip) = arp_macos_ip(l) else { continue };
            if l.contains("(incomplete)") { continue; }
            let o = ip.octets();
            let broadcast = if o[..2] == [169, 254] { o[2..] == [255, 255] } else { o[3] == 255 };
            if !ip.is_multicast() && !ip.is_broadcast() && !broadcast
                && on_car_net(ip)
                && !v.contains(&ip.to_string())
            {
                v.push(ip.to_string());
            }
        }
    }
    v
}

fn arp_text() -> String {
    #[cfg(windows)]
    { system_cmd(r"System32\arp.exe").arg("-a").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
    #[cfg(not(windows))]
    { std::process::Command::new("arp").arg("-a").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
}

/// the laptop's IPv4 addresses from ipconfig / ifconfig; no loopback
fn local_ipv4s(text: &str) -> Vec<Ipv4Addr> {
    let mut v: Vec<Ipv4Addr> = if cfg!(windows) {
        // Windows ipconfig: every language writes "IPv4" on that line
        text.lines().filter(|l| l.contains("IPv4"))
            .filter_map(|l| l.rsplit(':').next()?.split(|c: char| !(c.is_ascii_digit() || c == '.')).find_map(|w| w.parse().ok()))
            .filter(|ip: &Ipv4Addr| !ip.is_loopback() && !ip.is_unspecified())
            .collect()
    } else {
        // macOS/Unix ifconfig: "inet 169.254.12.34 netmask ..."
        text.lines()
            .filter_map(|l| {
                let l = l.trim();
                if !l.starts_with("inet ") || l.starts_with("inet6 ") { return None; }
                l.split_whitespace().nth(1)?.parse::<Ipv4Addr>().ok()
            })
            .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
            .collect()
    };
    v.dedup();
    v
}

/// a BMW gateway's answer to the vehicle discovery ("DIAGADR10BMWMAC...BMWVIN...")
fn bmw_answer(b: &[u8]) -> bool {
    b.len() > 6 && b.windows(3).any(|w| w == b"BMW")
}

/// Who answers BMW's vehicle discovery (UDP 6811 broadcast, the one E-Sys sends) from each laptop address:
/// (laptop address, gateway). So a car is found on any address range (a Wi-Fi ENET adapter, a router), and only a
/// network where a BMW gateway answered is ever looked at. A program on this laptop answering is not a car.
fn discover(locals: &[Ipv4Addr], wait: Duration) -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let socks: Vec<(Ipv4Addr, UdpSocket)> = locals.iter().filter_map(|&ip| {
        let s = UdpSocket::bind((ip, 0)).ok()?;
        s.set_broadcast(true).ok()?;
        s.set_nonblocking(true).ok()?;
        let ask = [0, 0, 0, 0, 0, 0x11];
        let _ = s.send_to(&ask, "255.255.255.255:6811");
        if ip.octets()[..2] == [169, 254] {
            let _ = s.send_to(&ask, "169.254.255.255:6811");
        }
        Some((ip, s))
    }).collect();
    let (mut found, mut buf, end) = (Vec::new(), [0u8; 512], Instant::now() + wait);
    while !socks.is_empty() && Instant::now() < end {
        for (ip, s) in &socks {
            while let Ok((n, from)) = s.recv_from(&mut buf) {
                if let IpAddr::V4(g) = from.ip() {
                    if bmw_answer(&buf[..n]) && !locals.contains(&g) && !found.contains(&(*ip, g)) {
                        found.push((*ip, g));
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    found
}

/// the cars on the laptop's networks, asked at most every 20 s (the window looks every few seconds); none in tests
pub(crate) fn car_networks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    static LAST: std::sync::Mutex<Option<(Instant, Vec<(Ipv4Addr, Ipv4Addr)>)>> = std::sync::Mutex::new(None);
    if std::env::var("NBT_SCAN_HOSTS").is_ok() {
        return Vec::new();
    }
    if let Some((t, v)) = LAST.lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(20) {
            return v.clone();
        }
    }
    let text = {
        #[cfg(windows)]
        { system_cmd(r"System32\ipconfig.exe").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
        #[cfg(not(windows))]
        { std::process::Command::new("ifconfig").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() }
    };
    let found = discover(&local_ipv4s(&text), Duration::from_millis(1500));
    *LAST.lock().unwrap() = Some((Instant::now(), found.clone()));
    found
}

/// Save logs when no head unit could be read: a text file of the cable, every address it tried with ports 22 and 31,
/// and what that means. No user, PC or other network names in it.
fn connection_report(o: &Opts, error: &str) -> R<()> {
    let (r, _, todo) = diagnose_connection(o, error);
    let name = format!("nbt-connection-report-{}.txt", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let path = std::env::current_dir().unwrap_or_default().join(&name);
    std::fs::write(&path, &r).map_err(|e| format!("cannot save {}: {e}", path.display()))?;
    println!("No head unit to read, so this is a report of the connection:\n\n{r}\nSaved: {}", path.display());
    say_todo(&todo);
    Ok(())
}

static TODO_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// the last lines of Save logs when a Check could read nothing more: what is wrong and what to do (the window shows it)
pub(crate) fn say_todo(text: &str) {
    TODO_SAID.store(true, std::sync::atomic::Ordering::Relaxed);
    println!("\nTo do:\n  - {}", text.split_whitespace().collect::<Vec<_>>().join(" "));
}

/// Save logs also says what is wrong: the same reading Check does, on the head unit just read
fn check_after_logs(mut o: Opts) {
    if TODO_SAID.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    println!("\nThe logs are saved. What is wrong, and what to do (a Check, reads only):");
    o.action = "check".into();
    if let Err(e) = run(&o) {
        say_todo(&format!("{e} {}", explain(&e).1));
    }
}

/// What is wrong with the connection, found out here: (the report, the error code, what it means and what to do)
fn diagnose_connection(o: &Opts, error: &str) -> (String, u16, String) {
    let arp = arp_text();
    let cars = car_networks();
    let car_ifs: Vec<Ipv4Addr> = cars.iter().map(|c| c.0).collect();
    let gateways: Vec<String> = cars.iter().map(|c| c.1.to_string()).collect();
    let ver = {
        #[cfg(windows)]
        { system_cmd(r"System32\cmd.exe").args(["/c", "ver"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }
        #[cfg(not(windows))]
        { std::process::Command::new("sw_vers").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }
    };
    let mut hosts = vec![o.host.clone()];
    hosts.extend(car_hosts().into_iter().filter(|h| h != &o.host));
    let os_label = if cfg!(windows) { "Windows" } else { "macOS" };
    let mut r = format!("NBT CarPlay {} connection report\n{os_label}: {ver}\nError: {error}\n\nBMW gateways (vehicle discovery):\n", env!("CARGO_PKG_VERSION"));
    if cars.is_empty() {
        r.push_str("  none answered\n");
    }
    for (l, g) in &cars {
        r.push_str(&format!("  {g} (laptop address {l})\n"));
    }
    r.push_str("\nENET (arp -a, the cable only):\n");
    let cable = enet_arp(&arp, &car_ifs);
    r.push_str(if cable.is_empty() { "  the laptop has no 169.254 address and no car answered: no ENET connection\n" } else { &cable });
    r.push_str("\nAddresses tried:\n");
    let mut seen = Vec::new();
    let mut ports = vec![22u16, 31];
    if o.port_given && !ports.contains(&o.port) {
        ports.insert(0, o.port);
    }
    // all at once: a dead address takes 3 s
    std::thread::scope(|s| {
        let asked: Vec<_> = hosts.iter().flat_map(|h| ports.iter().map(move |&p| (h, p))).map(|(h, p)| (h, p, s.spawn(move || port_state(h, p)))).collect();
        for (h, p, st) in asked {
            let st = st.join().unwrap_or("no answer");
            r.push_str(&format!("  {h}:{p}  {st}\n"));
            seen.push((h.clone(), p, st));
        }
    });
    let ssh = seen.iter().find(|s| s.2 == "SSH open");
    let refused = seen.iter().find(|s| s.2.starts_with("refused"));
    let (code, verdict) = if let Some((h, p, _)) = ssh.filter(|_| error.starts_with("No connection")) {
        (18, format!("The head unit answers now (SSH at {h}:{p}): click the same button again."))
    } else if let Some((h, p, _)) = ssh {
        (16, format!("A head unit opens SSH at {h}:{p}, but the login failed: check the root password (the one from the SSH unlock)."))
    } else if let Some((h, _, _)) = refused.filter(|s| !gateways.contains(&s.0)) {
        (15, format!("The head unit is at {h}, but SSH is closed (port 22 and 31). NBT: the NBT Open SSH page: 1. Prepare USB stick, 2. stick in the NBT's own USB port \
                 (not a hub, phone out), ignition on, iDrive fully started, 3. Software update: 'Operation currently not available' is normal, \
                 wait 10 minutes, click Reboot head unit, stick stays in, 2 minutes later click Check. Still closed? Some NBT software does not take the \
                 stick: then FeatureInstaller with a feature code. NBT EVO / EntryNav2: their own SSH unlock."))
    } else if cable.is_empty() && cars.is_empty() {
        (11, "No ENET connection: ENET cable from the laptop to the OBD port, ignition on, wait until iDrive has started, then try again. \
              Still this? Another ENET cable, or another USB port for its network adapter.".to_string())
    } else if let Some((l, _)) = cars.iter().find(|c| c.0.octets()[..2] != [169, 254]) {
        (13, format!("The car answers through a Wi-Fi ENET adapter or a router (the laptop got {l} from it; a plain cable gives 169.254.x.x). \
                 Coding works that way, but the head unit's SSH usually does not, and none answered on that network. Use a plain ENET cable: \
                 the laptop's network port straight to the car's OBD port, ignition on, wait until iDrive has started, then Check. \
                 Still nothing? SSH is not open yet (NBT: the NBT Open SSH page)."))
    } else if arp_cable(&arp) || !cars.is_empty() {
        (14, "The car answers on the cable, but no head unit at its usual address. Turn the ignition off, wait until the screen is dark, \
         on again, wait until iDrive has started, then Check. If it still fails, SSH is not open yet (NBT: FeatureInstaller with a feature code, or NBT Open SSH's USB stick)."
            .to_string())
    } else {
        (12, "The laptop has an ENET address but nothing answers on the cable: ignition on? Try another ENET cable or USB port.".to_string())
    };
    r.push_str(&format!("\nWhat it means: {verdict}\n"));
    (r, code, verdict)
}

/// The laptop has an ENET (169.254.x.x) address and the car answered on it: the cable and the car are there, only no
/// head unit opened SSH. Read from arp -a: an "Interface: 169.254..." block with a 169.254 neighbour.
pub(crate) fn cable_up() -> bool {
    let text = match std::env::var("NBT_TEST_ARP") {
        Ok(t) if cfg!(debug_assertions) => t,
        _ => arp_text(),
    };
    arp_cable(&text) || !car_networks().is_empty()
}

fn arp_cable(text: &str) -> bool {
    !arp_neighbours(text, &[]).is_empty()
}

/// The laptop's address on a car network that a Wi-Fi ENET adapter or a router gave it (not the cable's own
/// 169.254.x.x): there the head unit is often not reachable, a plain ENET cable is.
pub(crate) fn adapter_address() -> Option<Ipv4Addr> {
    car_networks().into_iter().map(|c| c.0).find(|l| l.octets()[..2] != [169, 254])
}

/// The other addresses of the laptop's /24 on such a network (the head unit may have taken one from the adapter).
/// Only when the BMW gateway is in that /24 too, so it is the car's network and never another one.
fn sweep_targets(local: Ipv4Addr, gw: Ipv4Addr) -> Vec<Ipv4Addr> {
    let (l, g) = (local.octets(), gw.octets());
    if l[..2] == [169, 254] || l[..3] != g[..3] {
        return Vec::new();
    }
    (1..=254u8).map(|i| Ipv4Addr::new(l[0], l[1], l[2], i)).filter(|ip| *ip != local && *ip != gw).collect()
}

/// Who greets with SSH on these ports, about 64 at a time: a TCP hello only, nothing is sent and nobody is logged in to.
fn ssh_sweep(hosts: &[Ipv4Addr], ports: &[u16]) -> Vec<Ipv4Addr> {
    let found = Mutex::new(Vec::new());
    let _ = car_networks(); // asked once here, not by every scanning thread (tcp_connect uses it)
    std::thread::scope(|sc| {
        for chunk in hosts.chunks(hosts.len().div_ceil(64).max(1)) {
            let found = &found;
            sc.spawn(move || {
                for &h in chunk {
                    let greets = ports.iter().any(|&p| {
                        let Ok(mut s) = tcp_connect(&(h, p).into(), Duration::from_millis(400)) else { return false };
                        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut b = [0u8; 4];
                        s.read_exact(&mut b).is_ok() && &b == b"SSH-"
                    });
                    if greets {
                        found.lock().unwrap().push(h);
                    }
                }
            });
        }
    });
    let mut v = found.into_inner().unwrap();
    v.sort();
    v
}

/// On an adapter's network: who opens SSH there (at most once a minute; a few seconds each time)
fn adapter_sweep(cars: &[(Ipv4Addr, Ipv4Addr)]) -> Vec<String> {
    static LAST: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    if let Some((t, v)) = LAST.lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(60) {
            return v.clone();
        }
    }
    let mut v = Vec::new();
    for &(l, g) in cars {
        v.extend(ssh_sweep(&sweep_targets(l, g), &[22, 31]).into_iter().map(|h| h.to_string()));
    }
    *LAST.lock().unwrap() = Some((Instant::now(), v.clone()));
    v
}

/// the devices on the cable (arp -a, then who opens SSH on a Wi-Fi adapter's network, then the gateways that answered
/// the vehicle discovery, last: they are not head units); NBT_SCAN_HOSTS replaces them in tests
fn neighbours() -> Vec<String> {
    if let Ok(h) = std::env::var("NBT_SCAN_HOSTS") {
        return h.replace(',', " ").split_whitespace().filter(|w| w.parse::<Ipv4Addr>().is_ok()).map(String::from).collect();
    }
    let cars = car_networks();
    let mut v = arp_neighbours(&arp_text(), &cars.iter().map(|c| c.0).collect::<Vec<_>>());
    for h in adapter_sweep(&cars) {
        if !v.contains(&h) {
            v.push(h);
        }
    }
    for (_, g) in cars {
        if !v.contains(&g.to_string()) {
            v.push(g.to_string());
        }
    }
    v
}

/// the head unit: the usual address first, then every link-local neighbour; port 22, then 31 (HU Tool unlock).
/// Tries for about 30 s: right after ignition-on the NBT is still starting.
fn find_car(o: &Opts) -> R<(String, u16)> {
    if link_code().is_some() && !o.host_given {
        return Err("Remote install: give the customer's car link address too (--host), the code goes only there.".into());
    }
    let ports = if o.port_given { vec![o.port] } else { vec![22, 31] };
    for round in 0..3 {
        let mut hosts = vec![o.host.clone()];
        if !o.host_given {
            hosts.extend(car_hosts().into_iter().filter(|h| h != &o.host));
        }
        for h in &hosts {
            for &p in &ports {
                match hello(h, p) {
                    Some(b) if &b == b"SSH-" => {
                        println!("Found the head unit at {h}:{p}");
                        return Ok((h.clone(), p));
                    }
                    Some(b) if &b == b"NBTL" => {
                        return Err("The customer's car link refused the code: type the 6 digits its window shows now.".into())
                    }
                    _ => {}
                }
            }
        }
        if round < 2 {
            println!("No head unit yet (looked at {}), trying again ...", hosts.join(", "));
            std::thread::sleep(Duration::from_secs(3));
        } else {
            if link_code().is_some() {
                return Err(format!("No connection to the customer's car link at {}: is its window open, the VPN on at both ends, the ENET cable in and the ignition on?", hosts.join(", ")));
            }
            if let Some(a) = adapter_address() {
                return Err(format!("{WIFI_ADAPTER} (the laptop has {a} from it, a plain cable gives 169.254.x.x) and no head unit answered there (looked at {}). Use a plain ENET cable: the laptop's network port straight to the car's OBD port.", hosts.join(", ")));
            }
            return Err(format!("No connection: no head unit answered on the ENET cable (looked at {}). Cable in, ignition on, iDrive started?", hosts.join(", ")));
        }
    }
    unreachable!()
}

/// The CarPlay package this installer installs: the nbt-android-auto project's official release, byte for byte (the
/// sha256 its release publishes in SHA256SUMS.txt). Never changed and never part of this program: shipped unchanged in
/// the release zip's packages folder, taken from this PC when it is here already, otherwise downloaded.
const PACKAGE_FILE: &str = "NBT-AndroidAuto-Installer-2026.12.25.154-0d6c4616-python.zip";
const PACKAGE_URL: &str = "https://github.com/valinet/nbt-aacp/releases/download/v2026.12.25.154-0d6c4616/NBT-AndroidAuto-Installer-2026.12.25.154-0d6c4616-python.zip";
const PACKAGE_SHA256: &str = "f8a397a5ad32abea1086c9c0bcce84035cc0093f1bfc6d5bfe4f18593c0bb464";
/// sha256 of that release's payload/manifest.json, which lists the sha256 of every file it installs
const MANIFEST_SHA256: &str = "6760afd21f1b3b3b9bf6297b67d357a719ad6d3bbea17e263cd00ad4c7bb3a9d";

/// Test settings for the fake head unit tests (another package, URL or Downloads folder). They exist only in test
/// builds (debug assertions on): a release build never reads them.
pub(crate) fn test_hook(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// An official release this installer can put on a head unit: never changed, taken from this PC when it is here
/// already (its sha256 is the release's: the release zip's packages folder has them all), otherwise downloaded.
pub(crate) struct Package {
    pub prefix: &'static str, // file names it may have on this PC (lower case)
    pub ext: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub sha_hook: &'static str, // test builds only: another sha256 / URL (fake head unit tests)
    pub url_hook: &'static str,
    pub what: &'static str,
}

const NBT_PACKAGE: Package = Package {
    prefix: "nbt-androidauto", ext: ".zip", file: PACKAGE_FILE, url: PACKAGE_URL, sha256: PACKAGE_SHA256,
    sha_hook: "NBT_TEST_PACKAGE_SHA256", url_hook: "NBT_PACKAGE_URL", what: "CarPlay package",
};

/// The release file on this PC (next to the exe, in its packages folder or in Downloads), checked; and whether another
/// file of that name was seen.
pub(crate) fn local_package(exe_dir: &PathBuf, p: &Package) -> (Option<PathBuf>, bool) {
    let want = test_hook(p.sha_hook).unwrap_or_else(|| p.sha256.to_string());
    let downloads = test_hook("NBT_DOWNLOADS").map(PathBuf::from)
        .or_else(|| {
            #[cfg(windows)]
            { std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Downloads")) }
            #[cfg(not(windows))]
            { std::env::var("HOME").ok().map(|h| PathBuf::from(h).join("Downloads")) }
        });
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for dir in [exe_dir.clone(), exe_dir.join("packages")].into_iter().chain(downloads) {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with(p.prefix) && name.ends_with(p.ext) {
                found.push((e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), e.path()));
            }
        }
    }
    found.sort();
    let mut other = false;
    for (_, path) in found.iter().rev() {
        if std::fs::read(path).map(|d| sha256_hex(&d) == want).unwrap_or(false) {
            return (Some(path.clone()), other);
        }
        other = true;
    }
    (None, other)
}

/// The official release file: one on this PC whose sha256 is the release's, else downloaded (Windows' own curl.exe)
/// and checked before it is used. Anything else is refused: nothing reaches the car.
pub(crate) fn official_package(exe_dir: &PathBuf, p: &Package) -> R<PathBuf> {
    let (file, url) = (p.file, p.url);
    let want = test_hook(p.sha_hook).unwrap_or_else(|| p.sha256.to_string());
    let (here, other) = local_package(exe_dir, p);
    if let Some(path) = here {
        return Ok(path);
    }
    let dest = exe_dir.join(file);
    let part = exe_dir.join(format!("{file}.{}.part", std::process::id())); // the window and a job may fetch at once
    let from = test_hook(p.url_hook).unwrap_or_else(|| url.to_string());
    println!("Downloading the official {} {file} from the project's GitHub release...", p.what);
    let mut curl = system_cmd(r"System32\curl.exe");
    curl.args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "-o"]).arg(&part).arg(&from).stdin(std::process::Stdio::null());
    let fetched = curl.status().map(|s| s.success()).unwrap_or(false);
    let data = std::fs::read(&part).unwrap_or_default();
    let _ = std::fs::remove_file(&part);
    if !fetched || data.is_empty() {
        return Err(format!("Payload missing: the {} could not be downloaded (internet on?). Or download {file} from {url} into Downloads, then run again.{}",
            p.what, if other { format!(" The {file} found on this PC is not that release.") } else { String::new() }));
    }
    if sha256_hex(&data) != want {
        return Err(format!("Payload damaged: the downloaded {file} is not the official release (sha256 differs). Nothing was sent to the car; try again later."));
    }
    // written whole under another name, then renamed: an Install running meanwhile never reads half a file
    let tmp = exe_dir.join(format!("{file}.new"));
    std::fs::write(&tmp, &data).and_then(|_| std::fs::rename(&tmp, &dest)).map_err(|e| format!("cannot save {}: {e}", dest.display()))?;
    println!("Downloaded and checked: sha256 {want}");
    Ok(dest)
}

/// every app's official package: taken ahead of time while the laptop has internet, so Install works in the car without
/// (not among them, fetched when its button is clicked: the myNBT Apps Manager and the ID6 App Installer, 130 and 780 MB; HUD Plus, whose Windows zip
/// Windows Defender's machine-learning check flags (Wacatac.H!ml, a false alarm) and so blocked the whole download)
pub(crate) static ALL_PACKAGES: [&Package; 8] = [&NBT_PACKAGE, &nbtevo::PACKAGE, &evoaa::PACKAGE, &entrynav2::PACKAGE, &encarplay::PACKAGE,
    &extras::EN_APPS[0].package, &extras::EN_APPS[1].package, &extras::EN_APPS[2].package];

/// how many of them are on this PC, checked; the missing ones are downloaded first (checked too)
pub(crate) fn prefetch(exe_dir: &PathBuf) -> usize {
    ALL_PACKAGES.iter().filter(|p| official_package(exe_dir, p).map_err(|e| println!("{e}")).is_ok()).count()
}

/// No payload folder yet: unpack the official release zip (found on this PC or downloaded, checked either way).
fn unpack_release(exe_dir: &PathBuf, target: &PathBuf) -> R<()> {
    let zip_path = official_package(exe_dir, &NBT_PACKAGE)?;
    let file = std::fs::File::open(&zip_path).map_err(|e| format!("cannot open {}: {e}", zip_path.display()))?;
    let mut z = zip::ZipArchive::new(file).map_err(|e| format!("Payload damaged: {} is not a zip ({e})", zip_path.display()))?;
    let prefix = (0..z.len())
        .filter_map(|i| z.by_index(i).ok().and_then(|f| f.name().ok().map(|n| n.replace('\\', "/"))))
        .find(|n| n.ends_with("payload/manifest.json"))
        .map(|n| n[..n.len() - "manifest.json".len()].to_string())
        .ok_or_else(|| format!("Payload missing: {} has no payload folder (use the Python release zip, not the .exe one)", zip_path.display()))?;
    let mut count = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| format!("Payload damaged: {e}"))?.replace('\\', "/");
        let Some(rel) = name.strip_prefix(&prefix) else { continue };
        if f.is_dir() || rel.is_empty() {
            continue;
        }
        if !rel.split('/').all(safe_name) {
            return Err(format!("Payload damaged: odd file name in the zip: {name}"));
        }
        let out = target.join(rel);
        std::fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| format!("Payload damaged: {name} ({e})"))?;
        std::fs::write(&out, data).map_err(|e| e.to_string())?;
        count += 1;
    }
    println!("Unpacked {count} CarPlay files from {}", zip_path.display());
    Ok(())
}

/// passwords to try by themselves: --password / NBT_PASSWORD, else password.txt (remembered) and known-passwords.txt
fn password_candidates(o: &Opts) -> Vec<String> {
    // typed / saved first, then the files, then the default: a wrong saved password never blocks the others
    let mut v: Vec<String> = o.password.iter().cloned().collect();
    for f in ["password.txt", "known-passwords.txt"] {
        for l in std::fs::read_to_string(o.exe_dir.join(f)).unwrap_or_default().lines() {
            let l = l.trim().to_string();
            if !l.is_empty() && !l.starts_with('#') && !v.contains(&l) {
                v.push(l);
            }
        }
    }
    // the public default NBT root password (published in valinet nbt-aacp WORKFLOW.md), then the EntryNav2 one, always tried last
    for d in [DEFAULT_PASSWORD, ENTRYNAV2_PASSWORD] {
        if !v.iter().any(|p| p == d) {
            v.push(d.to_string());
        }
    }
    v
}

fn run(o: &Opts) -> R<()> {
    if o.action.starts_with("radxa") {
        return radxa::run(o);
    }
    if o.action == "prefetch" {
        let n = prefetch(&o.exe_dir);
        println!("{n} of {} app packages are on this PC, checked.", ALL_PACKAGES.len());
        return if n == ALL_PACKAGES.len() { Ok(()) } else { Err("Not every app package could be downloaded (internet on?). Nothing was sent to a car.".into()) };
    }
    if o.action == "stick-normal" {
        return sdcard::normal(o);
    }
    if o.action == "off-stick" {
        return sshopen::off_stick(o);
    }
    if o.action == "ssh-stick" {
        return sshopen::stick(o); // the laptop's USB stick only: no head unit needed
    }
    if matches!(o.action.as_str(), "cic-stick" | "cic-update" | "cic-remove") {
        return cic::stick(o); // a CIC installs from the stick by itself: no cable, no SSH
    }
    if o.action == "cic-result" {
        return cic::result(o);
    }
    if o.action == "id6-installer" {
        return extras::id6_open(o); // the author's own installer, on this laptop: it connects to the car itself
    }
    if o.action == "mynbt-apps" {
        return extras::mynbt_open(o); // the author's own app manager, on this laptop: it connects to the car itself
    }
    if o.action == "bav-ssh" {
        return extras::bav_ssh_open(o); // NBT EVO: its author's free SSH client, on this laptop: it finds the car itself
    }
    if o.action == "evo-ssh" {
        return extras::evo_ssh_open(o); // NBT EVO: reads its version, then its author's SSH unlock tool
    }
    if o.action == "mgu-ssh" {
        return extras::mgu_ssh_open(o); // iDrive 7 / 8: its author's root SSH tool, on this laptop
    }
    if let Some(cmd) = o.action.strip_prefix("mgu-") {
        return extras::mgu_open(o, cmd); // iDrive 7 / 8: the mgu Store's own installer, in a window of its own
    }
    let start = Instant::now();
    let car = find_car(o);
    // Save logs with no head unit to read: a report of the cable instead, so support sees why
    if let (Err(e), "logs", None) = (&car, o.action.as_str(), link_code()) {
        return connection_report(o, e);
    }
    if o.action == "reboot" {
        if let Err(e) = &car {
            if link_code().is_some() {
                return Err(e.clone()); // a restart through the gateway reaches only a car on this laptop's own cable
            }
            println!("{e}\nNo SSH, trying the gateway");
            if !o.yes && ask("Reboot the head unit now? [Y/n] ").to_lowercase() == "n" {
                return Ok(());
            }
            return gateway_reboot(&o.host, o.gateway.as_deref());
        }
    }
    let (host, port) = car?;
    // the port in use: 22 can turn into the stick's 31 below, when 22 refuses every password
    let port_c = std::cell::Cell::new(port);
    let candidates = password_candidates(o);
    let good: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let connect = || -> R<Nbt> {
        if let Some(p) = good.borrow().clone() {
            return Nbt::connect(&host, port_c.get(), &o.user, &p, &o.host_key);
        }
        let mut last = None;
        for p in &candidates {
            match Nbt::connect(&host, port_c.get(), &o.user, p, &o.host_key) {
                Ok(n) => {
                    // the window's "Remember": its typed password is kept only once it has logged in
                    if Some(p) == o.password.as_ref() && good.borrow().is_none() && std::env::var("NBT_REMEMBER").is_ok() {
                        let _ = std::fs::write(o.exe_dir.join("password.txt"), format!("{p}\n"));
                    }
                    *good.borrow_mut() = Some(p.clone());
                    return Ok(n);
                }
                // some sshd builds drop the link after a wrong password: that is a "no" too, try the next one
                Err(e) if e.starts_with("Login failed") || e.contains("(login:") => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        if !candidates.is_empty() {
            println!("Logged in with none of the {} saved password(s).", candidates.len());
        }
        // ask only a person at a console, once
        use std::io::IsTerminal;
        if o.password.is_some() || !std::io::stdin().is_terminal() {
            return Err(last.unwrap_or_else(|| "Login failed: no password. Put it in password.txt next to the exe.".into()));
        }
        let p = rpassword::prompt_password("NBT root password (the one from the SSH unlock): ").unwrap_or_default();
        let n = Nbt::connect(&host, port_c.get(), &o.user, &p, &o.host_key)?;
        *good.borrow_mut() = Some(p.clone());
        if !o.yes && ask("Remember this password on this laptop (password.txt next to the exe)? [Y/n] ").to_lowercase() != "n" {
            match std::fs::write(o.exe_dir.join("password.txt"), format!("{p}\n")) {
                Ok(()) => println!("Saved: next time it logs in by itself."),
                Err(e) => println!("Could not save it ({e}); it will ask again next time."),
            }
        }
        Ok(n)
    };
    // which head unit (reads only): an EntryNav2 and an NBT EVO get their own package, everything else goes the NBT way
    // a head unit unlocked before by another tool, with its own root password on port 22: with the HU Tool stick in,
    // its SSH on port 31 takes the public password, so every job still works there
    let stick = test_hook("NBT_TEST_PORT31").and_then(|p| p.parse().ok()).unwrap_or(31u16);
    let first = match connect() {
        Ok(n) => n,
        // the GUI always passes --port (the port it saw first, often 22): the fallback must work then too, or its
        // own "Login failed: leave the stick in" advice can never work
        Err(e) if e.starts_with("Login failed") && port != stick && link_code().is_none() && ssh_answers(&host, stick) => {
            println!("Port {port} did not take these passwords, but the USB stick's SSH answers on port 31: using that.");
            port_c.set(stick);
            connect()?
        }
        // Save logs with no head unit to read: a report of the cable instead, so support sees why
        Err(e) if o.action == "logs" && link_code().is_none() && !e.starts_with(KEY_MISMATCH) => return connection_report(o, &e),
        Err(e) => return Err(e),
    };
    let port = port_c.get();
    if o.action == "ssh-open" {
        return match sshopen::make_permanent(&first, &host, port) {
            // straight after Software update the stick's SSH runs in the update's bare setting; after a restart (stick
            // still in) it starts the normal way, where sysetshell runs (other NBT owners: port 31 after a restart)
            Err(e) if e.starts_with(sshopen::NOT_STARTED) && (port == 31 || test_hook("NBT_TEST_STICK_SSH").is_some()) => {
                let pause = Duration::from_secs(if test_hook("NBT_TEST_STICK_SSH").is_some() { 1 } else { 20 });
                println!("\n{e}\nRestarting the head unit by itself (leave the stick in): after a restart the stick's SSH starts the normal way ...");
                let rebooted = matches!(ssh_reboot(&first), Ok(true)) || gateway_reboot(&host, o.gateway.as_deref()).is_ok();
                drop(first);
                if !rebooted {
                    return Err(e);
                }
                std::thread::sleep(pause); // going down
                println!("Waiting for the head unit to start again (up to 5 minutes; keep the ignition on, stick in) ...");
                let until = Instant::now() + Duration::from_secs(300);
                let open22 = || port != 22 && ssh_answers(&host, 22);
                while !ssh_answers(&host, port) && !open22() && Instant::now() < until {
                    std::thread::sleep(Duration::from_secs(5));
                }
                if open22() {
                    println!("SSH answers on port 22: it is permanent already. Nothing more to do: click Install.");
                    return Ok(());
                }
                if !ssh_answers(&host, port) {
                    return Err("The head unit restarted, but the stick's SSH (port 31) did not come back. Nothing was written. Leave the stick in, lock the car and let it sleep 15 minutes, then click Make SSH permanent again.".into());
                }
                std::thread::sleep(pause); // iDrive still starting
                println!("The head unit is back: Make SSH permanent again ...");
                sshopen::make_permanent(&connect()?, &host, port)
            }
            r => r,
        };
    }
    if port == stick {
        // USB mode: the unlock stick's SSH; every job works, only with the stick in
        println!("SSH: USB stick mode (port 31). Keep the stick in the NBT for every job, or click Make SSH permanent (NBT Open SSH page).");
    }
    // an app picked in the Apps list says which head unit it is for: another kind gets nothing
    let for_unit = |is: &str| -> R<()> {
        let nice = |u: &str| match u { "evo" => "an NBT EVO (iDrive 5/6)", "entrynav2" => "an EntryNav2", _ => "an NBT (iDrive 4)" };
        match &o.for_unit {
            Some(f) if f != is && matches!(o.action.as_str(), "install" | "uninstall") => Err(format!(
                "This app is for {}, but this head unit is {}. Nothing was sent. Pick an app listed under your head unit in the Apps list.",
                nice(f), nice(is))),
            _ => Ok(()),
        }
    };
    let nbt_only = || -> R<()> {
        if o.action.starts_with("knob-") || o.action.starts_with("online-") {
            return Err("This fix is for the original NBT (iDrive 4) only. Nothing was sent.".into());
        }
        if o.action.starts_with("wireless-") {
            return Err("This wireless CarPlay is for the original NBT (iDrive 4) only. Nothing was sent.".into());
        }
        Ok(())
    };
    if entrynav2::detect(&first)? {
        nbt_only()?;
        for_unit("entrynav2")?;
        if let Some(r) = o.app.as_deref().and_then(|a| extras::run(o, &first, None, a)) {
            return r;
        }
        // Check and Save logs without a pick (the window's own buttons): the app that is on, so the To do and the
        // logs are about what this car has (CarPlay only -> CarPlay's, not "Android Auto is not installed")
        let read_only = matches!(o.action.as_str(), "check" | "logs");
        let carplay = o.carplay || (read_only && !o.android_auto && encarplay::installed(&first)? && !entrynav2::installed(&first)?);
        return if carplay { encarplay::run(o, &first) } else { entrynav2::run(o, &first) };
    }
    let evo = match nbtevo::detect(&first) {
        // the refusals ask for Save logs: it must work on exactly those head units
        Err(e) if o.action == "logs" && !e.starts_with(LINK) => return nbtevo::save_unknown(&first, &e),
        r => r?,
    };
    if let Some(on) = evo {
        nbt_only()?;
        for_unit("evo")?;
        if let Some(r) = o.app.as_deref().and_then(|a| extras::run(o, &first, Some(&on), a)) {
            return r;
        }
        // Android Auto or CarPlay Advanced Settings, as picked; a restart is the same for both
        let read_only = matches!(o.action.as_str(), "check" | "logs");
        let aa = o.android_auto || (read_only && !o.carplay && nbtevo::aa_installed(&first, &on)? && !nbtevo::cpa_installed(&first, &on)?);
        return if aa && o.action != "reboot" { evoaa::run(o, &first, &on, &host) } else { nbtevo::run(o, &first, &on) };
    }
    for_unit("nbt")?;
    if o.app.is_some() {
        return Err("This app is not for an NBT. Nothing was sent.".into()); // never the NBT CarPlay package instead
    }
    // the NBT package: a missing or damaged download is found before anything is written to the car
    let payload = if o.action == "install" {
        if !o.payload.join("manifest.json").exists() {
            unpack_release(&o.exe_dir, &o.payload)?;
        }
        match load_payload(&o.payload) {
            // the app's own unpacked folder, cut short or of an older release: unpacked again once from the release zip
            Err(e) if o.payload == o.exe_dir.join("payload") => {
                println!("The unpacked CarPlay files are not right ({e}): unpacking them again ...");
                let _ = std::fs::remove_dir_all(&o.payload);
                unpack_release(&o.exe_dir, &o.payload)?;
                Some(load_payload(&o.payload)?)
            }
            r => Some(r?),
        }
    } else {
        None
    };
    let mut first = Some(first);
    let mut conn = || first.take().map_or_else(&connect, Ok);
    let reboot_now = |nbt: &Nbt| -> R<()> {
        if !o.yes && ask("Reboot the head unit now? [Y/n] ").to_lowercase() == "n" {
            return Ok(());
        }
        println!("Rebooting the head unit ...");
        if ssh_reboot(nbt)? {
            return Ok(println!("The head unit is rebooting."));
        }
        println!("nbt_reset is not on the unit, using the gateway instead");
        gateway_reboot(&host, o.gateway.as_deref())
    };
    match o.action.as_str() {
        "install" => {
            let (version, files) = payload.unwrap();
            let mut attempt = 1;
            let nbt = loop {
                let result = conn().and_then(|nbt| install(&nbt, &version, &files, o.slot, o.force).map(|_| nbt));
                match result {
                    Ok(nbt) => break nbt,
                    Err(e) if attempt < TRIES && (e.starts_with(LINK) || e.starts_with("Read-back mismatch") || e.starts_with("No connection")
                        || e.starts_with("SSH handshake failed")) => {
                        SMALL_PIECES.fetch_or(e.starts_with(LINK), std::sync::atomic::Ordering::Relaxed);
                        println!("\n{e}\nResuming (try {} of {TRIES}) - files already written are kept ...", attempt + 1);
                        std::thread::sleep(Duration::from_secs(3));
                        // a head unit that restarted needs up to 3 minutes before its SSH answers again
                        let until = Instant::now() + Duration::from_secs(180);
                        if !ssh_answers(&host, port) {
                            println!("Waiting for the head unit to answer again (up to 3 minutes; keep the ignition on) ...");
                            while !ssh_answers(&host, port) && Instant::now() < until {
                                std::thread::sleep(Duration::from_secs(5));
                            }
                        }
                        attempt += 1;
                    }
                    Err(e) => return Err(e),
                }
            };
            println!("Took {:.1} s", start.elapsed().as_secs_f32());
            if let Err(e) = reboot_now(&nbt) {
                println!("\nCarPlay is installed. Only the automatic reboot did not work ({e}).");
                println!("Reboot it yourself: hold the NBT's power (volume) button about 30 s until the screen restarts.\n{NO_REACTION}");
            }
            if port == stick {
                // SSH lives only on the stick until Make SSH permanent stored it: pulling the stick first locks the user out
                println!("SSH is not permanent yet (USB stick mode): click Make SSH permanent on the NBT Open SSH page NOW, with the stick in.");
                println!("Without it, Check, Save logs and Uninstall cannot reach the head unit once the stick is out.");
                println!("Then: stick out, lock the car and let it sleep about 15 minutes, then iPhone cable in.");
            } else {
                println!("Then: HU Tool USB stick (if you used one) out of the NBT port, iPhone cable in.");
            }
            Ok(())
        }
        "uninstall" => {
            let nbt = conn()?;
            if uninstall(&nbt)?.is_none() {
                return Ok(());
            }
            if let Err(e) = reboot_now(&nbt) {
                println!("\nRemoved. Only the automatic reboot did not work ({e}).");
                println!("Reboot it yourself: hold the NBT's power (volume) button about 30 s until the screen restarts.\n{NO_REACTION}");
            }
            Ok(())
        }
        "check" => check(&conn()?, port == stick),
        "wireless-remove" => wireless::remove(&conn()?),
        "online-fix" | "online-undo" => {
            let nbt = conn()?;
            if sshopen::online_fix(&nbt, o.action == "online-undo", port == stick)? {
                if let Err(e) = reboot_now(&nbt) {
                    println!("\nDone. Only the automatic restart did not work ({e}).");
                    println!("Restart it yourself: hold the volume knob until iDrive goes off and starts again (about 30 s).\n{NO_REACTION}");
                }
                if o.action == "online-fix" {
                    println!("Then give the car a few minutes with the ignition on: My BMW, remote lock and the clock should come back by themselves.");
                    println!("SSH gone afterwards? The NBT Open SSH page's stick opens it again.");
                }
            }
            Ok(())
        }
        "knob-fix" | "knob-unfix" => {
            let nbt = conn()?;
            if knob_fix(&nbt, o.action == "knob-unfix")? {
                if let Err(e) = reboot_now(&nbt) {
                    println!("\nDone. Only the automatic restart did not work ({e}).");
                    println!("Restart it yourself: hold the volume knob until iDrive goes off and starts again (about 30 s).\n{NO_REACTION}");
                }
            }
            Ok(())
        }
        "logs" => {
            let name = format!("nbt-logs-{}.zip", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            save_logs(&conn()?, &std::env::current_dir().unwrap_or_default().join(name))
        }
        _ => reboot_now(&conn()?),
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(pid: u32) -> i32;
    fn SetThreadExecutionState(flags: u32) -> u32;
}

const AS_SAID: &str = "Do what the line above says, then click the same button again.";
pub(crate) const STUCK: &str = "Do this in order, and stop when it works. 1. Click the same button again. 2. Click Reboot head unit, wait until iDrive has \
    started, try again. 3. Restart this laptop, get the newest version of this app, try again. The head unit restarts again and \
    again? Install nothing more: click Remove on what you installed last.";

/// The error's code (README, "Error codes") and what to do next (printed under it; the window shows both).
/// The app answers by itself: never send the person to someone.
pub(crate) fn explain(e: &str) -> (u16, &'static str) {
    let has = |k: &str| e.contains(k);
    let starts = |k: &str| e.starts_with(k);
    // first of all: an installer that still runs on the head unit must not be disturbed
    if has("link dropped while") || has("goes on by itself") {
        (28, "The head unit is still working by itself. Do NOT restart it, switch it off or click Install now. Leave the ignition on, wait \
         2 minutes, then click Check: it says whether the app is installed.")
    } else if has("car link") || starts("Remote ") {
        (70, AS_SAID)
    } else if has("No SSH settings matched") {
        (22, "This head unit's SSH is of a kind this app does not know, so nothing was sent to it. iDrive only just started? Wait 2 minutes \
         and click Check. The same answer? Get the newest version of this app.")
    } else if has("arrived incomplete") && !starts(LINK) || has("did not unpack") && !starts(LINK) || starts("Read back:") || starts("Copy failed")
        || has("CarPlay file on the head unit is damaged") || has("is not completely installed") {
        (29, AS_SAID)
    } else if starts("SD card:") {
        (62, AS_SAID)
    } else if e.starts_with("No Radxa found") {
        (60, "The Wi-Fi goes onto the card before the Radxa's first start: later it cannot be added here. Card back in this \
         laptop, type the Wi-Fi, Make SD card, then card into the Radxa. This laptop must be on the same \
         router (a phone hotspot: connect the laptop to it too).")
    } else if e.starts_with("Wrong Radxa OS image") {
        (61, "Card back in this laptop, Make SD card, then steps 2 and 3 again.")
    } else if e.starts_with("No gateway answered") {
        (19, "The laptop does not see the car: ENET cable in at both ends, ignition on, wait until iDrive has started, then click again. \
         Only wanted to restart it? Hold the head unit's power button about 30 s until the screen restarts, or lock the car and keep the key away until it sleeps (10 to 30 minutes).")
    } else if has("CIC") || starts("CarPlay was not fully removed") || has("PEM private key") || has("Install CarPlay was not chosen") || has("MFi") || has("certificate") || has("identity.pk8") {
        // the CIC page: the line above says what to do; no "send logs" (the user fixes it himself)
        (50, "Do what the line above says. More answers: CIC page > Common problems and answers.")
    } else if has("has no CarPlay part") {
        (25, "This car's head unit has no working CarPlay, and this package only adds to CarPlay that works. Nothing on this \
         head unit changed. Once CarPlay works in the car (iPhone by cable or wireless), come back and click Install.")
    } else if has("parts of an NBT EVO") || e.starts_with(crate::nbtevo::NOT_YET) {
        (23, AS_SAID)
    } else if e.starts_with(sshopen::ONLINE) && !e.contains("port 31") {
        (36, "Nothing is broken by it. Click Reboot head unit, wait until iDrive has started, then click Fix once more. The same answer? \
         This head unit does not take the fix: leave it as it is, CarPlay works without it.")
    } else if e.starts_with(sshopen::ONLINE) {
        (36, "First make SSH work without the unlock file: NBT Open SSH page > Make SSH permanent, then stick out, lock the car and let \
         it sleep about 15 minutes. When the status above says port 22, click Fix again.")
    } else if e.starts_with(nbtevo::NO_ID5) {
        (21, "Nothing is wrong with the car or the cable. iDrive only just started? Wait 2 minutes and click Check again. The same \
         answer? There is no app here for this head unit's software, and nothing on it changed.")
    } else if e.starts_with(nbtevo::ODD) {
        (22, "iDrive only just started? Wait 2 minutes and click Check. The same answer? This app does not know this head unit, so it \
         installs nothing on it: nothing on it changed.")
    } else if has("Nothing was sent") && (has(" is for ") || has("is not for an NBT")) {
        (24, "Each app is listed under the head unit it is for. Click Check: the Apps list then shows your head unit first, with \
         its own apps. Install one of those. Nothing on the car changed.")
    } else if e.starts_with(KEY_MISMATCH) {
        (17, "The head unit on the cable is not the one whose SSH key was given. On the right car with a changed head unit? \
         Clear the SSH key field (or leave out --host-key): the app then shows the new key. Nothing was sent.")
    } else if e.starts_with(WIFI_ADAPTER) {
        (13, "Coding works through a Wi-Fi ENET adapter, but the head unit's SSH usually does not. Connect a plain ENET cable \
         (no Wi-Fi box, no router), ignition on, wait until iDrive has started, then click Check. Still nothing? SSH is not \
         open yet: the NBT Open SSH page.")
    } else if e.starts_with("No connection") {
        (10, "No head unit opened SSH. Most often SSH was never opened on this head unit: a stock NBT has it closed. Open it once: \
         the NBT Open SSH page copies the built-in unlock file to a USB stick and shows the iDrive steps (or use FeatureInstaller), \
         then try again. Already unlocked? ENET cable in, ignition on, wait until iDrive has fully started, then click Check. \
         Restart works without SSH.")
    } else if e.starts_with(sshopen::NOT_STARTED) || has("did not come back") {
        (35, "Nothing was written to the car. You do not need this step for CarPlay: with the stick in, click Install now (it \
         works on port 31). This head unit's software may not allow permanent SSH: then keep the stick for the next install.")
    } else if has("did not work (the head unit said") || has("NOT stored") || has("Maybe not stored") {
        (34, "The head unit refused a step of the SSH setting; the answers are in Details. Nothing harmful was stored. Keep the \
         stick in, click Reboot head unit, wait until iDrive has started, then click Make SSH permanent again. Install also \
         works on port 31 with the stick in.")
    } else if e.starts_with("Login failed") {
        (16, "A head unit answered, but not with this password. Type the root password that came with your SSH unlock, then try \
         again. Don't know it? Do NBT Open SSH's steps 1-3 and leave the stick in: the app then uses the stick's SSH.")
    } else if has("No SSH settings matched") {
        (18, "The head unit's SSH answers but closes every connection. Restart the head unit: hold the volume knob until iDrive goes off and \
         starts again (no reaction? Lock the car, key away, 10 to 30 minutes), wait 2 minutes, then click again. SSH from the USB stick (port 31)? Make the stick again on the NBT Open SSH page and \
         do its steps 3 and 4 once more.")
    } else if e.starts_with(LINK) || e.starts_with("SSH handshake") {
        (18, "The connection to the head unit dropped (cable moved, laptop asleep, ignition off, or the head unit restarted). \
         Keep the ignition on, wait until iDrive has started, then click the same button again: what was written already is kept.")
    } else if e.starts_with("The mgu Store's author") {
        (44, "Click Check for updates and get the newest NBT CarPlay, then click the same button again. No newer one yet? Install the Store \
         from its own page: github.com/robertnisipeanu/mgu-store. Nothing was sent to the car.")
    } else if e.starts_with("Payload missing") || e.starts_with("Payload damaged") || has("is not the official") || has("before the slots")
        || starts("Refused, nothing") || starts("Not every app package") {
        (33, "The package on this laptop is missing, cut short or not the official one. Put the laptop on the internet (Wi-Fi), then click \
         the same button again: it downloads the official package by itself and checks it. Nothing was sent to the car.")
    } else if e.starts_with("Unsupported head unit") || e.starts_with("This is not a QNX") {
        (20, "This is not an original NBT (iDrive 4) the CarPlay package runs on (it needs the NBT's own video and media parts). \
         NBT EVO and EntryNav2 are found by themselves. iDrive only just started? Wait 2 minutes and click Check.")
    } else if has("gateway") || e.starts_with("nbt_reset failed") || has("refused the reset") || has("reboot failed") || starts("restart failed") || has("HSFZ") {
        (19, "The restart did not go through. Restart it by hand: hold the head unit's power button about 30 s until the screen restarts. \
         Some cars do not react to it: lock the car, keep the key away until it sleeps (10 to 30 minutes), then ignition on.")
    } else if e.starts_with("Command failed") || starts("Cannot write") && has("(code ") || e.starts_with("Read-back mismatch")
        || e.starts_with("Could not remove") || has("read-only") || has("could not be made writable") {
        (30, "The head unit did not take a write. Click the same button again first. The same answer? Click Reboot head unit, wait until iDrive \
         has started, then try once more.")
    } else if has("free space") || has("ot enough space") || has("storage full") {
        (31, "The head unit has no room for it, or does not let the app write. Click Reboot head unit, wait until iDrive has started, then try \
         again. Still no room? Remove an add-on you do not use.")
    } else if has("This car cannot run it") || has("This car lacks") || has("cannot be installed on this head unit") || starts("Not opened:") || has("cannot work here")
        || has("is not on this head unit's own disk") {
        (26, "This app does not fit this head unit's software, so it was not installed: nothing on the car changed. Trying again will not \
         help. Pick another app from the list.")
    } else if has("gave no answer") || has("gave no status") || has("did not give its software version") || starts("Could not read the head unit")
        || starts("Could not copy") {
        (27, "The head unit did not answer the way it should. Click Reboot head unit, wait until iDrive has started, then click the same button again.")
    } else if !has("the stick") && (has("installer") && (has("stopped") || has("did not finish")) || has("The install stopped") || has("was not installed:") || has("was not removed:")
        || has("appreset failed") || starts("HUD Plus said")) {
        (32, "Do what the line above says. It says nothing to do? Click Reboot head unit, wait until iDrive has started, click Check, and Install \
         again only if Check says it is not installed. Stops again? Click Remove and use the car without this app.")
    } else if starts("Cancelled") {
        (39, "You said no, so nothing was done. Click the button again if you do want it.")
    } else if starts("The controller log shows") || starts("No iDrive controller log") || has("CarPlay is not installed") || has("never tested together")
        || starts("Another add-on") || has("(no fallback)") || has("Install with SRM") {
        (39, AS_SAID)
    } else if has("needs Python") {
        (43, AS_SAID)
    } else if has("Radxa") || starts("rock cannot") || has("card write-protected") || has("Home Wi-Fi") || has("already started once") {
        (62, AS_SAID)
    } else if has("USB stick") || has("the stick") || has("The stick") || has("software-update file") {
        (40, AS_SAID)
    } else if starts("could not open") || starts("MGU-SSH was not opened") {
        (42, "Windows did not start the program. Unzip the whole download into a normal folder (not inside the zip), click again, and answer \
         Yes when Windows asks.")
    } else if has("cannot save") || has("cannot make") || has("could not be copied to this laptop") || starts("Could not format")
        || ["annot write", "annot read", "annot remove", "annot open"].iter().any(|k| has(k)) || has("bad drive") {
        (41, "This laptop did not let the app use that file or drive. A USB stick or SD card? Take it out, put it in again, try again; full or \
         write-protected: use another one. Anything else: unzip the whole download into a normal folder (Desktop or Documents), close other \
         windows of this app, check that the disk is not full, then try again.")
    } else if has("ireless CarPlay") {
        (38, AS_SAID)
    } else {
        (99, STUCK)
    }
}

fn main() {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    if std::env::args().len() == 1 {
        return gui::run(exe_dir); // double-clicked: the click window
    }
    // a window app has no console of its own: print into the PowerShell / cmd that started us (pipes need nothing)
    #[cfg(windows)]
    unsafe {
        AttachConsole(u32::MAX);
        // no sleep and no screen lock while a job runs (a remote helper's session would freeze); ends with the process
        SetThreadExecutionState(0x8000_0000 | 0x1 | 0x2); // ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    }
    // macOS: prevent idle sleep while a job runs; -w: caffeinate exits when this process does
    #[cfg(not(windows))]
    let _caffeinate = std::process::Command::new("caffeinate")
        .args(["-i", "-w", &std::process::id().to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| matches!(a.as_str(), "sd-write" | "sd-wifi" | "sd-clear" | "sd-empty")) {
        std::process::exit(sdcard::elevated(&args)); // the card buttons started this as administrator
    }
    if let Some(i) = args.iter().position(|a| a == "--code") {
        args.remove(i);
        if args.get(i).is_none_or(|c| c.len() != 6 || !c.bytes().all(|b| b.is_ascii_digit())) {
            eprintln!("Remote link requires a six-digit --code. No connection attempted.");
            std::process::exit(2);
        }
        std::env::set_var("NBT_LINK_CODE", args.remove(i));
    }
    let code = match parse(args, exe_dir) {
        Err(e) => {
            eprintln!("{e}\nusage: NBT-CarPlay [install|check|logs|reboot|uninstall|stick-normal|off-stick|ssh-stick|ssh-open|prefetch|cic-stick|cic-update|cic-remove|cic-result|id6-installer|mynbt-apps|mgu-first-install|mgu-uninstall|mgu-status|mgu-ssh|evo-ssh|bav-ssh|online-fix|online-undo|knob-fix|knob-unfix|wireless-remove|radxa-sd|radxa-setup|radxa-check] [--host IP] [--port N] [--user U] [--host-key SHA256:...] [--password PW] [--slot a|b] [--force] [--payload DIR] [--gateway IP] [--carplay] [--android-auto] [--wifi SSID] [--file UNLOCK.bin] [--drive E:] [--format] [--cert CERT.pem --key PRIVATE.pem] [--rhd] [--for nbt|evo|entrynav2] [--code CARLINK-CODE] [--yes]");
            2
        }
        Ok(o) => {
            println!("NBT CarPlay {} by esysmax (esysmax.com) - {}  (free; experimental, own risk; car parked, charger on)", env!("CARGO_PKG_VERSION"), o.action);
            match run(&o) {
                Ok(()) => {
                    if o.action == "logs" {
                        check_after_logs(o);
                    }
                    0
                }
                Err(e) => {
                    eprintln!("\nERROR: {e}");
                    let (code, todo) = explain(&e);
                    // nobody answered: look at the cable, the car and SSH, and say which one it is
                    let (code, todo) = if code == 10 && link_code().is_none() {
                        println!("Looking for the cause (cable, car, SSH)...");
                        let (_, c, v) = diagnose_connection(&o, &e);
                        (c, v)
                    } else {
                        (code, todo.to_string())
                    };
                    eprintln!("WHAT TO DO: {todo}\nERROR CODE: E{code}");
                    1
                }
            }
        }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    #[test]
    fn wifi_adapter_network_search() {
        use std::net::Ipv4Addr;
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        // the customer's report: laptop 192.168.16.104 from a Wi-Fi ENET adapter, BMW gateway 192.168.16.100
        let t = super::sweep_targets(ip("192.168.16.104"), ip("192.168.16.100"));
        assert_eq!(t.len(), 252);
        assert!(t.contains(&ip("192.168.16.254")) && t.contains(&ip("192.168.16.1")));
        assert!(!t.contains(&ip("192.168.16.104")) && !t.contains(&ip("192.168.16.100")) && !t.contains(&ip("192.168.16.255")));
        // never another network: gateway outside the laptop's /24, or the cable's own link-local one
        assert!(super::sweep_targets(ip("192.168.1.10"), ip("192.168.16.100")).is_empty());
        assert!(super::sweep_targets(ip("169.254.3.4"), ip("169.254.10.20")).is_empty());
        // only who greets with SSH counts: a listener saying SSH- is found, a silent one and an empty address are not
        let ssh = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ssh.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for c in ssh.incoming().flatten() {
                let _ = std::io::Write::write_all(&mut &c, b"SSH-2.0-test\r\n");
            }
        });
        assert_eq!(super::ssh_sweep(&[ip("127.0.0.1"), ip("127.0.0.3")], &[port]), vec![ip("127.0.0.1")]);
        // 127.0.0.2 is not bindable on macOS without an alias; test the quiet-listener path where available
        if let Ok(quiet) = std::net::TcpListener::bind("127.0.0.2:0") {
            let qport = quiet.local_addr().unwrap().port();
            assert!(super::ssh_sweep(&[ip("127.0.0.2")], &[qport]).is_empty());
        }
    }

    #[test]
    fn server_key_must_match_before_login() {
        use russh::client::Handler;
        use russh::keys::{ssh_key::public::{Ed25519PublicKey, KeyData}, HashAlg, PublicKey, PublicKeyOrCertificate};
        let key = PublicKey::new(KeyData::Ed25519(Ed25519PublicKey([7; 32])), "");
        let pin = key.fingerprint(HashAlg::Sha256).to_string();
        let offered = PublicKeyOrCertificate::from(key);
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        for (expected, accepted) in [("", true), ("SHA256:wrong", false), (pin.as_str(), true)] {
            let mut verifier = super::Client { expected: expected.into(), rejection: Default::default(), seen: Default::default() };
            assert_eq!(rt.block_on(verifier.check_server_key(&offered)).unwrap(), accepted);
            assert_eq!(verifier.rejection.get().is_none(), accepted);
            assert_eq!(verifier.seen.get(), Some(&pin)); // always shown
        }
        assert_eq!(super::explain(&format!("{} x", super::KEY_MISMATCH)).0, 17);
    }
    /// Every child process goes through system_cmd (no console) or is the GUI's own job run, which sets the flag itself.
    #[cfg(windows)]
    #[test]
    fn no_child_flashes_a_console() {
        let (main, gui, radxa) = (include_str!("main.rs"), include_str!("gui.rs"), include_str!("radxa.rs"));
        let n = |s: &str| s.matches(concat!("Command", "::new(")).count();
        // include_str! reads the full source: 1 Windows Command::new (system_cmd) + 5 macOS-only
        // (arp, ifconfig, sw_vers, caffeinate, system_cmd fallback) inside #[cfg(not(windows))] blocks; gui.rs: the job itself + a macOS-only test
        assert_eq!((n(main), n(gui), n(radxa)), (6, 2, 0), "a new Command::new: use system_cmd or set CREATE_NO_WINDOW");
        assert!(gui.contains("cmd.creation_flags(CREATE_NO_WINDOW)"));
        assert_eq!(super::system_cmd(r"System32\arp.exe").get_program().to_string_lossy().to_lowercase(),
            format!(r"{}\system32\arp.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).to_lowercase());
    }


    #[test]
    fn df_parse() {
        assert_eq!(parse_df_avail("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/hd0t178 2048000 900000 1148000 44% /var\n"), Some(1148000));
        assert_eq!(parse_df_avail("Filesystem 1k-blocks Used Available Capacity Mounted on\n/dev/a-very-long-name\n  2048000 900000 1148000 44% /var\n"), Some(1148000));
        assert_eq!(parse_df_avail("df: not found"), None);
        assert_eq!(parse_df_avail(""), None);
    }

    #[test]
    fn android_hints() {
        let ve = "AA_STEP Android Auto: version exchange";
        assert!(android_hint(ve, "state=connecting", 0).unwrap().contains("Add new cars"));
        assert!(android_hint(&format!("{ve}\nAA_STEP Android Auto: TLS handshake"), "", 0).unwrap().contains("date and time"));
        assert!(android_hint(&format!("{ve}\nAA_STEP ready"), "state=replug_required", 9).is_none());
        assert!(android_hint(ve, "", 5).unwrap().contains("USB errors"));
        assert!(android_hint("", "state=unsupported_device", 0).unwrap().contains("USB sticks"));
        assert!(android_hint("[AASession] Protocol refused: 1.6 status=1", "", 0).unwrap().contains("update Android Auto"));
        assert!(android_hint("", "state=replug_required", 0).unwrap().contains("three times"));
        assert!(android_hint("", "state=connecting", 0).is_none());
    }

    #[test]
    fn iphone_hints() {
        assert!(iphone_hint("usb: x\niap2: power: the iPhone may draw 1000 mA\nusb: the iPhone was unplugged", 0).unwrap().contains("Limit supplied power"));
        assert!(iphone_hint("power: the iPhone may draw 1000 mA\nairplay: auth-setup\nusb: the iPhone was unplugged", 0).is_none());
        assert!(iphone_hint("lockdown: no answer", 0).unwrap().contains("cable"));
        assert!(iphone_hint("", 5).unwrap().contains("cable"));
        assert!(iphone_hint("usb: no CarPlay configuration (multiplexor + NCM) after the request", 0).unwrap().contains("Screen Time"));
        assert!(iphone_hint("Tap Trust on the iPhone", 0).unwrap().contains("Trust"));
        assert!(iphone_hint("Tap Trust on the iPhone\niap2: authentication succeeded", 0).is_none());
    }

    #[test]
    fn knob_hint_one_fix_line_per_controller_problem() {
        let k = |l: &str| knob_hint(l).unwrap_or("");
        assert!(knob_hint("[MOST] opening X.DSYSMOSTServer 4.3\n[Knob] t=30s link=up forwarded=1").is_none());
        assert!(knob_hint("").is_none());
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[Knob] t=30s link=detached").contains("click Fix iDrive controller"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[Knob] t=30s link=detached").contains("MEDIA"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.3\n[Knob] t=30s link=detached").contains("reboot the head unit once"));
        assert!(k("[MOST] opening X.DSYSMOSTServer 4.4\n[MOST] DSI open FAILED: no MOST messages").contains("could not open"));
        assert!(k("[MOST] registered: clientId=0 deviceId=0x0000  (REGISTRATION REFUSED)\n[Knob] t=30s link=detached").contains("another add-on"));
    }
    use super::*;

    #[test]
    fn cksum_matches_posix_tool() {
        assert_eq!(posix_cksum(b"123456789"), 930766865); // printf 123456789 | cksum
        assert_eq!(posix_cksum(b""), 4294967295);
        let big: Vec<u8> = (0..70000u32).map(|i| (i * 7) as u8).collect();
        assert_ne!(posix_cksum(&big), posix_cksum(&big[1..]));
    }

    #[test]
    fn paths_outside_our_folders_are_refused() {
        assert!(safe_path(&format!("{RT_DIR}/slot-a/boot.sh")));
        assert!(safe_path(&format!("{PLUGIN_DIR}/libNbtAndroidAuto.so")));
        for bad in [
            "/etc/passwd".to_string(),
            format!("{RT_DIR}/../../../../etc"),
            format!("{RT_DIR}/./x"),
            format!("{RT_DIR}/a b"),
            format!("{RT_DIR}/x'; rm -rf /'"),
            format!("{RT_DIR}/$(reboot)"),
            format!("{RT_DIR}/`reboot`"),
            format!("{RT_DIR}/*"),
            format!("{RT_DIR}//x"),
            format!("{RT_DIR}X/evil"),
            format!("{RT_DIR}/"),
            "/".to_string(),
        ] {
            assert!(!safe_path(&bad), "{bad}");
            assert!(q(&bad).is_err());
        }
        assert!(safe_read_path(SLOT_INFO) && safe_read_path(&format!("{NATIVE_DIR}/knob.log")));
        let dead = "[MOST] opening MOSTSubSystemIntel.DSYSMOSTServer 4.4\n[Knob] t=30s link=detached forwarded=0 dropped=0\n";
        assert_eq!(knob_state(dead), Some(("[MOST] opening MOSTSubSystemIntel.DSYSMOSTServer 4.4".into(), "detached".into())));
        assert_eq!(knob_state("[MOST] opening X 4.3\n[MOST] link up\n[Knob] link=up forwarded=137\n").map(|k| k.1), Some("up".into()));
        assert_eq!(knob_state("[MOST] opening X 4.4\n[MOST] send: link not up\n").map(|k| k.1), Some("detached".into()));
        assert_eq!(knob_state("nothing"), None);
        assert!(!safe_read_path("/fs/ram3/other") && !safe_read_path(&format!("{NATIVE_DIR}/../x")));
    }

    #[test]
    fn cksum_output_parses() {
        let m = parse_cksum(b"930766865 9 /var/opt/x\ngarbage\n1 2\n");
        assert_eq!(m.get("/var/opt/x"), Some(&(930766865, 9)));
        assert_eq!(m.len(), 1);
        // QNX: "%10lu %10lu %s"
        let q = parse_cksum(b" 930766865          9 /var/opt/x\n");
        assert_eq!(q.get("/var/opt/x"), Some(&(930766865, 9)));
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn options_parse() {
        let o = parse(vec!["check".into(), "--port".into(), "31".into(), "--slot".into(), "B".into()], PathBuf::new()).unwrap();
        assert_eq!((o.action.as_str(), o.port, o.slot), ("check", 31, Some('b')));
    }

    #[test]
    fn cable_from_arp() {
        #[cfg(windows)]
        {
            let up = "Interface: 192.168.1.5 --- 0x5\n  192.168.1.1  aa-bb  dynamic\n\nInterface: 169.254.20.7 --- 0x9\n  Internet Address  Physical\n  169.254.12.40  00-01  dynamic\n  169.254.255.255  ff-ff  static\n";
            assert!(arp_cable(up));
            let alone = "Interface: 169.254.20.7 --- 0x9\n  169.254.255.255  ff-ff  static\n  224.0.0.22  01-00  static\n";
            assert!(!arp_cable(alone));
            assert!(!arp_cable("Interface: 192.168.1.5 --- 0x5\n  169.254.1.1  aa  dynamic\n"));
            let only = enet_arp(up, &[]);
            assert!(only.contains("169.254.12.40") && !only.contains("192.168"));
            let fr = "Interface : 169.254.20.7 --- 0x9\n  Adresse Internet  Adresse physique\n  169.254.12.255  00-01  dynamique\n  169.254.255.255  ff  statique\n";
            assert_eq!(arp_neighbours(fr, &[]), vec!["169.254.12.255"]);
            let wifi = "Interface: 192.168.16.5 --- 0x7\n  192.168.16.216  aa  dynamic\n  192.168.16.229  bb  dynamic\n  192.168.16.255  ff  static\n  224.0.0.22  01  static\n";
            assert!(arp_neighbours(wifi, &[]).is_empty());
            assert_eq!(arp_neighbours(wifi, &["192.168.16.5".parse().unwrap()]), vec!["192.168.16.216", "192.168.16.229"]);
            assert!(enet_arp(wifi, &["192.168.16.5".parse().unwrap()]).contains("192.168.16.229"));
        }
        #[cfg(not(windows))]
        {
            let up = "? (169.254.12.40) at 00:01:02:03:04:05 on en0 ifscope [ethernet]\n? (169.254.255.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n";
            assert!(arp_cable(up));
            let alone = "? (169.254.255.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n";
            assert!(!arp_cable(alone));
            let only = enet_arp(up, &[]);
            assert!(only.contains("169.254.12.40"));
            let wifi = "? (192.168.16.216) at aa:bb:cc:dd:ee:ff on en0 ifscope [ethernet]\n? (192.168.16.229) at aa:bb:cc:dd:ee:00 on en0 ifscope [ethernet]\n? (192.168.16.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n";
            assert!(arp_neighbours(wifi, &[]).is_empty());
            assert_eq!(arp_neighbours(wifi, &["192.168.16.5".parse().unwrap()]), vec!["192.168.16.216", "192.168.16.229"]);
            assert!(enet_arp(wifi, &["192.168.16.5".parse().unwrap()]).contains("192.168.16.229"));
        }
        assert!(parse(vec!["--slot".into(), "c".into()], PathBuf::new()).is_err());
        assert!(parse(vec!["--port".into()], PathBuf::new()).is_err());
        assert!(parse(vec!["--bogus".into()], PathBuf::new()).is_err());
    }

    #[test]
    fn laptop_addresses_and_discovery() {
        #[cfg(windows)]
        {
            let en = "Ethernet adapter Ethernet 2:\n   IPv4 Address. . . . . . . . . . . : 169.254.20.7(Preferred)\n   Subnet Mask . . : 255.255.0.0\n";
            let de = "   IPv4-Adresse  . . . . . . . . . . : 192.168.16.5(Bevorzugt)\n   IPv4-Adresse . . : 127.0.0.1\n";
            assert_eq!(local_ipv4s(en), vec!["169.254.20.7".parse::<Ipv4Addr>().unwrap()]);
            assert_eq!(local_ipv4s(de), vec!["192.168.16.5".parse::<Ipv4Addr>().unwrap()]);
        }
        #[cfg(not(windows))]
        {
            let en = "en0: flags=8863<UP> mtu 1500\n\tinet 169.254.20.7 netmask 0xffff0000 broadcast 169.254.255.255\n";
            assert_eq!(local_ipv4s(en), vec!["169.254.20.7".parse::<Ipv4Addr>().unwrap()]);
        }
        assert!(bmw_answer(b"\0\0\0\x32\0\x11DIAGADR10BMWMAC001A37BMWVINWBA3A5C50CF256985"));
        assert!(!bmw_answer(b"\0\0\0\0\0\x11") && !bmw_answer(b"hello there"));
        assert!(discover(&[], Duration::from_millis(50)).is_empty());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let c = connect_from(Ipv4Addr::LOCALHOST, &l.local_addr().unwrap(), Duration::from_secs(2)).unwrap();
        assert_eq!(c.local_addr().unwrap().ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn every_common_error_is_explained() {
        for e in ["No connection: no head unit answered on the ENET cable (looked at 169.254.199.99)", "Login failed: the head unit did not accept",
                  "Link lost (timeout: cat)", "SSH handshake failed: x", "Payload missing: the package could not be downloaded",
                  "Unsupported head unit: Cinemo NmeCmdLine (video decoder) not found.", "No gateway answered: ENET cable and ignition?",
                  "Read-back mismatch: /var/opt/x", "The HMI data directory is read-only: restart"] {
            assert_ne!(explain(e).0, 99, "{e}");
        }
        assert!(explain("No connection to the customer's car link at 10.0.0.2").0 == 70); // says it itself
        assert_eq!(explain("The old wireless CarPlay add-on does not stop. It no longer starts").0, 38);
        assert!(explain("No gateway answered: ENET cable and ignition?").1.contains("does not see the car"));
        assert_eq!(explain("something new").0, 99);
        // an installer still at work on the head unit: never "again" or "restart" under it
        for e in ["Link lost (timeout: x)\nThe installer goes on by itself on the head unit: wait 2 minutes, then click Check.",
                  "The link dropped while the head unit was installing. It finishes by itself: Link lost (x)"] {
            assert_eq!(explain(e).0, 28, "{e}");
        }
        // the laptop's and the stick's errors are not the head unit's
        assert_eq!((explain("Cannot write D:\\x: denied").0, explain("Cannot write /var/x (code 1): head unit storage full or read-only?").0), (41, 30));
        assert!(explain("x.bin is not an NBT software-update file. Nothing was copied.").0 == 40); // Open SSH: not the CIC hint
    }

    /// the app answers by itself: no text sends the person to someone, and the README lists every code
    #[test]
    fn no_error_sends_people_away_and_every_code_is_listed() {
        let src = [include_str!("main.rs"), include_str!("gui.rs"), include_str!("nbtevo.rs"), include_str!("evoaa.rs"), include_str!("entrynav2.rs"), include_str!("encarplay.rs"),
                   include_str!("extras.rs"), include_str!("wireless.rs"), include_str!("radxa.rs"), include_str!("sshopen.rs"), include_str!("cic.rs")].concat();
        for away in [["support", " at esysmax"].concat(), ["send", " the file"].concat(), ["send", " the zip"].concat(), ["Ask", " at {}"].concat(), ["ask for", " yours"].concat()] {
            assert!(!src.contains(&away), "{away}");
        }
        let main = include_str!("main.rs");
        let part = |a: &str, b: &str| { let s = &main[main.find(a).unwrap()..]; &s[..s.find(b).unwrap()] };
        let codes: std::collections::BTreeSet<&str> = [part("fn diagnose_connection(", "(r, code, verdict)"), part("fn explain(", "fn main()")].iter()
            .flat_map(|s| s.match_indices('(').filter_map(|(i, _)| s.get(i + 1..i + 5)).filter(|c| c.ends_with(", ") && c[..2].bytes().all(|b| b.is_ascii_digit())).map(|c| &c[..2])).collect();
        assert!(codes.len() > 30, "{codes:?}");
        for c in codes {
            assert!(include_str!("../README.md").contains(&format!("| E{c} |")), "E{c} is not in the README");
        }
    }

    #[test]
    fn hsfz_reset_frame() {
        assert_eq!(hsfz_frame(1, &[0xF4, 0x63, 0x11, 0x01]), vec![0, 0, 0, 4, 0, 1, 0xF4, 0x63, 0x11, 0x01]);
    }

    #[cfg(not(windows))]
    #[test]
    fn local_ipv4s_macos_ifconfig() {
        let text = "en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500\n\
            \tinet 169.254.12.34 netmask 0xffff0000 broadcast 169.254.255.255\n\
            \tinet6 fe80::1 prefixlen 64 scopeid 0x4\n\
            lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384\n\
            \tinet 127.0.0.1 netmask 0xff000000\n";
        let ips = local_ipv4s(text);
        assert_eq!(ips, vec!["169.254.12.34".parse::<Ipv4Addr>().unwrap()]);
    }

    #[cfg(not(windows))]
    #[test]
    fn arp_macos_ip_parsing() {
        assert_eq!(arp_macos_ip("? (169.254.1.2) at a0:b1:c2:d3:e4:f5 on en0 ifscope [ethernet]"),
            Some("169.254.1.2".parse::<Ipv4Addr>().unwrap()));
        assert_eq!(arp_macos_ip("? (169.254.255.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]"),
            Some("169.254.255.255".parse::<Ipv4Addr>().unwrap()));
        assert_eq!(arp_macos_ip("not an arp line"), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn arp_neighbours_macos_format() {
        let text = "? (169.254.1.2) at a0:b1:c2:d3:e4:f5 on en0 ifscope [ethernet]\n\
            ? (169.254.255.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n\
            ? (192.168.1.1) at b0:c1:d2:e3:f4:05 on en1 ifscope [ethernet]\n";
        let neighbours = arp_neighbours(text, &[]);
        assert_eq!(neighbours, vec!["169.254.1.2".to_string()]);
    }

    #[cfg(not(windows))]
    #[test]
    fn system_cmd_maps_curl() {
        assert_eq!(system_cmd(r"System32\curl.exe").get_program(), "curl");
    }

    #[cfg(not(windows))]
    #[test]
    fn system_cmd_maps_explorer_to_open() {
        let cmd = system_cmd("explorer.exe");
        assert_eq!(cmd.get_program(), "open");
    }

    #[cfg(not(windows))]
    #[test]
    fn system_cmd_maps_notepad_to_open() {
        let cmd = system_cmd(r"System32\notepad.exe");
        assert_eq!(cmd.get_program(), "open");
    }
}
