// NBT CarPlay - the click window: double-click the exe without arguments. Each button runs this same exe as the command line
// tool (hidden, --yes) and shows its output, so the window and PowerShell do exactly the same thing.
use eframe::egui::{self, Color32, RichText};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GREEN: Color32 = Color32::from_rgb(70, 190, 110);
const RED: Color32 = Color32::from_rgb(230, 80, 80);
const BLUE: Color32 = Color32::from_rgb(28, 105, 212);
const ORANGE: Color32 = Color32::from_rgb(235, 150, 60);

const TITLE: &str = "NBT CarPlay";
const ESYSMAX: &str = "https://esysmax.com";
const UPSTREAM: &str = "https://github.com/valinet/nbt-aacp";
const BASED_ON: &str = "Based on nbt-android-auto by JayJay3071, Valentin Radu, nanaisu";
/// The upstream notices, shown in full and unmodified on the About page (the permission's condition 3).
const REQUIRED_NOTICES: &str = "Required Notice: Copyright (c) 2026 the NBT Android Auto contributors\n\n\
Required Notice: Copyright (c) 2026 Valentin Radu <valentin.radu@valinet.ro>\n\n\
Required Notice: Copyright (c) 2026 JayJay3071 and the NBT Android Auto contributors\n\n\
Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)";
const PERMISSION: &str = include_str!("../notices/PERMISSION-valinet-binary-releases.txt");
const AMBER: Color32 = Color32::from_rgb(230, 170, 60);
const ENTRYNAV2: &str = "https://github.com/Jiraiya43/EntryNav2-Android-Auto";
const ENCARPLAY: &str = "https://github.com/oguzkarcan/EntryNav2-CarPlay";
const NBTEVO: &str = "https://github.com/st1ng/nbtevo-carplay-advanced";
const NBTAAD: &str = "https://github.com/Sq00ky/Supra-iDrive6-Android-Auto";
const HUDPLUS: &str = "https://github.com/LeongKY/HUD-Plus";
const MYNBT: &str = "https://github.com/Kammelleon/myNBT-iD4-Apps";
const ID6APPS: &str = "https://github.com/CalgonDD/Custom-ID6-Apps";
const ADAPTER_CIC: &str = "https://www.tp-link.com/us/home-networking/usb-adapter/archer-t2ub-nano/";
const ADAPTER: &str = "https://www.tp-link.com/us/home-networking/usb-adapter/archer-t3u-nano/";
const BAVSSH: &str = "https://ssh.bavarian-aa.uk/";
const ENAPPS: &str = "https://github.com/CallMeLewis/EntryNav-Apps";
/// where to find esysmax.com: shown first on About
const SOCIAL: [(&str, &str); 4] = [
    ("YouTube @Esysmax", "https://www.youtube.com/@Esysmax"),
    ("Instagram @esysmax", "https://www.instagram.com/esysmax/"),
    ("TikTok @esysmax", "https://www.tiktok.com/@esysmax"),
    ("Questions: Telegram group", "https://t.me/Esysmaxchat"),
];

/// the full step-by-step film (not a Short): the big button on About
const HOWTO_VIDEO: &str = "https://youtu.be/7GiHl3l1mt8";
/// someone does it for the user, remotely: KDR Coding (the owner's coding service)
const DONE_FOR_YOU: &str = "https://links.kdrcoding.com/";

/// The window icon (neutral, drawn for this app), 64 x 64 RGBA (made from the .ico by build.rs's helper, see icon/README).
fn icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../icon/icon-64.rgba").to_vec(), width: 64, height: 64 }
}

/// A link that opens in the browser; shows the address on hover.
fn link(ui: &mut egui::Ui, text: &str, url: &str) {
    if ui.link(text).on_hover_text(url).clicked() {
        let _ = crate::system_cmd("explorer.exe").arg(url).spawn();
    }
}

const UNCHANGED: &str = "Nothing was changed.";
const LIGHT_BLUE: Color32 = Color32::from_rgb(91, 156, 240); // text: readable on the dark page

/// Windows' own Segoe UI Semibold (set in `look`); the built-in font where it is missing
fn bold(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).strong().family(egui::FontFamily::Name("bold".into()))
}

/// the look of the window: dark always, Windows' own font, grey text that can be read
fn look(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals.weak_text_color = Some(Color32::from_gray(168));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    });
    let mut fonts = egui::FontDefinitions::default();
    let builtin = fonts.families[&egui::FontFamily::Proportional].clone(); // behind it: signs Segoe UI lacks
    let dir = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts");
    for (family, file) in [(egui::FontFamily::Proportional, "segoeui.ttf"), (egui::FontFamily::Name("bold".into()), "seguisb.ttf")] {
        let mut names = builtin.clone();
        if let Ok(data) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(file.into(), Arc::new(egui::FontData::from_owned(data)));
            names.insert(0, file.into());
        }
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
}

/// where the newest version is: GitHub sends this address on to .../releases/tag/v1.2.3
const LATEST: &str = "https://github.com/kdrcoding/bmw-headunit-carplay/releases/latest";

#[derive(Clone, PartialEq, Debug)]
enum Update { Looking, UpToDate, New(String), NoAnswer }

/// what GitHub's answer says about this version; any other page (a hotel's Wi-Fi login) is no answer
fn update_from(address: &str, mine: &str) -> Update {
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>().filter(|v| v.len() == 3);
    let Some(tag) = address.trim().strip_prefix(LATEST.trim_end_matches("latest")).and_then(|t| t.strip_prefix("tag/v")) else { return Update::NoAnswer };
    match (parts(tag), parts(mine)) {
        (Some(new), Some(old)) if new > old => Update::New(tag.to_string()),
        (Some(_), Some(_)) => Update::UpToDate,
        _ => Update::NoAnswer,
    }
}

/// Check for updates, and what came out of it
fn update_ui(ui: &mut egui::Ui, update: &Arc<Mutex<Update>>) {
    let now = update.lock().unwrap().clone();
    if let Update::New(v) = &now {
        link(ui, &format!("Version {v} is out: download it"), LATEST);
        return;
    }
    if ui.add_enabled(now != Update::Looking, egui::Button::new("Check for updates")).clicked() {
        look_for_update(update, ui.ctx());
    }
    ui.label(RichText::new(match now {
        Update::Looking => "Looking...",
        Update::NoAnswer => "No answer from GitHub: internet on?",
        _ => "You have the newest version.",
    }).weak().size(12.0));
}

/// asks GitHub in the background; only the page is asked for, nothing about this PC or the car is sent
fn look_for_update(to: &Arc<Mutex<Update>>, ctx: &egui::Context) {
    *to.lock().unwrap() = Update::Looking;
    let (to, ctx) = (to.clone(), ctx.clone());
    std::thread::spawn(move || {
        let address = crate::test_hook("NBT_TEST_LATEST").or_else(|| {
            let out = crate::system_cmd(r"System32\curl.exe").args(["-fsS", "-o", if cfg!(windows) { "NUL" } else { "/dev/null" }, "-w", "%{redirect_url}", "--connect-timeout", "8", "--max-time", "15", LATEST])
                .stdin(Stdio::null()).output().ok()?;
            String::from_utf8(out.stdout).ok()
        });
        *to.lock().unwrap() = update_from(&address.unwrap_or_default(), env!("CARGO_PKG_VERSION"));
        ctx.request_repaint();
    });
}

/// About: esysmax.com and where to find us first, then who made what, then the licences (nbt-android-auto's
/// notice, permission and source link stay open: its permission asks for them in full on the About screen).
fn about(ui: &mut egui::Ui, update: &Arc<Mutex<Update>>) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("NBT CarPlay {}", env!("CARGO_PKG_VERSION"))).strong().size(16.0));
                ui.label("free installer by");
                if ui.link(RichText::new("esysmax.com").size(16.0)).on_hover_text(ESYSMAX).clicked() {
                    let _ = crate::system_cmd("explorer.exe").arg(ESYSMAX).spawn();
                }
            });
            ui.horizontal_wrapped(|ui| {
                update_ui(ui, update);
            });
            ui.horizontal_wrapped(|ui| {
                let watch = egui::Button::new(RichText::new("Watch the full how-to video").strong().color(Color32::WHITE)).fill(BLUE).min_size(egui::vec2(220.0, 34.0));
                if ui.add(watch).on_hover_text(HOWTO_VIDEO).clicked() {
                    let _ = crate::system_cmd("explorer.exe").arg(HOWTO_VIDEO).spawn();
                }
                let done = egui::Button::new(RichText::new("Stuck? Have it done for you remotely").strong()).min_size(egui::vec2(220.0, 34.0));
                if ui.add(done).on_hover_text(DONE_FOR_YOU).clicked() {
                    let _ = crate::system_cmd("explorer.exe").arg(DONE_FOR_YOU).spawn();
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, (name, url)) in SOCIAL.iter().enumerate() {
                    if i > 0 {
                        ui.label("·");
                    }
                    link(ui, name, url);
                }
            });
            ui.label(RichText::new("Copyright (C) 2026 esysmax.com. Free for everyone, no licence or account needed. \
                GPL-3.0-only, NO WARRANTY; see LICENSE.").weak());
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Fixes and tools by esysmax").strong());
        ui.label("iDrive controller fix · BMW online services fix · Make SD card, Make it normal again · Wi-Fi list and one-click set-up for the Radxa · \
            Install for someone · Check, with a code and the next step for every error");
        ui.add_space(6.0);
        ui.label(RichText::new("Credits: what runs in the car is their work").strong());
        ui.label(RichText::new("This app only installs it, unchanged. If it helps you, give their projects a star on GitHub.").weak());
        egui::Grid::new("credits").num_columns(2).spacing([10.0, 3.0]).show(ui, |ui| {
            const EVO_SSH: &str = "https://github.com/Xayanix/nbt-evo-ssh-unlocker";
            for (unit, rows) in [
                ("NBT (iDrive 4)", &[
                    ("JayJay3071, Valentin Radu, nanaisu", "nbt-aacp: CarPlay, Android Auto, wireless", UPSTREAM),
                    ("Kammelleon", "myNBT iD4 Apps: gauges, timer, G-Force", MYNBT),
                    ("HU Tool's author", "NBT-SSH unlock file in Open SSH, with permission", ""),
                ][..]),
                ("NBT EVO (iDrive 5 / 6)", &[
                    ("st1ng", "CarPlay Advanced Settings", NBTEVO),
                    ("nanaisu", "NBT-AAD: Android Auto", NBTAAD),
                    ("Xayanix", "NBT-Evo SSH Unlocker, with permission", EVO_SSH),
                    ("Bavarian SSH Client's author", "Bavarian SSH Client (free)", BAVSSH),
                    ("LeongKY", "HUD Plus", HUDPLUS),
                    ("CalgonDD", "ID6 Apps", ID6APPS),
                ][..]),
                ("EntryNav2", &[
                    ("Jiraiya43", "EntryNav2-Android-Auto", ENTRYNAV2),
                    ("Oğuz Karcan", "EntryNav2-CarPlay", ENCARPLAY),
                    ("CallMeLewis", "EntryNav-Apps: BoostDeck, ShiftDeck, Codes", ENAPPS),
                ][..]),
                ("iDrive 7 / 8 (MGU)", &[
                    ("cauliflowermossgrape", "MGU-SSH, idrive7-apps", IDRIVE7_APPS),
                    ("Robert Nisipeanu, IterioDev", "mgu Store, Maps on cluster", MGU_STORE),
                ][..]),
                ("CIC (iDrive 3)", &[
                    ("josemalm32", "AAPlugin: Android Auto", crate::cic::PROJECT),
                    ("bmw-cic-mmi contributors", "CPPlugin: Apple CarPlay", crate::cic::CPL_PROJECT),
                ][..]),
            ] {
                ui.label(RichText::new(unit).color(AMBER).strong());
                ui.end_row();
                for (who, what, url) in rows {
                    ui.label(RichText::new(*who).strong());
                    if url.is_empty() {
                        ui.label(*what);
                    } else {
                        link(ui, what, url);
                    }
                    ui.end_row();
                }
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("Licences").strong());
        egui::CollapsingHeader::new("This installer: GPL-3.0-only").id_salt("lic-self").show(ui, |ui| {
            ui.label("This installer is free software under the GNU General Public License version 3 (GPL-3.0-only); its source \
                comes with it. The packages it installs are not part of it: the download carries each project's official release \
                unchanged in its packages folder (or the app downloads it), checks its sha256, and installs it exactly as \
                released, under the package's own licences (PolyForm Noncommercial License 1.0.0, with GPL-3.0-only parts; \
                see packages/README.txt). Free for everyone; no licence or account needed.");
        });
        egui::CollapsingHeader::new("EntryNav2 head units: Android Auto").id_salt("lic-0").show(ui, |ui| {
            ui.label(format!("On an EntryNav2 head unit this installer puts EntryNav2-Android-Auto {} by Jiraiya43 on it: the project's \
                official release archive (from the packages folder, or downloaded), checked against its sha256, installed exactly as released with the \
                project's own steps. It is under its own licence, the PolyForm Noncommercial License 1.0.0: \
                Copyright (c) 2026 Jiraiya43, free for any noncommercial use; commercial use is not allowed.", crate::entrynav2::VERSION));
            link(ui, ENTRYNAV2, ENTRYNAV2);
        });
        egui::CollapsingHeader::new("NBT EVO head units: CarPlay Advanced Settings").id_salt("lic-1").show(ui, |ui| {
            ui.label(format!("On an NBT EVO head unit this installer puts CarPlay Advanced Settings {} by st1ng on it (full-screen \
                CarPlay, knob and touchpad, directions in the cluster and HUD). It does not activate CarPlay: CarPlay must already \
                work in the car. It is the project's official release zip, downloaded and \
                checked against its sha256, sent unchanged and installed by the project's own installer. It is under its own \
                licence, the PolyForm Noncommercial License 1.0.0: Copyright 2026 nbtevo-carplay-advanced contributors, free for \
                any noncommercial use; commercial use is not allowed.", crate::nbtevo::VERSION));
            link(ui, NBTEVO, NBTEVO);
        });
        egui::CollapsingHeader::new("EntryNav2 head units: Apple CarPlay").id_salt("lic-2").show(ui, |ui| {
            ui.label(format!("When Apple CarPlay is picked for an EntryNav2, this installer puts EntryNav2-CarPlay {} by Oğuz Karcan \
                on it: the project's official release archive (from the packages folder, or downloaded), checked against its sha256, installed exactly as \
                released by the project's own installer (it backs up every file it changes; Uninstall puts them back). It is \
                under the GNU General Public License v3.0 or later, except platform files derived from EntryNav2-Android-Auto, \
                which stay under the PolyForm Noncommercial License 1.0.0: not for commercial use as a whole.\n\
                Required Notice: Copyright (c) 2026 Oğuz Karcan - EntryNav2-CarPlay\n\
                Required Notice: Copyright (c) 2026 Jiraiya43 - EntryNav2 (EntryEvo) Android Auto", crate::encarplay::VERSION));
            link(ui, ENCARPLAY, ENCARPLAY);
        });
        egui::CollapsingHeader::new("NBT EVO head units: Android Auto").id_salt("lic-3").show(ui, |ui| {
            ui.label(format!("When Android Auto is picked for an NBT EVO, this installer puts NBT-AAD {} by nanaisu on it: the project's \
                official release package, downloaded from its GitHub release and checked against its sha256 and its own file list, \
                sent unchanged and installed with the steps of the project's install guide (Uninstall takes it off and puts the \
                firewall back as it was). It uses CarPlay's Wi-Fi, so CarPlay must already work in the car. NBT-AAD is free of \
                charge; it is under the PolyForm Noncommercial License 1.0.0 (https://polyformproject.org/licenses/noncommercial/1.0.0): \
                not for commercial use, never sold or bundled with anything sold.\n\
                Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)", crate::evoaa::VERSION));
            link(ui, NBTAAD, NBTAAD);
        });
        egui::CollapsingHeader::new("CIC head units: Android Auto").id_salt("lic-4").show(ui, |ui| {
            ui.label(format!("The CIC page puts AAPlugin {} or {} by josemalm32 on a USB stick: the project's official release zip, downloaded \
                from its GitHub release and checked against its sha256, every file copied unchanged; the CIC installs it by itself. \
                The certificate and key inside that zip are not the project's and not ours: they are never copied, kept or used. \
                Android Auto needs the user's own head-unit certificate. AAPlugin is under the PolyForm Noncommercial License 1.0.0: \
                free for any noncommercial use; selling it, or devices or installation services with it, needs josemalm32's written \
                permission. It includes mbed TLS (Apache License 2.0).\n\
                Required Notice: Copyright (c) 2026 josemalm32 (https://github.com/josemalm32)", crate::cic::VERSION, crate::cic::NEW_VERSION));
            link(ui, crate::cic::PROJECT, crate::cic::PROJECT);
        });
        egui::CollapsingHeader::new("CIC head units: Apple CarPlay").id_salt("lic-5").show(ui, |ui| {
            ui.label(format!("With Apple CarPlay picked, the CIC page puts CarPlay {} from bmw-cic-mmi on the USB stick: the project's \
                official release zip, downloaded from its GitHub release and checked against its sha256, every file copied unchanged. \
                CarPlay needs the user's own MFi identity; this app has none and never gives one. CPPlugin, libcicplay and the c64avc \
                decoder are under the GNU GPL v3.0; its cicaalive and dspload come from AAPlugin and stay under the PolyForm \
                Noncommercial License 1.0.0 (Required Notice: Copyright (c) 2026 josemalm32). The release's NOTICE lists mbed TLS, lwIP \
                and its other parts.\n\
                Copyright (C) 2026 CPL-CIC_Plugin contributors", crate::cic::CPL_VERSION));
            link(ui, crate::cic::CPL_PROJECT, crate::cic::CPL_PROJECT);
        });
        egui::CollapsingHeader::new("More apps from other authors").id_salt("lic-more").show(ui, |ui| {
            ui.label(format!("HUD Plus {} by LeongKY (NBT EVO): the official release zip, checked against its sha256, installed by the \
                release's own head-unit script, every file unchanged. MIT License; its menu plugin (libHUDPlus.so) is under the PolyForm \
                Noncommercial License 1.0.0: not for commercial use.\n\
                Required Notice: Copyright 2026 nbtevo-carplay-advanced contributors\n\
                Required Notice: Copyright (c) 2026 nanaisu - NBT-AAD (https://github.com/Sq00ky/Supra-iDrive6-Android-Auto)\n\
                myNBT Apps Manager {} by Kammelleon (NBT): the official release, checked against its sha256 and opened unchanged; it \
                installs the apps itself. GPL-3.0, with a PolyForm Noncommercial part (Required Notice: Copyright (c) 2026 nanaisu - \
                NBT-AAD): not for commercial use as a whole.\n\
                ID6 Apps {} by CalgonDD (NBT EVO): its own installer, the official release, checked against its sha256 and opened \
                unchanged; it installs the apps itself. PolyForm Strict License 1.0.0: free for personal use, never sold, copied on \
                or installed for payment. Required Notice: Copyright (c) 2026 CalgonDD (https://github.com/CalgonDD/Custom-ID6-Apps)\n\
                BoostDeck, ShiftDeck and Engine Fault Codes {} by CallMeLewis (EntryNav-Apps, EntryNav2): each its official release \
                archive, checked against its sha256 and installed unchanged by its own setup.sh. MIT License.\n\
                mgu Store by Robert Nisipeanu and IterioDev (iDrive 7 / 8): its own installer ({}), the official release, checked \
                against its sha256 and opened unchanged in a window of its own; the Store then installs every app on the car itself, \
                from its authors' own sources (idrive7-apps by cauliflowermossgrape, MIT; idrive-apps by Robert Nisipeanu, \
                GPL-3.0-or-later; car-apps by IterioDev; idrive7-system-monitor by hexlay). mgu Store: GPL-3.0-or-later.\n\
                Bavarian SSH Client {} by its author (ssh.bavarian-aa.uk, NBT EVO): the official download, checked against the \
                sha256 on its page and opened unchanged. Free software: its author does not allow selling it or bundling it \
                with anything sold.\n\
                MGU-SSH {} by cauliflowermossgrape (idrive7-8-ssh-root, iDrive 7 / 8): its official release, checked against its \
                sha256 and opened unchanged; it turns root SSH on itself. The Unlicense (public domain).",
                crate::extras::HUD_VERSION, crate::extras::MYNBT_VERSION, crate::extras::ID6_VERSION, crate::extras::EN_VERSION, crate::extras::MGU_VERSION,
                crate::extras::BAV_SSH_VERSION, crate::extras::MGU_SSH_VERSION));
            for u in [HUDPLUS, MYNBT, ID6APPS, ENAPPS, MGU_STORE, IDRIVE7_APPS, BAVSSH] {
                link(ui, u, u);
            }
        });
        ui.add_space(8.0);
        ui.label(RichText::new("nbt-android-auto: notices and permission (in full, as its licence asks)").strong());
        ui.label(BASED_ON);
        ui.label("Source of the CarPlay package (GPL-3.0-only parts):");
        link(ui, UPSTREAM, UPSTREAM);
        ui.add(egui::Label::new(RichText::new(REQUIRED_NOTICES).monospace().size(12.0)).wrap());
        ui.add_space(6.0);
        ui.label(RichText::new("Additional Permission for Binary Releases (full text)").strong());
        ui.add(egui::Label::new(RichText::new(PERMISSION).monospace().size(12.0)).wrap());
    });
}

#[derive(Default)]
struct Shared {
    log: String,
    action: &'static str,
    running: bool,
    stop: bool, // Stop clicked: the card is not written further
    code: Option<i32>,
    car: Option<(String, u16)>, // head unit seen on the cable
    searched: bool,             // at least one search finished
    remote: Option<(String, u16, String)>, // remote install: the customer's car link (address, port, code)
    bad_code: bool,             // the car link refused the code
    cable: bool,                // nothing opened SSH, but the car answers on the ENET cable
    adapter: Option<std::net::Ipv4Addr>, // ... through a Wi-Fi ENET adapter or a router: the laptop's address from it
    incomplete_link: bool,
    job_car: Option<(String, u16)>, // the head unit the last job ran on: its kind is shown only while that one is connected
    packages: Option<usize>, // app packages on this laptop, checked (None: still looking)
}

/// every app's package onto this laptop while it has internet, so Install works in the car without; again every
/// minute until all are here (the laptop may go online later)
fn keep_packages(s: Arc<Mutex<Shared>>, ctx: egui::Context, dir: PathBuf) {
    std::thread::spawn(move || loop {
        let n = crate::prefetch(&dir);
        s.lock().unwrap().packages = Some(n);
        ctx.request_repaint();
        if n == crate::ALL_PACKAGES.len() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
}

/// "100.101.102.103" or "host:port" (the car link listens on 2222 unless told otherwise)
fn remote_target(addr: &str, code: &str) -> Option<(String, u16, String)> {
    let (a, c) = (addr.trim(), code.trim());
    if a.is_empty() || a.contains(char::is_whitespace) || c.len() != 6 || !c.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, p) = match a.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (a.to_string(), 2222),
    };
    if h.is_empty() || p == 0 { return None; }
    Some((h, p, c.to_string()))
}

struct App {
    update: Arc<Mutex<Update>>, // is a newer version out
    exe_dir: PathBuf,
    password: String,
    host_key: String,
    radxa_key: String,
    remember: bool,
    stick: (String, u32), // the stick an erase button named on its first click
    confirm: Option<&'static str>, // uninstall / reboot wait for a second click
    close_warned: bool,
    show_wifi_pw: bool,
    wifi_auto: bool, // the Radxa gets the Wi-Fi this laptop is on
    wifi_read: Option<std::sync::mpsc::Receiver<(Result<(String, String), String>, Vec<(String, String)>)>>, // being read
    wifi_saved: Vec<(String, String)>, // the Wi-Fis Windows knows, to pick from: no typing
    wifi_note: Option<String>, // why it could not be used
    card: Result<String, String>, // the SD card the next click erases, or why there is none
    show_password: bool,
    auto: Option<&'static str>, // NBT_GUI_TEST: click this button by itself, close when done (tests only)
    tab: u8, // the page: 0 the head unit in `group`, 1 NBT Wireless (Radxa), 2 About, 3 NBT Open SSH, 4 CIC, 5 Install for someone
    wifi: String,
    wifi_pw: String,
    remote_addr: String, // remote install: the customer's VPN address and the code their car-link window shows
    remote_code: String,
    s: Arc<Mutex<Shared>>,
    shot: Option<(PathBuf, bool, std::time::Instant)>, // NBT_GUI_SHOT: picture of the window (tests only): file, Remote install open, start
    shot_sent: bool,
    en_carplay: bool, // EntryNav2: install Apple CarPlay instead of Android Auto
    evo_aa: bool, // NBT EVO: Android Auto instead of CarPlay Advanced Settings
    unlock_file: String, // Open SSH: the user's own unlock file (empty = the built-in one)
    cic_cert: String, // CIC: the user's own Android Auto head-unit certificate (PEM)
    cic_pkey: String, // CIC: its private key (PEM)
    cic_update: bool, // CIC: CarPlay is on the car already
    cic_rhd: bool, // CIC CarPlay: a right-hand-drive car
    cic_new: bool, // CIC Android Auto: AAPlugin's newest release
    cic_carplay: bool, // CIC: Apple CarPlay (bmw-cic-mmi, the user's MFi identity) instead of Android Auto
    app_for: Option<Unit>, // the Apps list: the next install / uninstall is for this kind of head unit only
    app_id: Option<&'static str>, // the Apps list: one of the more apps (extras.rs) for the next install / uninstall
    group: Unit, // the Apps list shows this head unit's apps
    seen_unit: Option<Unit>, // the head unit the last Check found: the list follows it once
    unlock_then: Option<&'static AppEntry>, // Install on an NBT with SSH closed: open it with the stick, then this app
}

/// Install on a closed NBT, one flow: the stick's SSH (port 31) seen -> Make SSH permanent -> Install (also when the
/// permanent step could not be stored: Install works on port 31). SSH already on port 22 -> Install at once.
fn unlock_step(port: Option<u16>, running: bool, last: &str, done: bool) -> Option<&'static str> {
    match (running, port, last, done) {
        (true, ..) => None,
        (false, _, "ssh-open", true) => Some("install"),
        (false, Some(22), ..) => Some("install"),
        (false, Some(31), l, _) if l != "ssh-open" => Some("ssh-open"),
        _ => None,
    }
}

/// the password the command line tool would use first: password.txt, else the first line of known-passwords.txt
fn saved_password(dir: &PathBuf) -> String {
    ["password.txt", "known-passwords.txt"]
        .iter()
        .flat_map(|f| std::fs::read_to_string(dir.join(f)).unwrap_or_default().lines().map(|l| l.trim().to_string()).collect::<Vec<_>>())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or_default()
}

/// a round status light (drawn: the built-in font has no bullet glyph)
fn dot(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 6.0, c);
}

/// one more line for Details; a percentage takes the place of the one before it
fn push_line(log: &mut String, line: &str) {
    if line.starts_with("  card ") {
        let at = log.trim_end_matches('\n').rfind('\n').map_or(0, |i| i + 1);
        if log[at..].starts_with("  card ") {
            log.truncate(at);
        }
    }
    log.push_str(line);
    log.push('\n');
}

/// install progress from the tool's own lines: "Package X, N files" then one "write"/"same" line per file
fn progress(log: &str) -> Option<f32> {
    // Make SD card: "  card Writing 35%"
    if let Some(l) = log.lines().last().and_then(|l| l.strip_prefix("  card ")) {
        return l.rsplit(' ').next()?.strip_suffix('%')?.parse::<f32>().ok().map(|p| (p / 100.0).min(1.0));
    }
    let total: f32 = log.lines().find_map(|l| l.strip_prefix("Package ")?.rsplit_once(", ")?.1.strip_suffix(" files")?.parse().ok())?;
    let done = log.lines().filter(|l| l.starts_with("  write ") || l.starts_with("  same ")).count() as f32;
    Some((done / total.max(1.0)).min(1.0))
}

/// look for the head unit every few seconds while nothing runs (a TCP hello on 22/31, nothing written)
fn watch_car(s: Arc<Mutex<Shared>>, ctx: egui::Context) {
    std::thread::spawn(move || loop {
        let (paused, remote) = { let g = s.lock().unwrap(); (g.running || g.incomplete_link, g.remote.clone()) };
        if !paused {
            let mut bad_code = false;
            let found = if let Some((h, p, code)) = &remote {
                match crate::hello_code(h, *p, Some(code)) {
                    Some(b) if &b == b"SSH-" => Some((h.clone(), *p)),
                    Some(b) => { bad_code = &b == b"NBTL"; None }
                    None => None,
                }
            } else {
                let hosts = crate::car_hosts(); // NBT / NBT EVO address, the EntryNav2 one, then the cable's neighbours
                hosts.iter().find_map(|h| [22u16, 31].into_iter().find(|&p| crate::ssh_answers(h, p)).map(|p| (h.clone(), p)))
            };
            let cable = found.is_none() && remote.is_none() && crate::cable_up();
            let adapter = if cable { crate::adapter_address() } else { None };
            let mut g = s.lock().unwrap();
            if !g.running && !g.incomplete_link && g.remote == remote {
                g.cable = cable;
                g.adapter = adapter;
                g.bad_code = bad_code;
                // unplugged or another car: the last job's head unit kind is not this one's any more
                if found.is_none() || found != g.car {
                    g.job_car = None;
                }
                g.car = found;
                g.searched = true;
            }
            drop(g);
            ctx.request_repaint();
        }
        let found = s.lock().unwrap().car.is_some();
        std::thread::sleep(Duration::from_secs(if found { 10 } else { 3 }));
    });
}

impl App {
    fn start(&mut self, action: &'static str, ctx: &egui::Context) {
        self.card = Ok(String::new());
        self.confirm = None;
        let app_for = self.app_for.take(); // one job only: a later Check or Reboot is for any head unit
        let app_id = self.app_id.take();
        let (en_carplay, evo_aa) = (std::mem::take(&mut self.en_carplay), std::mem::take(&mut self.evo_aa)); // one job only too
        let radxa = action.starts_with("radxa");
        let remote = remote_target(&self.remote_addr, &self.remote_code);
        let stick = action.starts_with("cic") || matches!(action, "ssh-stick" | "stick-normal" | "off-stick");
        if !radxa && !stick && remote.is_none() && self.link_requested() { return; }
        let car = {
            let mut g = self.s.lock().unwrap();
            if g.running {
                return; // one job at a time
            }
            g.log.clear();
            g.action = action;
            g.running = true;
            g.stop = false;
            g.code = None;
            if g.remote == remote { g.car.clone() } else { None }
        };
        let car = match (&remote, car) {
            (Some((h, p, _)), _) => Some((h.clone(), *p)), // always the car link: its own error text if it does not answer
            (None, c) => c,
        };
        self.s.lock().unwrap().job_car = car.clone();
        let fallback_name = if cfg!(windows) { "NBT-CarPlay.exe" } else { "nbt-carplay" };
        let mut cmd = Command::new(std::env::current_exe().unwrap_or_else(|_| self.exe_dir.join(fallback_name)));
        cmd.arg(action).arg("--yes");
        let app_job = matches!(action, "install" | "uninstall");
        if en_carplay && app_job {
            cmd.arg("--carplay"); // only an EntryNav2 reads it
        }
        if evo_aa && app_job {
            cmd.arg("--android-auto"); // only an NBT EVO reads it
        }
        if let (Some((h, p)), false) = (car, radxa) {
            cmd.args(["--host", &h, "--port", &p.to_string()]); // already found: no second search
        }
        if radxa {
            // a Radxa at a fixed address (tests, or a board the search cannot see)
            if let Ok(h) = std::env::var("NBT_RADXA_HOST") {
                cmd.args(["--host", &h, "--port", &std::env::var("NBT_RADXA_PORT").unwrap_or_else(|_| "22".into())]);
            }
        }
        if let Some(u) = app_for.filter(|_| matches!(action, "install" | "uninstall")) {
            cmd.args(["--for", u.arg()]); // the job refuses another kind of head unit before sending anything
        }
        if let Some(a) = app_id.filter(|_| matches!(action, "install" | "uninstall")) {
            cmd.args(["--app", a]);
        }
        if action == "ssh-stick" {
            cmd.arg("--format"); // the app makes the stick ready (erases it, FAT32); the button asked twice first
            if !self.unlock_file.trim().is_empty() {
                cmd.args(["--file", self.unlock_file.trim().trim_matches('"')]);
            }
        }
        if matches!(action, "cic-stick" | "cic-result") && self.cic_carplay {
            cmd.arg("--carplay");
            if action == "cic-stick" && self.cic_rhd {
                cmd.arg("--rhd");
            }
        }
        if action == "cic-stick" && !self.cic_carplay && self.cic_new {
            cmd.arg("--newest");
        }
        if matches!(action, "cic-remove" | "cic-update") {
            cmd.arg("--format"); // the button asked twice first
        }
        if action == "cic-stick" {
            cmd.arg("--format"); // the button asked twice first
            // only the boxes filled in: one of the two alone gets the job's own "give both files" answer
            if !self.cic_cert.trim().is_empty() {
                cmd.args(["--cert", self.cic_cert.trim().trim_matches('"')]);
            }
            if !self.cic_pkey.trim().is_empty() {
                cmd.args(["--key", self.cic_pkey.trim().trim_matches('"')]);
            }
        }
        if matches!(action, "radxa-make" | "stick-normal") {
            cmd.arg("--format"); // the button asked twice first
        }
        if matches!(action, "radxa-sd" | "radxa-make") {
            cmd.args(["--wifi", self.wifi.trim()]).env("NBT_WIFI_PASSWORD", &self.wifi_pw);
        }
        cmd.current_dir(&self.exe_dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if !self.password.is_empty() && !radxa {
            cmd.env("NBT_PASSWORD", &self.password);
        }
        // an SSH key given is checked before the password is sent; none: the job takes the head unit's and shows it
        let key = if radxa { self.radxa_key.trim() } else { self.host_key.trim() };
        if key.is_empty() {
            cmd.env_remove("NBT_HOST_KEY");
        } else {
            cmd.env("NBT_HOST_KEY", key);
        }
        if self.remember {
            cmd.env("NBT_REMEMBER", "1"); // saved by the job once it logged in with it: a typo never replaces a good one
        } else {
            cmd.env_remove("NBT_REMEMBER");
        }
        match (&remote, radxa) {
            (Some((_, _, code)), false) => { cmd.env("NBT_LINK_CODE", code); }
            _ => { cmd.env_remove("NBT_LINK_CODE"); }
        }
        let history = self.exe_dir.join("nbt-aa-history.txt");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0); // a group of its own: Stop ends the job together with its download
        }
        let s = self.s.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let mut g = s.lock().unwrap();
                    g.log.push_str(&format!("ERROR: could not start ({e})\nWHAT TO DO: Close this app. Unzip the whole download into a normal folder (Desktop or Documents), start NBT-CarPlay.exe from there and click again.\n"));
                    g.running = false;
                    g.code = Some(1);
                    return;
                }
            };
            let pump = |r: Box<dyn std::io::Read + Send>| {
                let (s, ctx) = (s.clone(), ctx.clone());
                std::thread::spawn(move || {
                    for line in BufReader::new(r).lines().map_while(Result::ok) {
                        push_line(&mut s.lock().unwrap().log, &line);
                        ctx.request_repaint();
                    }
                })
            };
            let a = pump(Box::new(child.stdout.take().unwrap()));
            let b = pump(Box::new(child.stderr.take().unwrap()));
            let mut stopped = false;
            let code = loop {
                match child.try_wait() {
                    Ok(None) => {}
                    end => break end.ok().flatten().and_then(|st| st.code()).unwrap_or(1),
                }
                if !stopped && s.lock().unwrap().stop {
                    stopped = true;
                    // the job and its download; the card writer (administrator) sees that the job is gone and stops by itself
                    #[cfg(not(windows))]
                    stop_group(child.id());
                    #[cfg(windows)]
                    let _ = crate::system_cmd(r"System32\taskkill.exe").args(["/PID", &child.id().to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
                    let _ = child.kill();
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            let _ = (a.join(), b.join());
            let mut g = s.lock().unwrap();
            if stopped {
                let _ = std::fs::remove_file(crate::sdcard::notes_file(child.id())); // it can hold the Wi-Fi
                let begun = g.log.lines().any(|l| l.starts_with("  card Writing") || l.starts_with("  card Checking"));
                push_line(&mut g.log, if !begun { "ERROR: Stopped. Nothing was erased.\nWHAT TO DO: Nothing: the card is as it was. Make SD card starts again; what was downloaded is kept." } else { "ERROR: Stopped. The card or stick is not finished: Windows cannot read it now.\nWHAT TO DO: Use it as a normal stick: NBT Wireless (Radxa) page > Make it normal again. For the Radxa: Make SD card again." });
            }
            g.running = false;
            g.code = Some(code);
            // every job kept on the laptop: a remote helper who lost the connection reads what happened
            let entry = format!("\n===== {} UTC  {}  exit {code}\n{}", utc_now(), g.action, g.log);
            // the history stays small: past 1 MB only the newest half is kept
            if std::fs::metadata(&history).map(|m| m.len() > 1 << 20).unwrap_or(false) {
                if let Ok(old) = std::fs::read(&history) {
                    let _ = std::fs::write(&history, &old[old.len() - (512 << 10)..]);
                }
            }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&history) {
                use std::io::Write;
                let _ = f.write_all(entry.as_bytes());
            }
            ctx.request_repaint();
        });
    }

    fn erases(&self) -> String {
        format!("Erases {} - click again", self.stick.0)
    }

    /// looked at on both clicks: another stick since the first one asks again
    fn erase_click(&mut self, action: &'static str, ctx: &egui::Context) {
        let now = crate::sshopen::stick_now();
        if self.confirm == Some(action) && now == self.stick {
            self.start(action, ctx);
        } else {
            self.confirm = Some(action);
            self.stick = now;
        }
    }

    fn link_requested(&self) -> bool {
        !self.remote_addr.trim().is_empty() || !self.remote_code.trim().is_empty()
    }

    fn radxa_ui(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        ui.label("Wireless CarPlay with a small board, the Radxa ZERO 3W, in the NBT's USB port. Do steps 1 to 4 at home, once. You need: the Radxa, \
            an SD card (16 GB or more), an SD card reader, a USB-C data cable. CarPlay must already work in the car with the iPhone's cable.");
        ui.hyperlink_to("The whole guide, step by step", "https://github.com/kdrcoding/bmw-headunit-carplay#wireless-with-a-radxa-zero-3w-step-by-step");
        let step = |ui: &mut egui::Ui, n: &str, text: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(n).strong().color(BLUE).size(16.0));
                ui.label(text);
            });
        };
        ui.add_enabled_ui(!running, |ui| {
            egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                step(ui, "1", "SD card into this laptop, other USB sticks out. The Radxa needs your home Wi-Fi once, for its setup. The car's Wi-Fi it makes by itself.");
                if ui.checkbox(&mut self.wifi_auto, "Use this laptop's Wi-Fi").changed() {
                    self.wifi_note = None;
                    self.wifi.clear();
                    self.wifi_pw.clear();
                }
                if self.wifi_auto && self.wifi.is_empty() && self.wifi_read.is_none() {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send((crate::wifi::this_laptop(), crate::wifi::saved()));
                        ctx.request_repaint();
                    });
                    self.wifi_read = Some(rx);
                }
                if let Some(Ok(r)) = self.wifi_read.as_ref().map(|rx| rx.try_recv()) {
                    self.wifi_read = None;
                    self.wifi_saved = r.1;
                    match r.0 {
                        _ if !self.wifi_auto => {} // unticked meanwhile: only the list
                        Ok(w) => (self.wifi, self.wifi_pw) = w,
                        Err(e) => (self.wifi_auto, self.wifi_note) = (false, Some(e)), // the boxes open: typed by hand
                    }
                }
                if let Some(n) = &self.wifi_note {
                    ui.colored_label(AMBER, n);
                }
                egui::Grid::new("wifi").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    if !self.wifi_auto && !self.wifi_saved.is_empty() {
                        ui.label("Saved on this laptop");
                        egui::ComboBox::from_id_salt("wifi-saved").width(240.0).selected_text("Pick your home Wi-Fi").show_ui(ui, |ui| {
                            for (name, pw) in &self.wifi_saved {
                                if ui.selectable_label(self.wifi == *name, name).clicked() {
                                    (self.wifi, self.wifi_pw) = (name.clone(), pw.clone());
                                    self.wifi_note = None;
                                }
                            }
                        });
                        ui.end_row();
                    }
                    ui.label("Wi-Fi name");
                    ui.add_enabled_ui(!self.wifi_auto, |ui| field(ui, &mut self.wifi, if self.wifi_auto { "looking..." } else { "" }, 240.0));
                    ui.end_row();
                    ui.label("Wi-Fi password");
                    secret(ui, &mut self.wifi_pw, "", 240.0, &mut self.show_wifi_pw);
                    ui.end_row();
                });
                if !self.wifi_auto && !self.wifi.trim().is_empty() && !self.wifi_saved.is_empty() && !self.wifi_saved.iter().any(|(n, _)| n == self.wifi.trim()) {
                    ui.colored_label(AMBER, "This laptop does not know this Wi-Fi. It must be your real home Wi-Fi, spelled exactly, or the Radxa is not found later.");
                }
                step(ui, "2", "Make SD card: it downloads the Radxa's system (1.4 GB, once), checks it and writes it with your Wi-Fi. Windows asks \
                    to allow the app: Yes. Windows asks to format the card: Cancel.");
                ui.horizontal_wrapped(|ui| {
                    let known = !self.wifi_auto || self.wifi_read.is_none(); // not while the Wi-Fi is still looked up
                    let armed = self.confirm == Some("radxa-make");
                    let text = match &self.card {
                        Ok(name) if armed => format!("Erases {name} - click again"),
                        _ => "Make SD card".into(),
                    };
                    let b = egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
                        .fill(if armed { RED.gamma_multiply(0.6) } else { BLUE }).min_size(egui::vec2(180.0, 34.0));
                    if ui.add_enabled(known, b).clicked() {
                        // looked at on both clicks: another card since the first one asks again
                        let now = crate::sdcard::card_name();
                        if armed && now.is_ok() && now == self.card {
                            self.start("radxa-make", ctx);
                        } else {
                            self.confirm = now.is_ok().then_some("radxa-make");
                            self.card = now;
                        }
                    }
                    if ui.add_enabled(known, egui::Button::new("Only add the Wi-Fi").min_size(egui::vec2(140.0, 28.0)))
                        .on_hover_text("The card has the Radxa's system already and never started: nothing is erased.").clicked() {
                        self.start("radxa-sd", ctx);
                    }
                    let armed = self.confirm == Some("stick-normal");
                    let text = match &self.card {
                        Ok(name) if armed => format!("Erases {name} - click again"),
                        _ => "Make it normal again".into(),
                    };
                    let mut b = egui::Button::new(text).min_size(egui::vec2(150.0, 28.0));
                    if armed {
                        b = b.fill(RED.gamma_multiply(0.6));
                    }
                    if ui.add(b).on_hover_text("Any USB stick or SD card that is gone from Windows, or that Windows wants to format: a normal empty one again. Erases it.").clicked() {
                        // looked at on both clicks here too
                        let now = crate::sdcard::stick_name();
                        if armed && now.is_ok() && now == self.card {
                            self.start("stick-normal", ctx);
                        } else {
                            self.confirm = now.is_ok().then_some("stick-normal");
                            self.card = now;
                        }
                    }
                });
                if let Err(e) = &self.card {
                    ui.colored_label(AMBER, e.trim_start_matches("SD card: ").trim_start_matches("USB stick: "));
                }
                step(ui, "3", "Card into the Radxa, cable into its USB-C port marked OTG, other end into this laptop or a phone charger. Wait 3 minutes, then Set up Radxa.");
                ui.horizontal(|ui| {
                    ui.label("Radxa SSH key (optional)");
                    field(ui, &mut self.radxa_key, "SHA256:... checked before login", 240.0);
                });
                let b = egui::Button::new(RichText::new("Set up Radxa").size(17.0).strong().color(Color32::WHITE)).fill(BLUE).min_size(egui::vec2(ui.available_width(), 42.0));
                if ui.horizontal(|ui| ui.add(b)).inner.clicked() {
                    self.start("radxa-setup", ctx);
                }
                step(ui, "4", "Wait 2 minutes, then Check Radxa. All good? In the car: Radxa into the USB port where the iPhone's cable was, ignition on, wait 1 minute. iPhone: Settings > Bluetooth > BMW-CarPlay > Pair, once.");
                if ui.horizontal(|ui| ui.add(egui::Button::new("Check Radxa").min_size(egui::vec2(180.0, 34.0)))).inner.clicked() {
                    self.start("radxa-check", ctx);
                }
                ui.label(RichText::new("Check Radxa after the setup: the Radxa's OTG port on this laptop's USB, not on a charger.").small());
            });
        });
    }

    fn ssh_ui(&mut self, ui: &mut egui::Ui, running: bool, car: &Option<(String, u16)>, ctx: &egui::Context) {
        if let Some(a) = self.unlock_then {
            egui::Frame::group(ui.style()).fill(BLUE.gamma_multiply(0.25)).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(format!("Installing {}: SSH on this NBT is closed, so first open it once (steps 2 and 3). \
                    As soon as the head unit answers, the app makes SSH permanent and installs by itself. Keep the stick in.", a.name)).strong()).wrap());
                if ui.small_button("Cancel").clicked() {
                    self.unlock_then = None;
                }
            });
        }
        ui.add(egui::Label::new("Open SSH on an original NBT (iDrive 4), the public way. The unlock file is built in: HU Tool's NBT-SSH, \
            shared with its author's permission. Free, at your own risk, car parked.").wrap());
        let step = |ui: &mut egui::Ui, n: &str, text: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(n).strong().color(BLUE).size(16.0));
                ui.label(text);
            });
        };
        ui.add_enabled_ui(!running, |ui| {
            egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                step(ui, "1", "Unlock file: built in. Only to use your own file, drop it on this window:");
                field(ui, &mut self.unlock_file, "built in (HU Tool NBT-SSH)", ui.available_width());
                step(ui, "2", "Put one USB stick in this laptop. Prepare USB stick erases it, formats it FAT32 and copies the file on. Leave only that one stick in.");
                let armed = self.confirm == Some("ssh-stick");
                let mut b = egui::Button::new(if armed { self.erases() } else { "Prepare USB stick".into() }).min_size(egui::vec2(220.0, 34.0));
                if armed {
                    b = b.fill(RED.gamma_multiply(0.35));
                }
                if ui.horizontal(|ui| ui.add(b)).inner.clicked() {
                    self.erase_click("ssh-stick", ctx);
                }
                step(ui, "3", "In the car: ignition on, ENET cable in, stick into the NBT's USB port (armrest), iDrive > Settings > \
                    Software update > Update software. iDrive then says \"Operation currently not available\" (or another error): normal. \
                    Leave the stick in for 10 minutes, ignition on. Then, stick still in, click Reboot head unit (or hold the volume knob about 30 seconds; some cars do not react to that) and wait 2 minutes. \
                    Not \"ready\" under step 4 after 5 minutes: do step 3 again. Still not: 30 minutes with the ignition on, no reboot \
                    (one owner's NBT needed that). Some NBT software does not take the stick.");
                self.button(ui, "reboot", "Reboot head unit", true, ctx);
                step(ui, "4", "The line under the button says ready (port 31). Then make it permanent, so the stick is not needed again:");
                let on31 = car.as_ref().is_some_and(|(_, p)| *p == 31);
                let b = egui::Button::new(RichText::new("Make SSH permanent").size(17.0).strong().color(Color32::WHITE)).fill(BLUE).min_size(egui::vec2(ui.available_width(), 42.0));
                if ui.horizontal(|ui| ui.add_enabled(on31 || crate::test_hook("NBT_TEST_STICK_SSH").is_some(), b)).inner.clicked() {
                    self.start("ssh-open", ctx);
                }
                ui.label(RichText::new(match car {
                    Some((_, 31)) => "Head unit found on port 31 (the stick's SSH): ready.",
                    Some((_, 22)) => "SSH already answers on port 22: it is open for good. Go to NBT in the menu and click Install.",
                    _ => "Waiting for the head unit on port 31 (steps 3 and 4).",
                }).small());
                step(ui, "5", "Install CarPlay on the NBT page (the stick may stay in). Later: stick out, lock the car and let it sleep; \
                    from then on SSH answers on port 22 without the stick. My BMW or remote lock stopped? NBT page > Fixes > BMW online services > Fix.");
            });
        });
    }

    /// CIC (iDrive 3): Apple CarPlay (bmw-cic-mmi) or Android Auto (josemalm32's AAPlugin), installed by the CIC itself
    /// from a USB stick. Laid out so a user gets through it alone: the three checks first, then the stick, the car,
    /// and the answers to the usual problems (Read CIC result turns the CIC's own report into one line).
    fn cic_ui(&mut self, ui: &mut egui::Ui, running: bool, below: f32, ctx: &egui::Context) {
        let before = (self.cic_carplay, self.cic_update, self.cic_new);
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.cic_carplay, true, RichText::new("Apple CarPlay").size(15.0));
                ui.selectable_value(&mut self.cic_carplay, false, RichText::new("Android Auto").size(15.0));
                ui.label(RichText::new("Free, at your own risk, car parked.").weak().size(12.0));
            });
        });
        let cp = self.cic_carplay;
        if cp {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.cic_update, false, "First install");
                ui.selectable_value(&mut self.cic_update, true, "Update: CarPlay is on this CIC already");
            });
        } else {
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.cic_new, false, format!("Version {}", crate::cic::VERSION));
                    ui.selectable_value(&mut self.cic_new, true, format!("Newest: {}", crate::cic::NEW_VERSION));
                    if self.cic_new {
                        ui.label(RichText::new("More CIC versions, 720p. Known bugs: picture can freeze; on some cars no menu, sound or iDrive knob.").color(AMBER).size(12.0));
                    }
                });
            });
        }
        let up = cp && self.cic_update;
        let new = self.cic_new;
        if before != (self.cic_carplay, self.cic_update, self.cic_new) {
            self.confirm = None; // the first click was for something else
        }
        let step = |ui: &mut egui::Ui, n: &str, text: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(n).strong().color(BLUE).size(16.0));
                ui.label(text);
            });
        };
        // a check the user does before anything: bold what, then why
        let need = |ui: &mut egui::Ui, what: &str, why: &str| {
            ui.horizontal_wrapped(|ui| {
                // an empty circle: still to check (a green tick read as already done)
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                ui.painter().circle_stroke(r.center(), 6.5, egui::Stroke::new(1.6, BLUE));
                ui.label(RichText::new(what).strong());
                ui.label(why);
            });
        };
        let max = (ui.available_height() - below).max(220.0); // the result and Details keep their place
        egui::ScrollArea::vertical().max_height(max).auto_shrink([false, true]).show(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                if !up {
                    egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Before you start: 3 checks").strong().size(14.5));
                    need(ui, "CIC HIGH:", "the wide 8.8\" screen with navigation (not the small 6.5\" CIC Business).");
                    if cp {
                        need(ui, "Coding, once:", "CIC / HU_CIC: REMOTE_HMI = aktiv and SVS = aktiv (E-Sys or NCS Expert). Without it: no CarPlay menu.");
                        need(ui, "Your own MFi files:", "certificate.p7b + identity.pk8. Not included, and we can't get them for you. \
                            Without them the iPhone never connects.");
                    } else {
                        need(ui, "Coding, once:", if new { "CIC / HU_CIC: REMOTE_HMI = aktiv. The installer checks your CIC software itself." }
                            else { "CIC / HU_CIC: REMOTE_HMI = aktiv. CIC software C1A or C16A only." });
                        need(ui, "Your own certificate:", "Android Auto head-unit certificate, two PEM files. Not included, and we \
                            can't get it for you. Without it the phone never connects.");
                    }
                    });
                }
                egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if up {
                        step(ui, "1", "Nothing to choose: your MFi files and settings stay in the car.");
                    } else {
                    step(ui, "1", if cp { "Drop your certificate.p7b and identity.pk8 on this window:" } else { "Drop your two certificate files (PEM) on this window:" });
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 8.0) / 2.0;
                        field(ui, &mut self.cic_cert, if cp { "certificate.p7b" } else { "certificate (PEM)" }, w);
                        field(ui, &mut self.cic_pkey, if cp { "identity.pk8" } else { "private key (PEM)" }, w);
                    });
                    if cp {
                        ui.checkbox(&mut self.cic_rhd, "Right-hand drive car");
                    }
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("2").strong().color(BLUE).size(16.0));
                        let job = if up { "cic-update" } else { "cic-stick" };
                        let armed = self.confirm == Some(job);
                        let b = egui::Button::new(RichText::new(if armed { self.erases() } else if up { "Make update stick".into() } else { "Prepare CIC stick".into() }).strong().color(Color32::WHITE))
                            .fill(if armed { RED.gamma_multiply(0.6) } else { BLUE }).min_size(egui::vec2(220.0, 32.0));
                        if ui.add(b).clicked() {
                            self.erase_click(job, ctx);
                        }
                        ui.label("one USB stick in this laptop, 32 GB or less: it is erased.");
                    });
                    step(ui, "3", if up { "Car: ignition on, wait 2 min. Stick into the GLOVEBOX USB. A menu comes up: turn the iDrive \
                        knob to Update CarPlay, press. It restarts by itself. Don't pull it before." } else if cp { "Car: ignition on, wait 2 min. Stick into the GLOVEBOX USB. A menu comes up: turn the iDrive \
                        knob to Install CarPlay, press. It restarts by itself. Don't pull it before." } else { "Car: ignition on, wait until the CIC has started. Stick into \
                        the car's USB. It installs and restarts by itself. Don't pull it before." });
                    step(ui, "4", if up { "Stick out, iPhone in as before." } else if cp { "Stick out. CD/Multimedia > CarPlay > Connect, iPhone into the glovebox USB, allow CarPlay. \
                        First time: 1-2 min." } else if new { "Stick out, phone in with a data cable: Multimedia > Android Auto > Connect." } else { "Stick out, phone in with a data cable: Multimedia > Android Auto > Conectar Android Auto." });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("5").strong().color(BLUE).size(16.0));
                        if ui.add(egui::Button::new("Read CIC result").min_size(egui::vec2(160.0, 28.0))).clicked() {
                            self.start("cic-result", ctx);
                        }
                        ui.label("not working? Stick back in this laptop: it tells you what to do.");
                    });
                    if cp {
                        ui.hyperlink_to("Wireless on CIC, get the adapter: TP-Link Archer T2UB Nano (the one WITH Bluetooth)", ADAPTER_CIC);
                    }
                });
                egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::CollapsingHeader::new("Common problems and answers").default_open(false).show(ui, |ui| {
                        let qa = |ui: &mut egui::Ui, q: &str, a: &str| {
                            ui.label(RichText::new(q).strong());
                            ui.add(egui::Label::new(RichText::new(a).weak()).wrap());
                            ui.add_space(4.0);
                        };
                        if cp {
                            qa(ui, "The menu says CIC Unsupported", "With Install CarPlay in the menu: the coding is missing, REMOTE_HMI = aktiv in \
                                CIC / HU_CIC. With only Extract FS0 and Close: your CIC software is not known to CarPlay yet. Nothing is changed.");
                            qa(ui, "CarPlay opens by itself and you don't want that", "Stick in again: menu > Config > Auto-open: OFF.");
                            qa(ui, "Nothing happens when the stick is in", "Wait until the CIC has fully started (2 min), then plug in. Use the \
                                glovebox port. Make the stick again with this app; try another stick (USB 2, 32 GB or less).");
                            qa(ui, "No CarPlay in the CD/Multimedia menu", "Check the coding: REMOTE_HMI = aktiv in CIC / HU_CIC. It is on already? A known bug of CarPlay on CIC software B1003-500-0947B, not your car: wait for its next version. \
                                Then plug the stick in once more. Read CIC result says if the install itself worked.");
                            qa(ui, "CarPlay is in the menu, the iPhone does not connect", "No MFi files on the stick (Read CIC result says so), \
                                the iPhone not in the glovebox port, or a charge-only cable. iPhone: Settings > General > CarPlay must be allowed. \
                                Wait 2 minutes the first time.");
                            qa(ui, "No sound in calls or Siri", "Code SVS = aktiv in CIC / HU_CIC.");
                            qa(ui, "Wireless CarPlay", "Needs a USB Wi-Fi + Bluetooth stick with the RTL8821CU chip (TP-Link Archer T2UB Nano). \
                                The T2U Nano (no B, no Bluetooth) is for the original NBT and does not work here. \
                                Get wired CarPlay working first.");
                            qa(ui, "\"This CIC's software is not supported\"", "CarPlay knows most 2009-2012 CIC software, not all. Nothing \
                                is broken; a newer version of this app may bring yours.");
                            qa(ui, "Take CarPlay off again", "Remove CarPlay, below: it makes the project's remove stick, no menu. Or on the install stick: Uninstall CarPlay in the menu.");
                        } else {
                            qa(ui, "Nothing happens when the stick is in", "Wait until the CIC has fully started, then plug in. Make the stick \
                                again with this app; try another stick.");
                            qa(ui, "No Android Auto in the Multimedia menu", "The coding is missing (REMOTE_HMI = aktiv), the CIC's split screen \
                                is on (turn it off), or the CIC software is not supported: Read CIC result tells you which.");
                            qa(ui, "Take Android Auto off, or go back to the older version", "The project page, below: Releases > \
                                AAPlugin-Uninstaller. Unpack it on an empty FAT32 stick and plug it into the car.");
                            qa(ui, "The phone does not connect", "Your own head-unit certificate must be on the stick, and a data cable.");
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if cp {
                            let armed = self.confirm == Some("cic-remove");
                            let mut b = egui::Button::new(if armed { self.erases() } else { "Remove CarPlay".into() }).min_size(egui::vec2(160.0, 28.0));
                            if armed {
                                b = b.fill(RED.gamma_multiply(0.35));
                            }
                            if ui.add(b).clicked() {
                                self.erase_click("cic-remove", ctx);
                            }
                        }
                        let project = if cp { crate::cic::CPL_PROJECT } else { crate::cic::PROJECT };
                        ui.label("Made by:");
                        link(ui, "project page", project);
                    });
                });
            });
        });
    }

    /// the menu on the left: every head unit, then the tools, then the version
    fn menu_ui(&mut self, ui: &mut egui::Ui, unit: Option<Unit>) {
        ui.visuals_mut().selection.bg_fill = BLUE;
        ui.visuals_mut().selection.stroke.color = Color32::WHITE;
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(bold("NBT CarPlay", 19.0));
            // the version big: a phone photo of this window shows at once which one the user has
            ui.label(bold(concat!("v", env!("CARGO_PKG_VERSION")), 15.0).color(LIGHT_BLUE));
        });
        link(ui, "by esysmax", ESYSMAX);
        let item = |ui: &mut egui::Ui, on: bool, text: &str| {
            ui.add(egui::Button::selectable(on, RichText::new(text).size(14.0)).min_size(egui::vec2(ui.available_width(), 32.0)))
        };
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("YOUR CAR").size(12.0).weak());
            for g in Unit::ALL {
                let b = item(ui, self.tab == 0 && self.group == g, g.short()).on_hover_text(g.years());
                if unit == Some(g) {
                    ui.painter().circle_filled(egui::pos2(b.rect.right() - 14.0, b.rect.center().y), 5.0, GREEN); // the one on the cable
                }
                if b.clicked() {
                    self.show_unit(g);
                }
            }
            let mut tool = |ui: &mut egui::Ui, tab: u8, text: &str| {
                if item(ui, self.tab == tab, text).clicked() {
                    self.tab = tab;
                    self.confirm = None;
                    self.card = Ok(String::new());
                }
            };
            tool(ui, 4, "CIC");
            ui.add_space(12.0);
            ui.label(RichText::new("TOOLS").size(12.0).weak());
            tool(ui, 3, "NBT Open SSH");
            tool(ui, 1, "NBT Wireless (Radxa)");
            tool(ui, 5, "Install for someone");
            ui.add_space(12.0);
            tool(ui, 2, "About");
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(8.0);
            link(ui, "esysmax.com", ESYSMAX);
            update_ui(ui, &self.update);
        });
    }

    /// a head unit's own page, with its default password
    fn show_unit(&mut self, g: Unit) {
        self.tab = 0;
        self.confirm = None;
        if g != self.group {
            self.group = g;
            if let Some(p) = default_for(g, &self.password) {
                self.password = p.into();
            }
        }
    }

    /// Install for someone: the car is somewhere else, reached through car-link.exe and a VPN
    fn remote_ui(&mut self, ui: &mut egui::Ui, running: bool) {
        for t in [
            "1. The customer: laptop with the ENET cable in the car and any VPN app on; your PC on the same VPN.",
            "2. The customer runs car-link.exe (from this folder, send them only that file) and reads you its code and VPN address.",
            "3. Type them here. The line above turns green: then open their head unit in the menu, Check and Install as usual.",
        ] {
            ui.label(t);
        }
        egui::Grid::new("remote").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Customer's address");
            ui.add_enabled_ui(!running, |ui| field(ui, &mut self.remote_addr, "VPN address, e.g. 100.101.102.103", 260.0));
            ui.end_row();
            ui.label("Car link code");
            ui.add_enabled_ui(!running, |ui| field(ui, &mut self.remote_code, "6 digits", 120.0));
            ui.end_row();
            ui.label("Head unit SSH key");
            ui.add_enabled_ui(!running, |ui| field(ui, &mut self.host_key, "optional: SHA256:... from an earlier Check", 260.0));
            ui.end_row();
        });
        ui.label("Leave address and code empty for a car on your own cable.");
        ui.label(RichText::new("Optional: with the key from an earlier job on that car, the app logs in only to that head unit. Every job shows the key in Details.").weak().size(12.5));
        ui.label(RichText::new("Any remote-desktop app the customer already has works too: they share the code, you connect.").weak().size(12.5));
    }

    /// the Apps list of the head unit picked in the menu
    fn apps_ui(&mut self, ui: &mut egui::Ui, connected: bool, log: &str, ctx: &egui::Context) {
        let g = self.group;
        if APPS.iter().any(|a| a.unit == g && a.early()) {
            ui.label(RichText::new(EARLY).size(12.5).color(ORANGE)); // once for the whole list
        }
        let total = crate::ALL_PACKAGES.len();
        let packages = self.s.lock().unwrap().packages; // None: still looking (a few seconds): no line yet
        match packages {
            Some(n) if n == total => {
                ui.label(RichText::new("Ready for the car without internet. Only HUD Plus, the Open buttons and the CIC stick download the first time: click those at home.").small().color(GREEN));
            }
            // run from inside a temp folder: the OS unpacked only the binary, the packages are not next to it
            _ if {
                let d = self.exe_dir.to_string_lossy().to_lowercase();
                if cfg!(windows) { d.contains("\\appdata\\local\\temp\\") } else { d.contains("/tmp/") || d.contains("/private/tmp/") }
            } => {
                let msg = if cfg!(windows) {
                    "This app runs from inside the zip. Close it, right-click the zip > Extract All, then run NBT-CarPlay.exe from the unzipped folder."
                } else {
                    "This app runs from a temporary location. Move it to your Applications folder (or any permanent folder) and run it from there."
                };
                ui.label(RichText::new(msg).small().color(ORANGE));
            }
            Some(n) => {
                ui.label(RichText::new(format!("{n} of {total} app packages on this laptop. Open this app once with internet (Wi-Fi) before you go to the car: it gets the rest by itself.")).small().color(ORANGE));
            }
            None => {}
        }
        egui::Frame::group(ui.style()).inner_margin(6.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            let rows: Vec<&'static AppEntry> = APPS.iter().filter(|a| a.unit == g && !a.is_fix()).collect();
            // one blue button: the usual next click (SSH open already: the first app itself)
            let first = rows.iter().position(|a| connected && a.btn == Btn::App).unwrap_or(0);
            for (i, a) in rows.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                self.app_row(ui, a, i == first, ctx);
            }
        });
        let fixes: Vec<&'static AppEntry> = APPS.iter().filter(|a| a.unit == g && a.is_fix()).collect();
        if !fixes.is_empty() {
            // a Check that names the fix opens the list
            let open = (log.contains("click Fix iDrive controller") || crate::test_hook("NBT_GUI_FIXES").is_some()).then_some(true);
            egui::CollapsingHeader::new("Fixes: only if something does not work").open(open).show(ui, |ui| {
                if g == Unit::Nbt {
                    ui.label(bold("iPhone keeps connecting and dropping (cable)", 14.5));
                    ui.label("1. Update the iPhone: iOS 27.2.1 dropped with other owners, for one of them iOS 27.3 ended it. 2. A very short data cable (about 20 cm), \
                        straight into the armrest USB port, no hub. 3. On the car's screen: hold BACK, press OPTION, Settings, Connections, Wired: tick \
                        Limit supplied power for connected device, plug in again. Still? Click Check with the iPhone just tried, then Save logs.");
                    ui.separator();
                    ui.label(bold("No sound in CarPlay or Android Auto", 14.5));
                    ui.label("On the car's screen: hold BACK, press OPTION, Settings, Sound, Playback method: choose Legacy (F6), then click Reboot head unit. \
                        Helped other owners; on some older NBT software it does not.");
                    ui.separator();
                }
                for a in fixes {
                    self.app_row(ui, a, false, ctx);
                    ui.separator();
                }
            });
        }
    }

    /// one app: name and buttons, what it does in one line, and what it does in the car on a click
    fn app_row(&mut self, ui: &mut egui::Ui, a: &'static AppEntry, main: bool, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(bold(a.name, 14.5));
            // who made it, next to the name (a click opens the project); cut short, or left out, so the buttons always fit
            let width = ui.available_width() - if matches!(a.btn, Btn::InStore | Btn::BuiltIn) { 130.0 } else { 255.0 };
            if !a.url.is_empty() && width > 50.0 {
                ui.scope(|ui| {
                    ui.set_max_width(width);
                    let by = egui::Label::new(RichText::new(format!("by {}", a.author())).size(12.0).weak()).truncate().sense(egui::Sense::click());
                    if ui.add(by).on_hover_text(a.url).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(a.url));
                    }
                });
            }
            if a.new {
                ui.label(RichText::new("new").small().color(AMBER));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match a.btn {
                Btn::InStore => {
                    ui.label(RichText::new("in the Store").weak().size(12.0));
                }
                Btn::BuiltIn => {
                    ui.label(RichText::new("built in").weak().size(12.0));
                }
                Btn::Open(action, label) => {
                    // its author's installer, on this laptop: it connects, installs and removes by itself
                    if ui.add(Self::go(label, 186.0, main)).clicked() {
                        self.start(action, ctx);
                    }
                }
                Btn::Pair((first, first_label), (second, second_label)) => {
                    self.armed(ui, a.id, second_label, second, ctx);
                    let sure = first.starts_with("knob") || first.starts_with("online"); // a fix restarts the head unit: asked twice
                    if sure {
                        let key = first;
                        let armed = self.confirm == Some(key);
                        let mut b = Self::go(if armed { "Sure?" } else { first_label }, 96.0, main);
                        if armed {
                            b = b.fill(RED.gamma_multiply(0.6));
                        }
                        if ui.add(b).clicked() {
                            if armed { self.start(first, ctx) } else { self.confirm = Some(key) }
                        }
                    } else if ui.add(Self::go(first_label, 96.0, main)).clicked() {
                        self.start(first, ctx);
                    }
                }
                Btn::App => {
                    if self.armed(ui, a.id, "Remove", "uninstall", ctx) {
                        self.pick(a);
                        self.start("uninstall", ctx);
                    }
                    if ui.add(Self::go("Install", 96.0, main)).clicked() {
                        let no_ssh = { let g = self.s.lock().unwrap(); g.car.is_none() && g.searched && g.cable } && remote_target(&self.remote_addr, &self.remote_code).is_none();
                        if a.unit == Unit::Nbt && no_ssh {
                            // SSH closed (a stock NBT): the stick steps first, then the app goes on by itself
                            self.unlock_then = Some(a);
                            {
                                let mut g = self.s.lock().unwrap();
                                g.action = ""; // only the Make SSH permanent of this flow leads on
                                g.code = None; // no old result box on the NBT Open SSH page
                                g.log.clear();
                            }
                            self.tab = 3;
                        } else {
                            self.pick(a);
                            self.start("install", ctx);
                        }
                    }
                }
            });
        });
        ui.add(egui::Label::new(RichText::new(a.what).weak().size(12.5)).wrap());
        if let Some((label, url)) = a.buy {
            ui.hyperlink_to(RichText::new(label).size(12.0), url);
        }
        if let Some(url) = a.page {
            ui.hyperlink_to(RichText::new("Project page").size(12.0), url);
        }
        egui::CollapsingHeader::new(RichText::new("In the car").size(12.0)).id_salt(a.id).default_open(crate::test_hook("NBT_GUI_INCAR").as_deref() == Some(a.id)).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(a.car).size(12.5)).wrap());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Made by").size(12.0).weak());
                if a.url.is_empty() {
                    ui.label(RichText::new(a.by).size(12.0));
                } else {
                    ui.hyperlink_to(RichText::new(a.by).size(12.0), a.url);
                }
            });
        });
    }

    /// a Remove / Undo button: asks once more before its job; true when the job should start now (Btn::App picks it)
    fn armed(&mut self, ui: &mut egui::Ui, key: &'static str, label: &str, action: &'static str, ctx: &egui::Context) -> bool {
        let armed = self.confirm == Some(key);
        let mut b = egui::Button::new(if armed { "Sure?" } else { label }).min_size(egui::vec2(84.0, 26.0));
        if armed {
            b = b.fill(RED.gamma_multiply(0.35));
        }
        if !ui.add(b).clicked() {
            return false;
        }
        if !armed {
            self.confirm = Some(key);
            return false;
        }
        if action == "uninstall" {
            return true;
        }
        self.start(action, ctx);
        false
    }

    /// a row's own button; blue on one row only
    fn go(label: &str, width: f32, main: bool) -> egui::Button<'static> {
        let b = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE)).min_size(egui::vec2(width, 28.0));
        if main { b.fill(BLUE) } else { b }
    }

    /// what the next install / uninstall is: the app's own choices, and its head unit kind only
    fn pick(&mut self, a: &AppEntry) {
        self.en_carplay = a.carplay;
        self.evo_aa = a.android_auto;
        self.app_for = Some(a.unit);
        self.app_id = a.app;
    }

    fn button(&mut self, ui: &mut egui::Ui, action: &'static str, label: &str, confirm: bool, ctx: &egui::Context) {
        let armed = self.confirm == Some(action);
        let text = if armed { format!("Sure? Click again") } else { label.to_string() };
        let mut b = egui::Button::new(text).min_size(egui::vec2(132.0, 34.0));
        if armed {
            b = b.fill(RED.gamma_multiply(0.35));
        }
        if ui.add(b).clicked() {
            if confirm && !armed {
                self.confirm = Some(action);
            } else {
                self.start(action, ctx);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let remote = remote_target(&self.remote_addr, &self.remote_code);
        let incomplete_link = self.link_requested() && remote.is_none();
        let (running, code, log, action, car, searched, bad_code, cable, unit, adapter) = {
            let mut g = self.s.lock().unwrap();
            if g.remote != remote || g.incomplete_link != incomplete_link {
                // another target: forget what the last search found
                g.remote = remote.clone();
                g.incomplete_link = incomplete_link;
                self.confirm = None;
                g.car = None;
                g.searched = false;
                g.bad_code = false;
                g.cable = false;
                g.adapter = None;
            }
            // the kind the last job saw, only while that same head unit is connected (another car, unplugged: not known)
            let unit = if g.car.is_some() && g.car == g.job_car { unit_kind(&g.log) } else { None };
            (g.running, g.code, g.log.clone(), g.action, g.car.clone(), g.searched, g.bad_code, g.cable, unit, g.adapter)
        };
        // never close in the middle of a job: the head unit would be left half written
        if ctx.input(|i| i.viewport().close_requested()) && running {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_warned = true;
        }
        if !running {
            self.close_warned = false;
        }
        if let Some((path, _, start)) = self.shot.clone() {
            // the README pictures: dark; NBT_GUI_SHOT_AT = idle (after the first search), progress (mid-install) or
            // done (the job's result shown); then the program ends (a job still running is left to the test)
            ctx.set_theme(egui::Theme::Dark);
            ctx.request_repaint();
            let at = crate::test_hook("NBT_GUI_SHOT_AT").unwrap_or_default();
            let now = match at.as_str() {
                "progress" => running && progress(&log).is_some_and(|p| (0.3..0.8).contains(&p)),
                "done" => !running && code.is_some(),
                _ => searched && start.elapsed() > Duration::from_secs(2),
            };
            if !self.shot_sent && (now || start.elapsed() > Duration::from_secs(90)) {
                self.shot_sent = true;
                ctx.request_screenshot(move |img| {
                    let _ = save_bmp(&path, &img);
                    std::process::exit(0);
                });
            }
        }
        if let Some(a) = self.auto {
            let ready = if a.starts_with("radxa") || a == "logs" { searched } else { car.is_some() }; // logs: a report even with no head unit
            if ready && code.is_none() && !running {
                self.start(a, &ctx);
            } else if code.is_some() && !running {
                self.auto = None;
                let c = ctx.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(4));
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                    c.request_repaint();
                });
            }
        }
        if let Some(a) = self.unlock_then {
            let (last, done) = { let g = self.s.lock().unwrap(); (g.action, g.code.is_some()) };
            match unlock_step(car.as_ref().map(|c| c.1), running, last, done) {
                Some("install") => {
                    self.unlock_then = None;
                    self.tab = 0;
                    self.pick(a);
                    self.start("install", &ctx);
                }
                Some(s) => self.start(s, &ctx),
                None => {}
            }
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if self.tab == 4 {
            // the CIC page: both files may come at once; a certificate or its key, told apart by what the file says
            for p in &dropped {
                let head = std::fs::read(p).map(|d| String::from_utf8_lossy(&d[..d.len().min(4096)]).into_owned()).unwrap_or_default();
                let pk8 = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pk8"));
                if pk8 || head.contains("PRIVATE KEY") { self.cic_pkey = p.display().to_string() } else { self.cic_cert = p.display().to_string() }
            }
        } else if let Some(p) = dropped.first().filter(|_| self.tab == 3) {
            self.unlock_file = p.display().to_string();
        }
        let mut side = egui::Frame::side_top_panel(ui.style());
        side.fill = Color32::from_gray(21);
        egui::Panel::left("menu").exact_size(212.0).resizable(false).frame(side).show(ui, |ui| self.menu_ui(ui, unit));
        egui::CentralPanel::default().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(4.0);
            // a Check that found the head unit opens its page once; the user can still look at any other
            if self.tab == 0 && unit.is_some() && unit != self.seen_unit {
                self.seen_unit = unit;
                self.show_unit(unit.unwrap_or(Unit::Nbt));
            }
            let g = self.group;
            let (title, about_it) = match self.tab {
                1 => ("NBT Wireless (Radxa)", "Only for the original NBT, iDrive 4"),
                2 => ("About", ""),
                3 => ("NBT Open SSH", "Only for the original NBT, iDrive 4"),
                4 => ("CIC", "iDrive 3, 2009 to 2013"),
                5 => ("Install for someone", "The car is somewhere else"),
                _ => (g.short(), g.years()),
            };
            ui.horizontal(|ui| {
                ui.label(bold(title, 22.0));
                ui.label(RichText::new(about_it).weak().size(14.0));
            });
            // what stays free under a page for the job's result and its details
            let below = if running || code.is_some() { 230.0 } else { 0.0 };
            if self.tab == 2 {
                about(ui, &self.update);
                return;
            }
            // car status
            let status = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| match (&car, searched, running) {
                    _ if incomplete_link => {
                        ui.label("Enter the remote address and six-digit code, or clear both fields to use the local cable.");
                    }
                    (Some((h, p)), _, _) => {
                        dot(ui, GREEN);
                        ui.label(RichText::new(format!("Head unit connected{}  ({h}, port {p})", unit.map(|u| format!(": {}", u.name())).unwrap_or_default())).strong());
                    }
                    (None, _, true) => {
                        ui.spinner();
                        ui.label("Working with the head unit...");
                    }
                    (None, false, _) => {
                        ui.spinner();
                        ui.label("Looking for the head unit...");
                    }
                    (None, true, _) if bad_code => {
                        dot(ui, RED);
                        ui.label("The customer's car link refused the code: type the 6 digits its window shows now.");
                    }
                    (None, true, _) if remote.is_some() => {
                        dot(ui, Color32::GRAY);
                        ui.label("No answer from the customer's car link: its window open, VPN on at both ends, ENET cable in, ignition on?");
                    }
                    (None, true, _) if cable && adapter.is_some() => {
                        dot(ui, Color32::from_rgb(230, 170, 60));
                        ui.add(egui::Label::new(format!("The car answers, but through a Wi-Fi ENET adapter or router (this laptop got {} from it). \
                            The head unit is searched there too, but its SSH is usually only reached on a plain ENET cable: \
                            the laptop's network port straight to the car's OBD port.", adapter.map(|a| a.to_string()).unwrap_or_default())).wrap());
                    }
                    (None, true, _) if cable => {
                        dot(ui, Color32::from_rgb(230, 170, 60));
                        ui.add(egui::Label::new("The car answers on the ENET cable, but no head unit opens SSH (port 22 or 31). SSH is closed: \
                            NBT - just click Install (it opens SSH with a USB stick: the NBT Open SSH page) or FeatureInstaller (FC); NBT EVO / EntryNav2 - their own SSH unlock. Just restarted? \
                            The head unit can take another address for a few minutes: it keeps looking.").wrap());
                    }
                    (None, true, _) => {
                        dot(ui, Color32::GRAY);
                        ui.label("No head unit yet: ENET cable in, ignition on, wait until iDrive has started.");
                    }
                });
            };
            let page = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                let max = (ui.available_height() - below).max(200.0);
                egui::ScrollArea::vertical().id_salt("page").max_height(max).auto_shrink([false, true]).show(ui, |ui| add(ui));
            };
            match self.tab {
                1 => page(ui, &mut |ui| self.radxa_ui(ui, running, &ctx)),
                3 => page(ui, &mut |ui| self.ssh_ui(ui, running, &car, &ctx)),
                4 => self.cic_ui(ui, running, below, &ctx),
                5 => {
                    egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        status(ui);
                    });
                    page(ui, &mut |ui| self.remote_ui(ui, running));
                }
                _ => {
                    ui.add(egui::Label::new(RichText::new(g.note()).weak()).wrap());
                    // iDrive 7 / 8: its installers open in windows of their own and find the car themselves
                    let ours = g != Unit::Mgu;
                    if ours {
                        egui::Frame::group(ui.style()).inner_margin(10.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            status(ui);
                            // user root, always: only its password is asked
                            ui.horizontal(|ui| {
                                ui.label("Root password").on_hover_text("User root. The password that came with your SSH unlock.");
                                ui.add_enabled_ui(!running, |ui| secret(ui, &mut self.password, "from your SSH unlock", 200.0, &mut self.show_password));
                                ui.add_enabled(!running, egui::Checkbox::new(&mut self.remember, "Remember"));
                            });
                        });
                        if !running && code.is_none() {
                            let next = if car.is_some() {
                                "Next: click Check. It reads your head unit and says what to do."
                            } else {
                                "Not sure which head unit you have? Cable in, then click Check: the app finds out and opens its page."
                            };
                            egui::Frame::group(ui.style()).stroke(egui::Stroke::new(1.0, AMBER)).inner_margin(10.0).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.colored_label(AMBER, next);
                            });
                        }
                    }
                    let target_ready = !self.link_requested() || remote.is_some();
                    ui.add_enabled_ui(!running && target_ready, |ui| {
                        // every add-on on its own row: Install / Remove; a click works with no head unit found too (the job says why)
                        // its own scroll: the buttons, the result and Details below always stay in view
                        let max = (ui.available_height() - below - if ours { 46.0 } else { 0.0 }).max(130.0);
                        egui::ScrollArea::vertical().id_salt(("apps", g.arg())).max_height(max).auto_shrink([false, true]).show(ui, |ui| {
                            self.apps_ui(ui, car.is_some(), &log, &ctx);
                            egui::CollapsingHeader::new("Before you start").id_salt(("before", g.arg())).show(ui, |ui| {
                                for t in g.before() {
                                    ui.label(*t);
                                }
                                ui.label(RichText::new("The laptop does not sleep or lock while a job runs. Every job is saved in nbt-aa-history.txt.").weak());
                                if ui.button("Open history").clicked() {
                                    let _ = crate::system_cmd(r"System32\notepad.exe").arg(self.exe_dir.join("nbt-aa-history.txt")).spawn();
                                }
                            });
                        });
                        if ours {
                            ui.horizontal_wrapped(|ui| {
                                self.button(ui, "check", "Check", false, &ctx);
                                self.button(ui, "reboot", "Reboot head unit", true, &ctx);
                                self.button(ui, "logs", "Save logs", false, &ctx);
                            });
                        }
                    });
                }
            }
            // result
            if running {
                if matches!(action, "install" | "radxa-make") {
                    if let Some(p) = progress(&log) {
                        ui.add(egui::ProgressBar::new(p).show_percentage());
                    }
                }
                let last = log.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Starting...");
                let file = |l: &str| l.split_whitespace().next().unwrap_or("").to_string();
                let now = match last.split_once(' ') {
                    Some(("write", rest)) => format!("Copying {}", file(rest)),
                    Some(("same", rest)) => format!("Already there: {}", file(rest)),
                    Some(("copy", rest)) => format!("Copying {}", file(rest)),
                    Some(("card", rest)) => format!("SD card: {}", rest.to_lowercase()),
                    _ => last.to_string(),
                };
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(now.as_str());
                    if action == "radxa-make" && ui.button("Stop").on_hover_text("The card is then not finished.").clicked() {
                        self.s.lock().unwrap().stop = true;
                    }
                });
                if self.close_warned {
                    ui.colored_label(RED, if action == "radxa-make" { "The card is still being written. Wait, or click Stop first." } else { "Please wait: closing now would leave the job half done." });
                }
            } else if let Some(c) = code {
                let (color, text) = if c == 0 {
                    let t = match action {
                        "install" => "Done. The head unit is restarting: keep the ignition on 2 minutes.",
                        "uninstall" if log.contains("nothing to remove") => "Not installed: nothing to remove.",
                        "uninstall" => "Removed. The head unit is restarting.",
                        "reboot" => "The head unit is restarting.",
                        "logs" => "Logs saved: the file is named in the details below.",
                        "radxa-make" | "radxa-sd" => "SD card ready. Put it into the Radxa and power it; Set up Radxa after 3 minutes.",
                        "radxa-setup" => "Radxa set up: it restarts by itself as the car Wi-Fi. Then plug it into the NBT and tick it once: BACK, OPTION, Settings > Connections > Wired.",
                        "radxa-check" => "Radxa checked - see the details below.",
                        "stick-normal" => "Your stick is a normal empty one again.",
                        "off-stick" => "Emergency stick ready. In the car: phone out, stick in, restart the head unit.",
                        "ssh-stick" => "USB stick ready. Now steps 3 and 4 in the car.",
                        "cic-stick" => "CIC stick ready. Now step 3 in the car.",
                        "cic-update" => "Update stick ready. Now step 3 in the car: Update CarPlay.",
                        "id6-installer" => "The ID6 App Installer is open: tick your apps there. Leave Strobe and MApps off.",
                        "mynbt-apps" => "The myNBT Apps Manager is opening: Connect, pick your apps. Leave its CarPlay alone, yours stays.",
                        "bav-ssh" => "Bavarian SSH Client is open: leave Car IP blank, Enable SSH, then Check here.",
                        "evo-ssh" => "NBT EVO software 007.xxx: the SSH tool is open. A charger on the car, then its steps.",
                        "mgu-ssh" => "MGU-SSH is open (as administrator): back up the coding first, then its one-click flow.",
                        "mgu-first-install" => "The mgu Store installer is open in its own window: answer its questions there.",
                        "mgu-uninstall" => "The mgu Store remover is open in its own window: it asks before it removes anything.",
                        "cic-remove" => "Remove stick ready. In the car: CIC fully started, stick into the glovebox USB, wait for the restart.",
                        "cic-result" => "The CIC's report is in the details below.",
                        "knob-fix" if log.contains("fix added") => "Controller fix by esysmax added. The head unit is restarting: then try the iDrive controller in CarPlay.",
                        "knob-unfix" if log.contains("fix removed") => "Controller fix removed. The head unit is restarting.",
                        "online-fix" if log.contains("online fix done") => "Fixed, by esysmax. The head unit is restarting: My BMW and remote lock should come back after a few minutes.",
                        "online-undo" if log.contains("fix undone") => "Undone. The head unit is restarting.",
                        "online-fix" | "online-undo" | "knob-fix" | "knob-unfix" => UNCHANGED,
                        "ssh-open" => "SSH set for good. Install CarPlay now; later let the car sleep: SSH then answers on port 22.",
                        _ => "Done.",
                    };
                    // a check says its own verdict: "All good ..." or the first thing to do
                    let lines: Vec<&str> = log.lines().map(str::trim).collect();
                    let verdict = lines.iter().position(|l| l.starts_with("All good")).map(|i| lines[i].to_string()).or_else(|| {
                        lines.iter().position(|l| *l == "To do:").and_then(|i| lines.get(i + 1)).map(|l| format!("To do: {}", l.trim_start_matches("- ")))
                    });
                    // installed or removed, but the restart did not happen: say so, with what to do
                    let by_hand = log.lines().map(str::trim).find(|l| l.contains("it yourself:"));
                    // a fix that changed nothing says why in its last line
                    let why = log.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or(t);
                    match (action, verdict) {
                        ("logs", Some(v)) => (if v.starts_with("To do") { AMBER } else { GREEN }, format!("Logs saved. {v}")),
                        ("online-fix" | "online-undo" | "knob-fix" | "knob-unfix", _) if t == UNCHANGED => (GREEN, why.to_string()),
                        ("install" | "uninstall", _) if by_hand.is_some() => {
                            (AMBER, format!("{} But the automatic restart did not work. {}", if action == "install" { "Installed." } else { "Removed." }, by_hand.unwrap_or("")))
                        }
                        ("cic-result", _) if log.lines().any(|l| l.starts_with("TO DO: ")) => (AMBER,
                            log.lines().find_map(|l| l.strip_prefix("TO DO: ")).unwrap_or_default().to_string()),
                        ("cic-result", _) if log.lines().any(|l| l.starts_with("RESULT: ")) => (GREEN,
                            log.lines().find_map(|l| l.strip_prefix("RESULT: ")).unwrap_or_default().to_string()),
                        ("cic-stick", _) if log.contains("CarPlay will NOT connect") => (AMBER,
                            "Stick ready, but without your MFi identity: CarPlay will not connect until your own is on it (step 1).".to_string()),
                        ("cic-stick", _) if log.contains("will NOT connect") => (AMBER,
                            "Stick ready, but without your certificate: Android Auto will not connect until your own is on it (step 1).".to_string()),
                        ("install", _) if log.contains("already installed: nothing to do") => (GREEN, "Already installed: nothing to do.".to_string()),
                        ("check" | "radxa-check", Some(v)) if v.starts_with("To do") => (AMBER, v),
                        ("check" | "radxa-check", Some(v)) => (GREEN, v),
                        _ => (GREEN, t.to_string()),
                    }
                } else {
                    let e = log.lines().rev().find_map(|l| l.trim().strip_prefix("ERROR: ")).unwrap_or("The job stopped before it was done.");
                    let code = log.lines().rev().find_map(|l| l.trim().strip_prefix("ERROR CODE: ")).map(|c| format!("{c}: ")).unwrap_or_default();
                    (RED, format!("{code}{e}"))
                };
                // under an error: what it means and what to do, in plain words
                let help = (c != 0).then(|| log.lines().rev().find_map(|l| l.trim().strip_prefix("WHAT TO DO: ")).unwrap_or(crate::STUCK));
                egui::Frame::group(ui.style()).stroke(egui::Stroke::new(1.0, color)).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    copy_menu(&ui.add(egui::Label::new(RichText::new(&text).color(color).strong()).wrap()), &text);
                    if let Some(h) = help {
                        ui.add_space(4.0);
                        copy_menu(&ui.add(egui::Label::new(RichText::new(format!("What to do: {h}"))).wrap()), h);
                    }
                });
            }

            if log.is_empty() {
                return;
            }
            egui::CollapsingHeader::new("Details").default_open(true).show(ui, |ui| {
                if ui.small_button("Copy details").clicked() {
                    ui.ctx().copy_text(log.to_string());
                }
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    let r = ui.add(egui::Label::new(RichText::new(log.as_str()).monospace().size(12.0)).wrap());
                    copy_menu(&r, log.as_str());
                });
            });
        });
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: *const u8, owner: i32, name: *const u16) -> *mut u8;
    fn GetLastError() -> u32;
}

/// right-click on a text that cannot be typed in: Copy takes all of it
fn copy_menu(r: &egui::Response, text: &str) {
    r.context_menu(|ui| {
        if ui.add_enabled(!text.is_empty(), egui::Button::new("Copy")).clicked() {
            ui.ctx().copy_text(text.to_string());
            ui.close();
        }
    });
}

/// a text box with a right-click menu (Ctrl+C / Ctrl+V it can by itself); hidden: a password shown as dots, never copied
fn text_box(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32, hidden: bool) -> egui::Response {
    let r = ui.add(egui::TextEdit::singleline(text).password(hidden).hint_text(hint).desired_width(width));
    r.context_menu(|ui| {
        if ui.add_enabled(!hidden && !text.is_empty(), egui::Button::new("Copy")).clicked() {
            ui.ctx().copy_text(text.clone());
            ui.close();
        }
        if ui.button("Paste").clicked() {
            r.request_focus();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.close();
        }
        if ui.add_enabled(!text.is_empty(), egui::Button::new("Clear")).clicked() {
            text.clear();
            ui.close();
        }
    });
    r
}

fn field(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) {
    text_box(ui, text, hint, width, false);
}

/// a password box with a button that shows what was typed
fn secret(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32, show: &mut bool) {
    ui.horizontal(|ui| {
        text_box(ui, text, hint, width, !*show);
        if ui.button(if *show { "Hide" } else { "Show" }).clicked() {
            *show = !*show;
        }
    });
}

/// ends a job started in a process group of its own, with everything it started (its download)
#[cfg(not(windows))]
fn stop_group(pid: u32) {
    extern "C" { fn kill(pid: std::os::raw::c_int, sig: std::os::raw::c_int) -> std::os::raw::c_int; }
    // never 0 or 1: those would mean this app's own group, or every process
    if let Some(group) = std::os::raw::c_int::try_from(pid).ok().filter(|p| *p > 1) {
        unsafe { kill(-group, 9) }; // SIGKILL
    }
}

/// one window at a time: two installs at once would write the same files
fn first_instance() -> bool {
    #[cfg(windows)]
    unsafe {
        let name: Vec<u16> = "Local\\nbt-aa-carplay-window".encode_utf16().chain([0]).collect();
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        return !(h.is_null() || GetLastError() == 183); // ERROR_ALREADY_EXISTS; the handle lives until exit
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::io::AsRawFd;
        let path = std::env::temp_dir().join("nbt-carplay.lock");
        let f = match std::fs::File::create(&path) {
            Ok(f) => f,
            Err(_) => return true,
        };
        extern "C" { fn flock(fd: std::os::raw::c_int, operation: std::os::raw::c_int) -> std::os::raw::c_int; }
        const LOCK_EX: std::os::raw::c_int = 2;
        const LOCK_NB: std::os::raw::c_int = 4;
        let ok = unsafe { flock(f.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0;
        if ok {
            std::mem::forget(f); // keep the fd open (and locked) until process exit
        }
        return ok;
    }
    #[allow(unreachable_code)]
    true
}

pub fn run(exe_dir: PathBuf) {
    if crate::test_hook("NBT_GUI_SHOT").is_none() && !first_instance() { // test pictures run next to an open window
        return; // the window is already open
    }
    // left by a job that was ended by force: such a file can hold the Wi-Fi
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if f.file_name().to_str().is_some_and(|n| n.starts_with("nbt-sd-") && n.ends_with(".txt")) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let s = Arc::new(Mutex::new(Shared::default()));
    let dir = exe_dir.clone();
    let app = App { update: Arc::new(Mutex::new(Update::UpToDate)), password: Some(saved_password(&exe_dir)).filter(|p| !p.is_empty() && p != crate::ENTRYNAV2_PASSWORD).unwrap_or_else(|| crate::DEFAULT_PASSWORD.to_string()), remember: true, host_key: std::env::var("NBT_HOST_KEY").unwrap_or_default(), radxa_key: std::env::var("NBT_RADXA_HOST_KEY").unwrap_or_default(), exe_dir, confirm: None, close_warned: false, s: s.clone(), auto: None, tab: 0, wifi: String::new(), wifi_pw: String::new(), remote_addr: String::new(), remote_code: String::new(),
        card: Ok(String::new()), wifi_auto: true, wifi_read: None, wifi_saved: Vec::new(), wifi_note: None, show_wifi_pw: crate::test_hook("NBT_GUI_SHOWPW").is_some(), show_password: crate::test_hook("NBT_GUI_SHOWPW").is_some(),
        shot: crate::test_hook("NBT_GUI_SHOT").map(|p| (PathBuf::from(p), crate::test_hook("NBT_GUI_SHOT_REMOTE").is_some(), std::time::Instant::now())), shot_sent: false,
        en_carplay: crate::test_hook("NBT_GUI_CARPLAY").is_some(), evo_aa: crate::test_hook("NBT_GUI_EVOAA").is_some(), stick: Default::default(), unlock_file: String::new(), cic_cert: String::new(), cic_pkey: String::new(), cic_update: crate::test_hook("NBT_GUI_CICUP").is_some(), cic_rhd: false, cic_new: crate::test_hook("NBT_GUI_CICNEW").is_some(), cic_carplay: crate::test_hook("NBT_GUI_CICAA").is_none(), app_for: None, app_id: None, group: crate::test_hook("NBT_GUI_GROUP").and_then(|g| g.parse::<usize>().ok()).and_then(|g| Unit::ALL.get(g).copied()).unwrap_or(Unit::Nbt), seen_unit: None,
        unlock_then: crate::test_hook("NBT_GUI_UNLOCK").map(|_| &APPS[0]) };
    let mut app = app;
    app.auto = match crate::test_hook("NBT_GUI_TEST").as_deref() {
        Some("install") => Some("install"),
        Some("check") => Some("check"),
        Some("logs") => Some("logs"),
        Some("radxa-check") => Some("radxa-check"),
        _ => None,
    };
    if let Some(t) = crate::test_hook("NBT_GUI_TAB").and_then(|t| t.parse().ok()) {
        app.tab = t; // README pictures of another tab (tests only)
    }
    let test = app.auto.is_some();
    if app.auto == Some("radxa-check") {
        app.tab = 1;
    }
    if app.shot.as_ref().is_some_and(|s| s.1) {
        app.tab = 5;
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(if crate::test_hook("NBT_GUI_SMALL").is_some() { [760.0, 560.0] } else { [900.0, 690.0] }).with_min_inner_size([760.0, 560.0]).with_title(concat!("NBT CarPlay ", env!("CARGO_PKG_VERSION"))).with_icon(icon()).with_active(!test),
        ..Default::default()
    };
    let shot = app.shot.as_ref().map(|s| s.0.with_extension("err"));
    let test = test || shot.is_some();
    let options = eframe::NativeOptions { viewport: options.viewport.with_active(!test), ..options };
    let r = eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            if !test || crate::test_hook("NBT_GUI_PREFETCH").is_some() {
                keep_packages(s.clone(), cc.egui_ctx.clone(), dir);
            }
            look(&cc.egui_ctx);
            watch_car(s, cc.egui_ctx.clone());
            if !test || crate::test_hook("NBT_TEST_LATEST").is_some() {
                look_for_update(&app.update, &cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    );
    if let (Err(e), Some(f)) = (r, shot) {
        let _ = std::fs::write(f, e.to_string()); // tests: why no picture came
    }
}

/// a 32-bit top-down BMP (tests only: the README pictures, made into PNG afterwards)
fn save_bmp(path: &std::path::Path, img: &egui::ColorImage) -> std::io::Result<()> {
    let [w, h] = img.resolution();
    let data = (w * h * 4) as u32;
    let mut b = Vec::with_capacity(54 + data as usize);
    b.extend(b"BM");
    b.extend((54 + data).to_le_bytes());
    b.extend([0u8; 4]);
    b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes());
    b.extend((w as i32).to_le_bytes());
    b.extend((-(h as i32)).to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(32u16.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(data.to_le_bytes());
    b.extend([0u8; 16]);
    for p in img.pixels() {
        b.extend([p.b(), p.g(), p.r(), 255]);
    }
    std::fs::write(path, b)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit { Nbt, Evo, EntryNav2, Mgu }

/// what an app's row offers
#[derive(Clone, Copy, PartialEq)]
enum Btn {
    App,                                                         // Install / Remove over SSH (the job, with its checks)
    Pair((&'static str, &'static str), (&'static str, &'static str)), // two jobs: (action, label), the second asked twice
    Open(&'static str, &'static str),                            // its author's installer on this laptop: (action, label)
    InStore,                                                     // iDrive 7 / 8: picked in the mgu Store on the car
    BuiltIn,                                                     // comes with the row above
}

/// one add-on in the Apps list: its author's official release, installed unchanged (pinned and checked by the job)
struct AppEntry {
    id: &'static str, // also the Remove button's confirm key
    unit: Unit,
    name: &'static str,
    by: &'static str,
    url: &'static str,
    what: &'static str, // one line, always shown
    car: &'static str,  // In the car: where it shows, what it changes, how it comes off
    new: bool,
    carplay: bool,      // EntryNav2: Apple CarPlay
    android_auto: bool, // NBT EVO: Android Auto
    app: Option<&'static str>, // one of the more apps (extras.rs)
    btn: Btn,
    buy: Option<(&'static str, &'static str)>, // the one part it needs: (label, its maker's page)
    page: Option<&'static str>, // its author's own page
}

macro_rules! app {
    ($id:literal, $unit:ident, $name:literal, $by:literal, $url:expr, $what:literal, $car:literal $(, $k:ident: $v:expr)*) => {
        AppEntry { id: $id, unit: Unit::$unit, name: $name, by: $by, url: $url, what: $what, car: $car $(, $k: $v)*,
            ..AppEntry::BASE }
    };
}

impl AppEntry {
    /// a repair, not an app: folded away under Fixes
    fn is_fix(&self) -> bool {
        matches!(self.id, "app-nbt-off" | "app-nbt-knob" | "app-nbt-online")
    }
    const BASE: AppEntry = AppEntry { id: "", unit: Unit::Nbt, name: "", by: "", url: "", what: "", car: "", new: false,
        carplay: false, android_auto: false, app: None, btn: Btn::App, buy: None, page: None };

    /// never proven on a real iDrive 6 / 7 head unit by us: every row but the original NBT's (owner, 2026-12-20)
    fn early(&self) -> bool {
        self.unit != Unit::Nbt
    }

    /// the people in `by`, without the project names in brackets: "Oğuz Karcan (EntryNav2-CarPlay)" -> "Oğuz Karcan"
    fn author(&self) -> String {
        self.by.split('(').map(|p| p.split_once(')').map_or(p, |(_, rest)| rest)).map(str::trim_end).collect()
    }
}

/// shown on every early row, and the same words in the README (a test keeps the two alike)
const EARLY: &str = "Early access: not yet tested on iDrive 6/7";
const IDRIVE7_APPS: &str = "https://github.com/cauliflowermossgrape/idrive7-apps";
const MGU_STORE: &str = "https://github.com/robertnisipeanu/mgu-store";

static APPS: [AppEntry; 26] = [
    app!("app-nbt", Nbt, "CarPlay + Android Auto", "valinet, JayJay3071, nanaisu (nbt-aacp)", UPSTREAM,
        "Apple CarPlay and Android Auto on the NBT screen, by cable or wireless, with the iDrive knob and the steering-wheel buttons.",
        "Coding: REMOTE_HMI on in HU_NBT (TERMINAL_UI too if your NBT has it, never forced). After Install the NBT restarts: keep the ignition on \
        2 minutes. Then tick your phone once, also after an update: phone into the armrest USB port (iPhone unlocked, tap Trust), hold BACK, press OPTION, \
        Settings > Connections > Wired. It adds its own program files; BMW's software stays as it is, and an older version stays \
        next to the new one. Remove takes its files off and restarts the NBT."),
    app!("app-nbt-wireless", Nbt, "Wireless, no phone cable", "valinet, JayJay3071, nanaisu (nbt-aacp)", UPSTREAM,
        "Comes with CarPlay + Android Auto above. Needs a USB Wi-Fi stick. Works: TP-Link Archer T2U Nano, T3U, T3U Nano, Mercusys MA30N. Does not work: Archer T2U, T2U Plus, T2U v3, T3U Plus, T2UB Nano.",
        "New and still being tested by owners. Not sure which stick you have? Put it into this PC: Device Manager > the stick > Properties > Details > Hardware Ids. \
        Right ones: VID_2357 with PID_011E (T2U Nano), PID_012D (T3U) or PID_012E (T3U Nano), or VID_2C4E with PID_010A (MA30N). SSH must work without the unlock stick (NBT Open SSH page > Make SSH permanent): the Wi-Fi stick needs its USB port. \
        1. Wi-Fi stick straight into the armrest USB port, no hub, and it stays there. 2. Pair the phone with the car's Bluetooth; Bluetooth and Wi-Fi on in the phone. \
        3. Hold BACK, press OPTION, Settings > Connections > Wireless: tick the phone. 4. Wait half a minute. From then on it connects by itself. \
        Boxes sold as \"wireless CarPlay\" do not work in the NBT. The old wireless add-on (nbt-wireless) comes off by itself when you click Install above.",
        new: true, buy: Some(("Get the Wi-Fi stick: TP-Link Archer T3U Nano (AC1300)", ADAPTER)), btn: Btn::BuiltIn),
    app!("app-nbt-mynbt", Nbt, "myNBT Apps (pick yours)", "Kammelleon (myNBT-iD4-Apps)", MYNBT,
        "Apps under Vehicle information: performance dashboard, acceleration timer, trip and fuel, G-Force, temperatures, boost, tuning health, fault codes, xDrive.",
        "Coding: REMOTE_HMI and TERMINAL_UI on in HU_NBT. Opens its author's own app manager on this laptop (checked, unchanged). In it: \
        Auto-connect finds the head unit, type its root password, Connect, pick an app, Install, Restart NBT; ignition on for 2 minutes \
        after that. Apps come off in the same manager. Leave its \"Android Auto and CarPlay\" alone: it would replace the CarPlay \
        installed here. Not yet tried by us next to our CarPlay.",
        new: true, btn: Btn::Open("mynbt-apps", "Open app manager")),
    app!("app-nbt-off", Nbt, "NBT restarts again and again", "esysmax", ESYSMAX,
        "First take the phone and the Wi-Fi stick out. Still restarting? Make this USB stick: with it in, iDrive starts without CarPlay.",
        "A FAT32 USB stick into this laptop, then the button: it adds one small file (disable_aacp.txt) and changes nothing else on the stick. In the car: stick into \
        the NBT's USB port, then click Reboot head unit (ENET cable, needs no SSH) or hold the volume knob until iDrive goes off and starts again. \
        No reaction? Lock the car, key away, 10 to 30 minutes. Then click Remove. Its authors have \
        not tried this stick in a car yet; without USB sticks and phone Remove works too as soon as iDrive stays on for a minute.",
        new: true, btn: Btn::Open("off-stick", "Make emergency stick")),
    app!("app-nbt-knob", Nbt, "iDrive controller fix", "esysmax", ESYSMAX,
        "Only if CarPlay works but the iDrive controller does nothing in it (older NBT software).",
        "Fix adds one setting line for the controller and restarts the NBT: then try the controller in CarPlay. \
        Undo takes the line out again and restarts.",
        btn: Btn::Pair(("knob-fix", "Fix"), ("knob-unfix", "Undo"))),
    app!("app-nbt-online", Nbt, "BMW online services", "esysmax", ESYSMAX,
        "Only if My BMW, remote lock, BMW Online or the automatic clock stopped after you opened SSH with the USB stick.",
        "The stick's unlock file stays on the NBT and blocks BMW's online connection. Fix stops it from starting and restarts \
        the NBT; CarPlay stays. It needs SSH on port 22 (Make SSH permanent) and stops if that is missing. Undo puts it back. \
        Owners fixed their cars this way; SSH gone afterwards = use the stick again.",
        new: true, btn: Btn::Pair(("online-fix", "Fix"), ("online-undo", "Undo"))),
    app!("app-evo-ssh", Evo, "Turn SSH on (once per car)", "Xayanix (nbt-evo-ssh-unlocker)", "https://github.com/Xayanix/nbt-evo-ssh-unlocker",
        "Its author's tool turns root SSH on over the ENET cable. NBT EVO software 007.xxx only: the app checks that first.",
        "The app first reads the head unit's software version (read only): anything but 007.xxx is refused, because the \
        tool's file would stop that head unit from starting. Then it opens the tool (checked, unchanged; it needs Python 3, \
        the app says how to get it). In it: Offline self-test, Detect, Test (shows the VIN), tick I understand the risk, \
        Unlock SSH, type UNLOCK. A battery charger on the car. The head unit restarts in about 50 s; then leave Root \
        password empty and click Check. To close SSH again: the tool's Restore factory (revert). It never touches FSC codes.",
        new: true, btn: Btn::Open("evo-ssh", "Open SSH tool")),
    app!("app-evo-bavssh", Evo, "Turn SSH on (until restart)", "ssh.bavarian-aa.uk (Bavarian SSH Client, free)", BAVSSH,
        "Another free way: its author's client finds the car over the ENET cable and opens SSH until the next restart.",
        "Opens its author's own program on this laptop (the official download, checked, unchanged; no Python needed). If \
        Windows warns: More info, Run anyway. In it: leave Car IP blank, Enable SSH. Nothing is kept on the head unit: after a \
        restart SSH is closed again, so open it again before the next install. Then leave Root password empty and click Check. \
        It is free: if anyone sells it to you, it is a scam.",
        new: true, btn: Btn::Open("bav-ssh", "Open SSH client")),
    app!("app-evo-cpa", Evo, "CarPlay Advanced Settings", "st1ng (nbtevo-carplay-advanced)", NBTEVO,
        "Full-screen CarPlay, the iDrive knob in it, directions in the cluster and HUD.",
        "It does not turn CarPlay on: CarPlay must already work on the car. After Install iDrive restarts with it. One of \
        CarPlay Advanced and Android Auto at a time: Remove the other first. Remove takes it off and restarts iDrive."),
    app!("app-evo-aa", Evo, "Android Auto", "nanaisu (NBT-AAD)", NBTAAD,
        "Android Auto on the screen, over the car's CarPlay Wi-Fi. CarPlay must already work.",
        "Connect the Android phone the way wireless CarPlay connects. It adds the Android Auto program, its menu and a \
        firewall rule for it; Remove takes them off and puts the firewall file back as it was. One of CarPlay Advanced and \
        Android Auto at a time.",
        new: true, android_auto: true),
    app!("app-evo-hud", Evo, "HUD Plus", "LeongKY (HUD Plus)", HUDPLUS,
        "More head-up display pages: shift light, navigation and driving data. Cars with the factory HUD.",
        "Tested on X5 F15 and 3 Series F30; the HUD layout is found by itself. After Install iDrive restarts by itself: \
        My Vehicle > HUD Plus > tick HUD+ Enable. Untick it before you update or remove. Remove moves it aside (its settings \
        are kept) and restarts iDrive.",
        new: true, app: Some("hudplus")),
    app!("app-evo-id6", Evo, "ID6 Apps (pick yours)", "CalgonDD (Custom-ID6-Apps)", ID6APPS,
        "18 apps under My Vehicle, 36 looks: boost, shift light, temperatures, tyres, fault codes, service history, 0-100 timer and more. iDrive 6.",
        "Opens its author's own installer on this laptop (checked, unchanged; about 780 MB the first time, so click it once at home). In it: Find car (it fills in \
        the password and the screen size), add your apps, Install, then restart iDrive with the volume knob. Apps \
        come off in the same installer. Leave Strobe (MStrobe) and MApps off: they flash the car's outside lights. xDrive and DPF are test versions that change things on the car (xDrive, particle filter).",
        new: true, btn: Btn::Open("id6-installer", "Open installer")),
    app!("app-en-aa", EntryNav2, "Android Auto", "Jiraiya43 (EntryNav2-Android-Auto)", ENTRYNAV2,
        "Android Auto on the EntryNav2 screen.",
        "Plug the Android phone into the car's USB port. Can sit next to Apple CarPlay. If Android Auto runs, stop it first in \
        iDrive (Media > Android Auto) before an update. Remove takes its files off and restarts the unit."),
    app!("app-en-cp", EntryNav2, "Apple CarPlay", "Oğuz Karcan (EntryNav2-CarPlay)", ENCARPLAY,
        "Apple CarPlay on the EntryNav2 screen, over the USB cable. Still being tested by its author.",
        "Plug the iPhone into the car's USB port (unlocked, tap Trust). Can sit next to Android Auto. Remove takes its files \
        off and restarts the unit.",
        new: true, carplay: true, page: Some(crate::encarplay::PROJECT)),
    app!("app-en-boost", EntryNav2, "BoostDeck", "CallMeLewis (EntryNav-Apps)", ENAPPS,
        "Eight live engine readings: boost, air-fuel ratio, temperatures. Made on a B58 engine.",
        "Its own check runs first: if it says no (for example: restart the unit first), nothing is installed and you see why. \
        After the restart: My Vehicle > BoostDeck. It only reads values. Remove keeps its settings.",
        new: true, app: Some("boostdeck")),
    app!("app-en-shift", EntryNav2, "ShiftDeck", "CallMeLewis (EntryNav-Apps)", ENAPPS,
        "Rev bar with shift lights, and road speed.",
        "Its own check runs first. After the restart: My Vehicle > ShiftDeck. It only reads values. Remove keeps its settings.",
        new: true, app: Some("shiftdeck")),
    app!("app-en-codes", EntryNav2, "Engine Fault Codes", "CallMeLewis (EntryNav-Apps)", ENAPPS,
        "Read and clear the engine's fault codes on the screen.",
        "Its own check runs first. After the restart: My Vehicle > Engine Fault Codes. Clearing deletes the codes in the \
        engine computer: read them first. Remove keeps its settings.",
        new: true, app: Some("engine-codes")),
    app!("app-mgu-ssh", Mgu, "1. Turn SSH on (once per car)", "cauliflowermossgrape (idrive7-8-ssh-root, MGU-SSH)",
        "https://github.com/cauliflowermossgrape/idrive7-8-ssh-root",
        "Its author's tool turns root SSH on for good over the ENET cable. Once per head unit: never again after it worked.",
        "Opens MGU-SSH (checked, unchanged) as administrator: Windows asks, answer Yes. In it: 1. back up the coding first \
        (its preflight, or E-Sys): the flash clears the head unit's coding and its Digital Key pairings. 2. A battery \
        charger on the car, ignition on, ENET cable in, then its one-click flow: it flashes, turns SSH on for good and saves \
        root's key. 3. Settings reset afterwards? Recode the head unit from your backup (E-Sys). Never run the flash again: \
        SSH stopped answering = its Enable (no flash); stuck on the programming screen = its Recovery > exit-prog. Never on \
        a head unit that keeps restarting. The key it saves stays in its folder here, and step 2 uses it by itself.",
        new: true, btn: Btn::Open("mgu-ssh", "Open SSH tool")),
    app!("app-mgu-store", Mgu, "2. mgu Store (every app below)", "Robert Nisipeanu and IterioDev (mgu-store)", MGU_STORE,
        "An app store on the car's screen: every app below is picked, installed, updated and removed there.",
        "Open installer opens its author's installer in a window of its own (this laptop needs internet). It finds the head \
        unit (the car's Wi-Fi hotspot or the ENET cable), signs in with the key step 1 saved (or asks for the key file), \
        installs the Store and asks to \
        restart the head unit: answer y. Then the Store tile is under Apps on the screen. Remove takes off everything the \
        Store put on the head unit (it lists it and asks first). Once a day the Store sends an anonymous usage count: \
        Store > Settings > Share usage statistics turns it off.",
        new: true, btn: Btn::Pair(("mgu-first-install", "Open installer"), ("mgu-uninstall", "Remove"))),
    app!("app-mgu-redline", Mgu, "Redline, G-Force, timers, dyno", "cauliflowermossgrape (idrive7-apps)", IDRIVE7_APPS,
        "Rev bar and shift lights (also on the HUD), G-meter, 0-100 and drag timers, virtual dyno, brake test, oil warm-up guide.",
        "In the Store (source idrive7-apps), iDrive 7. They draw at 60 frames a second with their own renderer. Use them \
        parked or on a closed track.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-vitals", Mgu, "M Vitals, Live Data, Service", "cauliflowermossgrape (idrive7-apps)", IDRIVE7_APPS,
        "Sport gauges (boost, fuel pressures, timing, misfires, tyres), your own gauge screens and trips, the service items, ZF 8HP gearbox data.",
        "In the Store (idrive7-apps), iDrive 7. These only read the car's values.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-edrive", Mgu, "eDrive", "cauliflowermossgrape (idrive7-apps)", IDRIVE7_APPS,
        "Plug-in hybrids: real electric range, battery health, a charge log, live battery power and temperatures.",
        "In the Store (idrive7-apps), iDrive 7. It only reads the car's values.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-scan", Mgu, "Fault Scanner, Engine Config, Ambient", "cauliflowermossgrape (idrive7-apps)", IDRIVE7_APPS,
        "Fault codes of every control unit, the exhaust flap by driving mode, ambient light colour by driving mode.",
        "In the Store (idrive7-apps), iDrive 7. These send commands to the car: Fault Scanner can clear the fault memory of \
        every control unit (read the codes first, it asks twice); Engine Config's exhaust flap comes switched off (Disarmed) \
        until you arm it; Ambient sets only the light's colour.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-doom", Mgu, "Doom", "cauliflowermossgrape (idrive7-apps)", IDRIVE7_APPS,
        "Doom (with the free Freedoom levels) for when you are parked.",
        "In the Store (idrive7-apps), iDrive 7. The head unit restarts once at the end of its install, so the game can have \
        the iDrive controller.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-maps", Mgu, "Maps on cluster", "Robert Nisipeanu (idrive-apps)", "https://github.com/robertnisipeanu/idrive-apps",
        "Your phone's CarPlay or Android Auto map on the instrument cluster, and on the HUD (experimental).",
        "In the Store (source idrive-apps), iDrive 7 and 8. Restart the head unit when the Store asks, then in the car's \
        settings: Instrument cluster > Central display area > Map view. It patches the head unit's CarPlay program (and \
        Android Auto's where it can); Remove in the Store takes the patch off.",
        new: true, btn: Btn::InStore),
    app!("app-mgu-more", Mgu, "car-apps, System Monitor", "IterioDev (car-apps), hexlay (idrive7-system-monitor)", "https://github.com/IterioDev/car-apps",
        "More apps and tools: car-apps mostly for iDrive 8, System Monitor (the head unit's own load) for iDrive 7.",
        "In the Store: both are sources it comes with. Any other GitHub app source can be added in the Store (Sources > Add source).",
        new: true, btn: Btn::InStore),
];

impl Unit {
    const ALL: [Unit; 4] = [Unit::Nbt, Unit::Evo, Unit::EntryNav2, Unit::Mgu];
    fn arg(self) -> &'static str {
        match self { Unit::Nbt => "nbt", Unit::Evo => "evo", Unit::EntryNav2 => "entrynav2", Unit::Mgu => "mgu" }
    }
    fn note(self) -> &'static str {
        match self {
            Unit::Nbt => "BMW and MINI. ENET cable. SSH closed? Install opens it with a USB stick.",
            Unit::Evo => "ENET cable. SSH closed? One of the first two rows turns it on; \
                SSH already open: its root password below.",
            Unit::EntryNav2 => "ENET cable. SSH must already be open. The app logs in by itself with EntryNav2's default password; another one (from BMW or your SSH unlock): type it below.",
            Unit::Mgu => "MGU head unit. Two steps: turn SSH on once (first row), \
                then the mgu Store: every app is picked on the car's screen.",
        }
    }
    fn years(self) -> &'static str {
        match self {
            Unit::Nbt => "iDrive 4, 2013 to 2016", Unit::Evo => "iDrive 5 and 6, 2016 to 2019",
            Unit::EntryNav2 => "iDrive 6 Entry, F and G series", Unit::Mgu => "most G series from 2019",
        }
    }
    /// what must be right before the first Install
    fn before(self) -> &'static [&'static str] {
        match self {
            Unit::Nbt => &[
                "1. Windows laptop on its charger, ENET cable from the laptop to the car's OBD port.",
                "2. Car battery good (or a charger on it), ignition ON, iDrive fully started.",
                "3. SSH open: the NBT Open SSH page (HU Tool unlock file on a USB stick in the NBT's USB port, armrest), or FeatureInstaller (FC).",
                "4. Coding: REMOTE_HMI on in HU_NBT (E-Sys; save the old coding first). TERMINAL_UI too if your NBT has it: some work without it. Never force it.",
                "5. Click Check first, then Install on your app. Keep the ignition on 2 minutes after the restart.",
                "6. Stick out, iPhone in (unlocked), tap Trust. First connection up to 3 minutes.",
            ],
            Unit::Evo => &[
                "1. Windows laptop on its charger, ENET cable to the car's OBD port. Car battery good, ignition ON, iDrive fully started.",
                "2. Only for cars where CarPlay ALREADY works: this does NOT activate CarPlay.",
                "3. CarPlay Advanced Settings or Android Auto, one of them at a time: to change, click Remove on the one that is on first.",
                "4. SSH must be open: the first two rows turn it on; then type its root password above.",
            ],
            Unit::EntryNav2 => &[
                "1. Windows laptop on its charger, ENET cable to the car's OBD port. Car battery good, ignition ON, iDrive fully started.",
                "2. Its SSH must already be open: the app tries EntryNav2's default password by itself, or type yours above.",
                "3. Android Auto and Apple CarPlay are separate apps, both can be on the car. If Android Auto runs, stop it first in iDrive (Media > Android Auto).",
            ],
            Unit::Mgu => &["Each button opens its author's own installer in a window of its own: it finds the car and asks its questions there."],
        }
    }
    fn short(self) -> &'static str {
        match self { Unit::Nbt => "NBT", Unit::Evo => "NBT EVO", Unit::EntryNav2 => "EntryNav2", Unit::Mgu => "iDrive 7 / 8" }
    }
}

impl Unit {
    fn name(self) -> &'static str {
        match self {
            Unit::Nbt => "NBT (iDrive 4)", Unit::Evo => "NBT EVO (iDrive 5/6)", Unit::EntryNav2 => "EntryNav2",
            Unit::Mgu => "iDrive 7/8 (MGU)",
        }
    }
}

/// the default password to show for the picked head unit; None: keep the box (typed, saved or left empty)
fn default_for(g: Unit, now: &str) -> Option<&'static str> {
    let d = match g {
        Unit::Nbt | Unit::Evo => crate::DEFAULT_PASSWORD,
        Unit::EntryNav2 => crate::ENTRYNAV2_PASSWORD,
        Unit::Mgu => return None,
    };
    [crate::DEFAULT_PASSWORD, crate::ENTRYNAV2_PASSWORD].contains(&now).then_some(d)
}

/// which head unit the last job saw, from its own lines (None before the first job)
fn unit_kind(log: &str) -> Option<Unit> {
    if log.contains("NBT EVO head unit") {
        Some(Unit::Evo)
    } else if log.contains("EntryNav2 head unit") {
        Some(Unit::EntryNav2)
    } else if log.contains("parts of an NBT EVO") {
        None // an NBT EVO the NBT check refused: not an NBT, whatever it printed before
    } else if log.contains("System: QNX") {
        Some(Unit::Nbt)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(windows))]
    #[test]
    fn stop_ends_the_job_and_its_download() {
        use std::io::{BufRead, Read};
        use std::os::unix::process::CommandExt;
        let mut job = std::process::Command::new("sh").args(["-c", "sleep 60 & echo started; wait"])
            .process_group(0).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut out = std::io::BufReader::new(job.stdout.take().unwrap());
        out.read_line(&mut String::new()).unwrap();
        let t = std::time::Instant::now();
        super::stop_group(job.id());
        assert!(!job.wait().unwrap().success());
        out.read_to_end(&mut Vec::new()).unwrap(); // ends only when the sleep, which holds the pipe too, is gone
        assert!(t.elapsed().as_secs() < 10);
    }

    /// a password box in a window of its own, driven by clicks as a person does
    #[test]
    fn password_shows_copies_and_pastes() {
        use super::egui::{self, Event, OutputCommand, Pos2, ViewportCommand};
        let (ctx, mut text, mut show) = (egui::Context::default(), "abc".to_string(), false);
        let frame = |events: Vec<Event>, text: &mut String, show: &mut bool| {
            let input = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
            #[allow(deprecated)]
            let mut out = ctx.run_ui(input, |ui| super::secret(ui, text, "", 200.0, show));
            out.textures_delta.clear();
            let mut at = std::collections::HashMap::new();
            fn walk(s: &egui::Shape, at: &mut std::collections::HashMap<String, Pos2>) {
                match s {
                    egui::Shape::Text(t) => { at.insert(t.galley.text().to_string(), t.pos + t.galley.size() / 2.0); }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, at)),
                    _ => {}
                }
            }
            out.shapes.iter().for_each(|s| walk(&s.shape, &mut at));
            let copied = out.platform_output.commands.iter().find_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None });
            let paste = out.viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::RequestPaste));
            (at, copied, paste)
        };
        let click = |pos: Pos2, button| [true, false].map(|pressed| vec![Event::PointerMoved(pos), Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]);
        let (left, right) = (egui::PointerButton::Primary, egui::PointerButton::Secondary);
        frame(vec![], &mut text, &mut show);
        let press = |label: &str, button, text: &mut String, show: &mut bool| {
            let (at, ..) = frame(vec![], text, show);
            let pos = *at.iter().find(|(t, _)| t.as_str() == label).unwrap_or_else(|| panic!("{label} not on screen: {:?}", at.keys())).1;
            let (mut copied, mut paste) = (None, false);
            for e in click(pos, button).into_iter().chain([vec![], vec![]]) {
                let (_, c, p) = frame(e, text, show);
                copied = copied.or(c);
                paste |= p;
            }
            (copied, paste)
        };
        let dots = "\u{2022}".repeat(3);
        press(&dots, right, &mut text, &mut show);
        assert_eq!(press("Copy", left, &mut text, &mut show).0, None); // hidden: not copied
        press("Show", left, &mut text, &mut show);
        assert!(show);
        press("abc", right, &mut text, &mut show);
        assert_eq!(press("Copy", left, &mut text, &mut show).0.as_deref(), Some("abc"));
        press("abc", right, &mut text, &mut show);
        assert!(press("Paste", left, &mut text, &mut show).1);
        frame(vec![Event::Paste("XY".into())], &mut text, &mut show); // what Windows sends back
        assert!(text.contains("XY"), "{text}");
        press("Hide", left, &mut text, &mut show);
        assert!(!show);
    }

    #[test]
    fn unlock_then_install_steps() {
        use super::unlock_step as u;
        assert_eq!(u(None, false, "", false), None); // waiting for the stick's SSH
        assert_eq!(u(Some(31), false, "", false), Some("ssh-open"));
        assert_eq!(u(Some(31), true, "ssh-open", false), None); // running
        assert_eq!(u(Some(31), false, "ssh-open", true), Some("install")); // stored or not: Install works on port 31
        assert_eq!(u(None, false, "ssh-open", true), Some("install")); // the unit restarted: Install looks for it
        assert_eq!(u(Some(22), false, "check", true), Some("install")); // SSH open already
    }

    #[test]
    fn early_access_rows() {
        use super::{Unit, APPS, EARLY};
        // every NBT EVO, EntryNav2 and iDrive 7/8 row says it; the original NBT's rows do not
        assert!(APPS.iter().all(|a| a.early() == (a.unit != Unit::Nbt)));
        assert_eq!(APPS.iter().filter(|a| a.early()).count(), 20);
        let readme = include_str!("../README.md");
        assert!(readme.matches(EARLY).count() >= 6, "the README names the early-access line at the top and in each iDrive 6/7 section");
    }

    #[test]
    fn update_from_githubs_answer() {
        use super::{update_from, Update};
        let tag = |v: &str| format!("https://github.com/kdrcoding/bmw-headunit-carplay/releases/tag/v{v}");
        assert_eq!(update_from(&tag("1.1.10"), "1.1.9"), Update::New("1.1.10".into()));
        assert_eq!(update_from(&tag("1.1.4"), "1.1.4"), Update::UpToDate);
        assert_eq!(update_from(&tag("1.1.4"), "1.2.0"), Update::UpToDate); // a test build
        for bad in ["", "https://hotel.example/login", &tag("1.1"), &tag("1.1.5/../x")] {
            assert_eq!(update_from(bad, "1.1.4"), Update::NoAnswer, "{bad}");
        }
    }

    #[test]
    fn password_box_follows_the_head_unit() {
        use super::{default_for, Unit};
        use crate::{DEFAULT_PASSWORD as NBT, ENTRYNAV2_PASSWORD as EN2};
        assert_eq!(default_for(Unit::EntryNav2, NBT), Some(EN2));
        assert_eq!(default_for(Unit::Nbt, EN2), Some(NBT));
        assert_eq!(default_for(Unit::Evo, EN2), Some(NBT));
        assert_eq!(default_for(Unit::Mgu, EN2), None);
        assert_eq!(default_for(Unit::EntryNav2, "my own"), None); // typed or saved: never replaced
        assert_eq!(default_for(Unit::EntryNav2, ""), None); // left empty on purpose (FeatureInstaller)
    }

    #[test]
    fn unit_kind_from_the_log() {
        use super::{unit_kind, Unit};
        assert_eq!(unit_kind(""), None);
        assert_eq!(unit_kind("System: QNX 6.5.0\n  ok      HMI data directory"), Some(Unit::Nbt));
        assert_eq!(unit_kind("System: QNX 6.5.0\nERROR: This head unit has parts of an NBT EVO"), None);
        assert_eq!(unit_kind("NBT EVO head unit: Android Auto 1.9.134"), Some(Unit::Evo));
        assert_eq!(unit_kind("EntryNav2 head unit: Android Auto 1.0.0"), Some(Unit::EntryNav2));
    }

    #[test]
    fn remote_address_and_code() {
        assert_eq!(super::remote_target(" 100.64.1.2 ", "482913"), Some(("100.64.1.2".into(), 2222, "482913".into())));
        assert_eq!(super::remote_target("100.64.1.2:2290", "000001"), Some(("100.64.1.2".into(), 2290, "000001".into())));
        for (addr, code) in [(":2290", "123456"), ("host:0", "123456"), ("host:no", "123456"), ("host", "12345"), ("host", "12345x")] {
            assert!(super::remote_target(addr, code).is_none());
        }
        assert_eq!(super::remote_target("100.64.1.2", " "), None); // both needed, else the car on this laptop's cable
        assert_eq!(super::remote_target("100.64.1.2:x", "1"), None);
    }
    #[test]
    fn progress_counts_files() {
        assert_eq!(super::progress("nothing"), None);
        let mut l = String::from("SD card: X\n");
        for p in ["  card Writing 1%", "  card Writing 50%"] {
            super::push_line(&mut l, p);
        }
        assert_eq!((l.as_str(), super::progress(&l)), ("SD card: X\n  card Writing 50%\n", Some(0.5)));
        let log = "Package v1, 4 files\n  write a 1 bytes\n  same  b 2 bytes\n";
        assert_eq!(super::progress(log), Some(0.5));
        assert_eq!(super::progress("Package v1, 1 files\n  write a\n  write b\n"), Some(1.0));
    }
}

/// "2026-12-15 18:04:05" without a date crate (days -> civil date, Howard Hinnant's algorithm)
fn utc_now() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = ((t / 86_400) as i64, t % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}
