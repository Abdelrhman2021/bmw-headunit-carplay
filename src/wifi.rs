//! "Use this laptop's Wi-Fi": the name and password Windows has saved for the Wi-Fi this laptop is on, for the Radxa's
//! SD card. Read only when the Wireless tab asks, kept in the window's two boxes, never sent or saved anywhere else.
use crate::{system_cmd, test_hook};

/// a tag's text in Windows' own Wi-Fi profile (XML)
fn tag(xml: &str, name: &str) -> Option<String> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let text = &xml[from..from + xml[from..].find(&format!("</{name}>"))?];
    Some(text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"))
}

/// the password in a profile: "" for an open Wi-Fi, None when there is none to use (a company login, or Windows keeps it)
fn password(xml: &str) -> Option<String> {
    if tag(xml, "authentication").as_deref() == Some("open") && tag(xml, "encryption").as_deref() == Some("none") {
        return Some(String::new());
    }
    (tag(xml, "keyType").as_deref() == Some("passPhrase") && tag(xml, "protected").as_deref() == Some("false")).then(|| tag(xml, "keyMaterial"))?
}

/// name and password of the Wi-Fi this laptop is on, or why the user types them
pub(crate) fn this_laptop() -> Result<(String, String), String> {
    let (ssid, pass) = if let Some(t) = test_hook("NBT_TEST_WIFI") {
        let (s, p) = t.split_once('|').ok_or("This laptop is not on Wi-Fi now: pick or type your home Wi-Fi.")?;
        (s.to_string(), p.to_string())
    } else {
        read()?
    };
    crate::radxa::wifi_ok(&ssid, &pass)?;
    Ok((ssid, pass))
}

/// every Wi-Fi saved on this laptop that the Radxa can take, with its password: also when the laptop is on a cable now
pub(crate) fn saved() -> Vec<(String, String)> {
    let mut all: Vec<_> = if let Some(t) = test_hook("NBT_TEST_WIFI_SAVED") {
        t.split(';').filter_map(|w| w.split_once('|')).map(|(s, p)| (s.to_string(), p.to_string())).collect()
    } else {
        #[cfg(windows)]
        let found = profiles();
        #[cfg(not(windows))]
        let found: Vec<String> = vec![];
        found.iter().filter_map(|x| Some((name(x)?, password(x)?))).collect()
    };
    all.retain(|(s, p)| crate::radxa::wifi_ok(s, p).is_ok());
    all.sort_by_key(|(s, _)| s.to_lowercase());
    all.dedup_by(|a, b| a.0 == b.0);
    all
}

/// the Wi-Fi's own name in a profile (the profile's name can be another)
fn name(xml: &str) -> Option<String> {
    let hex = tag(xml, "hex")?;
    let bytes = (0..hex.len() / 2).map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok()
}

#[cfg(not(windows))]
fn read() -> Result<(String, String), String> {
    Err("Type your home Wi-Fi.".into())
}

#[cfg(windows)]
fn read() -> Result<(String, String), String> {
    // the way that needs no location permission (Windows 11 24H2 asks for one on the older call); as hex: any letters
    let ps = "$n=[Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,ContentType=WindowsRuntime];\
        $n::GetConnectionProfiles()|?{$_.IsWlanConnectionProfile -and $_.GetNetworkConnectivityLevel() -ne 'None'}|\
        %{[BitConverter]::ToString([Text.Encoding]::UTF8.GetBytes($_.WlanConnectionProfileDetails.GetConnectedSsid())).Replace('-','')}";
    let out = system_cmd(r"System32\WindowsPowerShell\v1.0\powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", ps])
        .stdin(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let hex = out.lines().map(str::trim).find(|l| !l.is_empty()).ok_or("This laptop is not on Wi-Fi now: pick or type your home Wi-Fi.")?;
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    let ssid = String::from_utf8_lossy(&bytes).into_owned();
    let pass = profiles().iter().filter(|x| tag(x, "hex").is_some_and(|h| h.eq_ignore_ascii_case(hex))).find_map(|x| password(x))
        .ok_or_else(|| format!("Windows does not give the password of \"{ssid}\": type your home Wi-Fi."))?;
    Ok((ssid, pass))
}

/// every Wi-Fi profile saved on this laptop, as Windows' XML
#[cfg(windows)]
fn profiles() -> Vec<String> {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    type Open = unsafe extern "system" fn(u32, *mut c_void, *mut u32, *mut *mut c_void) -> u32;
    type Close = unsafe extern "system" fn(*mut c_void, *mut c_void) -> u32;
    type Enum = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut u8) -> u32;
    type List = unsafe extern "system" fn(*mut c_void, *const u8, *mut c_void, *mut *mut u8) -> u32;
    type Get = unsafe extern "system" fn(*mut c_void, *const u8, *const u16, *mut c_void, *mut *mut u16, *mut u32, *mut u32) -> u32;
    type Free = unsafe extern "system" fn(*mut c_void);
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(lib: *mut c_void, name: *const u8) -> *mut c_void;
    }
    let mut all = Vec::new();
    // loaded here, not linked: a Windows without the Wi-Fi service has no wlanapi.dll, and the app must still start there
    let name: Vec<u16> = "wlanapi.dll\0".encode_utf16().collect();
    // SAFETY: the types are wlanapi.h's; the sizes below are those of WLAN_INTERFACE_INFO (532) and WLAN_PROFILE_INFO (516),
    // each in a list after two u32; every pointer Windows returned is checked before it is read and freed with its own call
    unsafe {
        let lib = LoadLibraryExW(name.as_ptr(), null_mut(), 0x800); // from System32 only
        if lib.is_null() {
            return all;
        }
        let f = |n: &[u8]| GetProcAddress(lib, n.as_ptr());
        let p = [f(b"WlanOpenHandle\0"), f(b"WlanCloseHandle\0"), f(b"WlanEnumInterfaces\0"), f(b"WlanGetProfileList\0"), f(b"WlanGetProfile\0"), f(b"WlanFreeMemory\0")];
        if p.iter().any(|p| p.is_null()) {
            return all;
        }
        let open: Open = std::mem::transmute(p[0]);
        let close: Close = std::mem::transmute(p[1]);
        let adapters: Enum = std::mem::transmute(p[2]);
        let list: List = std::mem::transmute(p[3]);
        let get: Get = std::mem::transmute(p[4]);
        let free: Free = std::mem::transmute(p[5]);
        let (mut version, mut h, mut ads) = (0u32, null_mut(), null_mut());
        if open(2, null_mut(), &mut version, &mut h) != 0 {
            return all;
        }
        if adapters(h, null_mut(), &mut ads) == 0 && !ads.is_null() {
            for a in 0..*(ads as *const u32) as usize {
                let guid = ads.add(8 + a * 532);
                let mut names = null_mut();
                if list(h, guid, null_mut(), &mut names) != 0 || names.is_null() {
                    continue;
                }
                for i in 0..*(names as *const u32) as usize {
                    let (mut xml, mut flags, mut access) = (null_mut(), 4u32, 0u32); // 4: the password readable, where Windows allows it
                    if get(h, guid, names.add(8 + i * 516) as *const u16, null_mut(), &mut xml, &mut flags, &mut access) == 0 && !xml.is_null() {
                        let len = (0..).take_while(|&n| *xml.add(n) != 0).count();
                        all.push(String::from_utf16_lossy(std::slice::from_raw_parts(xml, len)));
                        free(xml as _);
                    }
                }
                free(names as _);
            }
            free(ads as _);
        }
        close(h, null_mut());
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_only_when_windows_gives_it() {
        let x = |auth: &str, enc: &str, key: &str| format!("<WLANProfile><SSIDConfig><SSID><hex>486F6D65</hex><name>Home</name></SSID></SSIDConfig><MSM><security>\
            <authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption></authEncryption>{key}</security></MSM></WLANProfile>");
        let key = |kind: &str, hidden: bool, k: &str| format!("<sharedKey><keyType>{kind}</keyType><protected>{hidden}</protected><keyMaterial>{k}</keyMaterial></sharedKey>");
        assert_eq!(password(&x("WPA2PSK", "AES", &key("passPhrase", false, "a&amp;b&lt;12345"))).as_deref(), Some("a&b<12345"));
        assert_eq!(password(&x("WPA2PSK", "AES", &key("passPhrase", true, "01000000D08C"))), None); // encrypted: never used as a password
        assert_eq!(password(&x("WPA2", "AES", "")), None); // a company login
        assert_eq!(password(&x("open", "none", "")).as_deref(), Some(""));
        assert_eq!(tag(&x("open", "none", ""), "hex").as_deref(), Some("486F6D65"));
        assert_eq!(name(&x("open", "none", "")).as_deref(), Some("Home"));
        assert_eq!(name("<SSID><hex>4éF</hex></SSID>"), None);
    }
}
