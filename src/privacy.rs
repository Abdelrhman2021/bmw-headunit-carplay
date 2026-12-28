//! Personal data out of saved log zips: owners attach them to public issues. Line by line, by what stands before a value
//! (a road, a phone's name, a password) and by what a word looks like (a VIN, a device address, a phone number). It knows the
//! lines these logs have, no more: the app asks the owner to look through the zip as well.

const GONE: &[u8] = b"<removed>";
/// a name in double quotes follows
const NAMES: [&str; 8] = ["ssid=", "access point ", "wifi: ", "wi-fi ", "mdns: ", "re-announced ", "iphone ", "name: "];
/// `key=value` or `key: value`
const SECRETS: [&str; 8] = ["passphrase", "password", "psk", "serial", "serial number", "serial_number", "udid", "imei"];
const PLACES: [&str; 5] = ["lat", "latitude", "lon", "longitude", "lng"];
/// the rest of the line is personal
const TAILS: [&str; 5] = ["hostid ", "airplay: identity ", "airplay: new identity ", "$gprmc,", "$gpgga,"];
const PAIRED: [&str; 3] = ["pair-setup m5: iphone ", "pair-verify: iphone ", "pair-verify done: iphone "];
/// the instrument cluster's telephone lists
const CALLS: [&str; 6] = ["recent calls", "favourites", "incoming call", "dialling", "call ended", "dial "];

pub(crate) fn scrub(data: &[u8]) -> Vec<u8> {
    data.split_inclusive(|b| *b == b'\n').flat_map(line).collect()
}

fn find(text: &[u8], what: &str, from: usize) -> Option<usize> {
    text.get(from..)?.windows(what.len()).position(|w| w.eq_ignore_ascii_case(what.as_bytes())).map(|p| p + from)
}

fn line(raw: &[u8]) -> Vec<u8> {
    let end = raw.iter().rposition(|b| !matches!(b, b'\r' | b'\n')).map_or(0, |p| p + 1);
    let mut l = raw[..end].to_vec();
    for road in ["road=", "next: type "] {
        if let Some(at) = find(&l, road, 0) {
            let open = l[at..].iter().position(|b| *b == b'\'').map(|p| p + at + 1);
            let close = l.iter().rposition(|b| *b == b'\'');
            if let (Some(a), Some(b)) = (open, close) {
                if a < b {
                    l.splice(a..b, GONE.iter().copied());
                }
            }
        }
    }
    if find(&l, "[cluster]", 0).is_some() && CALLS.iter().any(|c| find(&l, c, 0).is_some()) {
        let list = find(&l, ", list ", 0).and_then(|p| find(&l, ": ", p)).map(|p| p + 2);
        if let Some(a) = list.or_else(|| find(&l, "dial ", 0).map(|p| p + 5)) {
            l.truncate(a);
            l.extend(GONE);
        }
    }
    for t in TAILS {
        if let Some(a) = find(&l, t, 0) {
            l.truncate(a + t.len());
            l.extend(GONE);
        }
    }
    for n in NAMES {
        each(&mut l, n, |rest| {
            if rest.first() != Some(&b'"') {
                return None;
            }
            // a name may hold quotes itself: it ends at the quote with what follows a name in these lines
            let ends = |p: usize| [", ", " (", " ch=", " up ", " on ", " }", "}", ")"].iter().any(|e| rest[p + 1..].starts_with(e.as_bytes()));
            let quotes: Vec<usize> = (1..rest.len()).filter(|p| rest[*p] == b'"').collect();
            quotes.iter().copied().find(|p| ends(*p)).or(quotes.last().copied()).map(|p| (1, p))
        });
    }
    for p in PAIRED {
        each(&mut l, p, |rest| Some((0, value_end(rest, 0))));
    }
    for k in SECRETS {
        each(&mut l, k, |rest| value(rest).filter(|(a, b)| a < b));
    }
    for k in PLACES {
        each(&mut l, k, |rest| {
            value(rest).filter(|(a, b)| {
                let v = &rest[*a..*b];
                v.iter().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-')) && v.iter().position(|c| *c == b'.').is_some_and(|d| v.len() - d > 3)
            })
        });
    }
    each(&mut l, "tel:", |rest| {
        let n = rest.iter().take_while(|c| c.is_ascii_digit() || b"+().-% ".contains(c)).count();
        (n > 3).then_some((0, n))
    });
    let mut out = words(&l);
    out.extend(&raw[end..]);
    out
}

/// Runs `cut` on what follows every `key` that is not the end of a longer word; it names the part to remove.
fn each(l: &mut Vec<u8>, key: &str, cut: impl Fn(&[u8]) -> Option<(usize, usize)>) {
    let mut from = 0;
    while let Some(at) = find(l, key, from) {
        from = at + key.len();
        if at > 0 && l[at - 1].is_ascii_alphabetic() {
            continue;
        }
        if let Some((a, b)) = cut(&l[from..]) {
            l.splice(from + a..from + b, GONE.iter().copied());
            from += a + GONE.len();
        }
    }
}

fn value_end(s: &[u8], from: usize) -> usize {
    s[from..].iter().position(|c| c.is_ascii_whitespace() || b"\",})".contains(c)).map_or(s.len(), |p| p + from)
}

/// where the value of `key = value`, `key: value` or `"key": "value"` stands
fn value(s: &[u8]) -> Option<(usize, usize)> {
    let pad = |c: &u8| matches!(c, b'"' | b' ' | b'\t');
    let sign = s.iter().position(|c| !pad(c)).filter(|p| matches!(s[*p], b':' | b'='))?;
    let a = s[sign + 1..].iter().position(|c| !pad(c))? + sign + 1;
    Some((a, value_end(s, a)))
}

/// VINs, the car's own name with the VIN's last five, device addresses and phone numbers, by their shape
fn words(l: &[u8]) -> Vec<u8> {
    let vin = |w: &[u8]| w.iter().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase() && !b"IOQ".contains(c)) && w.iter().any(u8::is_ascii_digit);
    let inside = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let (mut out, mut i) = (Vec::with_capacity(l.len()), 0);
    while i < l.len() {
        let starts = i == 0 || !inside(l[i - 1]);
        if starts && l[i] == b'+' {
            let n = l[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if (9..=15).contains(&n) {
                out.extend(b"<number removed>");
                i += n + 1;
                continue;
            }
        }
        if !starts || !inside(l[i]) {
            out.push(l[i]);
            i += 1;
            continue;
        }
        let rest = &l[i..];
        let mac = rest.len() >= 17 && (0..17).all(|k| if k % 3 == 2 { matches!(rest[k], b':' | b'-') } else { rest[k].is_ascii_hexdigit() });
        if mac && !rest.get(17).is_some_and(|c| inside(*c)) {
            out.extend(&rest[..8]); // the maker's half stays
            out.extend(b":xx:xx:xx");
            i += 17;
            continue;
        }
        if rest.len() >= 5 && rest[..5].eq_ignore_ascii_case(b"fe80:") {
            out.extend(b"fe80::<removed>");
            i += rest.iter().take_while(|c| c.is_ascii_hexdigit() || **c == b':').count();
            continue;
        }
        let n = rest.iter().take_while(|c| inside(**c)).count();
        let word = &rest[..n];
        if n == 17 && vin(word) && word.iter().any(u8::is_ascii_uppercase) {
            out.extend(b"<VIN removed>");
        } else if n == 5 && vin(word) && out.ends_with(b"BMW ") {
            out.extend(b"xxxxx");
        } else {
            out.extend(word);
        }
        i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::scrub;

    #[test]
    fn personal_data_goes() {
        for (before, after) in [
            ("[NAV] type=3 '80' road='Chemin d'en Haut'\r\n", "[NAV] type=3 '80' road='<removed>'\r\n"),
            ("9.1 [cluster] big arrow: type 2 (90 m), next: type 4 'Lindenweg'\n", "9.1 [cluster] big arrow: type 2 (90 m), next: type 4 '<removed>'\n"),
            ("joined mac=12:34:56:ab:cd:ef.", "joined mac=12:34:56:xx:xx:xx."),
            ("wifi: access point \"BMW 54321\" up on channel 40", "wifi: access point \"<removed>\" up on channel 40"),
            ("ssid=\"Bob \"home\" net\" ch=36", "ssid=\"<removed>\" ch=36"),
            ("address fe80::1234:56ff:fe78:9abc%en0", "address fe80::<removed>%en0"),
            ("bluetooth: BMW 54321 visible", "bluetooth: BMW xxxxx visible"),
            ("wpa_passphrase=hunter22 psk: \"abc\"", "wpa_passphrase=<removed> psk: \"<removed>\""),
            ("{ name: \"Bob's 16\", model: \"iPhone17,3\" }", "{ name: \"<removed>\", model: \"iPhone17,3\" }"),
            ("airplay: iPhone \"Bob\" (iPhone17,3)", "airplay: iPhone \"<removed>\" (iPhone17,3)"),
            ("[Cluster] favourites (opened), list 0C: Bob | 0700900123; focus 2", "[Cluster] favourites (opened), list 0C: <removed>"),
            ("[Cluster] to the iPhone: dial 0700900123", "[Cluster] to the iPhone: dial <removed>"),
            ("open tel:0700 900-123", "open tel:<removed>"),
            ("ring +447009001234 now", "ring <number removed> now"),
            ("airplay: identity 77aa-1, key 00ff", "airplay: identity <removed>"),
            ("pair-verify done: iPhone 77AA-1, control", "pair-verify done: iPhone <removed>, control"),
            ("Serial Number: AB12CD", "Serial Number: <removed>"),
            ("lat=51.500729 lon=-0.124625", "lat=<removed> lon=<removed>"),
            ("$GPRMC,1,A,5130.04,N", "$GPRMC,<removed>"),
            ("car WTEST000000012345 ok", "car <VIN removed> ok"),
        ] {
            assert_eq!(String::from_utf8(scrub(before.as_bytes())).unwrap(), after);
        }
    }

    #[test]
    fn what_a_report_needs_stays() {
        for l in ["[NAV] type=3 '80' road=''", "1.5 0142->2020 CA/00 len=4: 12 34 56 ab", "version 2026.12.25.154-0d6c4616 (slot-a)", "NBT_O16255A", "part BMW NAVIG",
                  "ip=192.168.7.2", "wifi: a passphrase was made", "cksum 4294967295 1186884", "wifi: waiting for a stick, supported 2357:011e", "lat=3.2 ms",
                  "Head unit SSH key SHA256:ccBSjAKu0zGcw8z2GuJpODkfbHkHFg+6hJRdU9HjB2Q", "ERROR CODE: E38", "[Cluster] track (new), list 0B: a song; focus 0", "\r\n", ""] {
            assert_eq!(scrub(l.as_bytes()), l.as_bytes(), "{l}");
        }
        assert_eq!(scrub(b"\0\xff\xfe road='A'\n\xff"), b"\0\xff\xfe road='<removed>'\n\xff");
    }
}
