//! What `wpa_cli` says about networks.

use kuiwi_ui::Network;

/// A name as `wpa_cli` writes it, with everything unusual as `\\xNN`.
pub fn plain_name(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.bytes());
    while let Some(byte) = rest.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }
        match rest.next() {
            Some(b'x') => {
                let digits: String = rest.by_ref().take(2).map(char::from).collect();
                bytes.extend(u8::from_str_radix(&digits, 16));
            }
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'e') => bytes.push(0x1b),
            Some(other) => bytes.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Networks in reach, each once, from the strongest.
pub fn networks(results: &str, saved: &[(String, String)]) -> Vec<Network> {
    let mut found: Vec<(i32, Network)> = Vec::new();
    for line in results.lines().skip(1) {
        let parts: Vec<&str> = line.splitn(5, '\t').collect();
        let [_, _, level, flags, name] = parts[..] else { continue };
        let (name, level) = (plain_name(name), level.parse().unwrap_or(-100));
        // Hidden ones have no name, or one of zeros.
        if name.trim_matches('\0').is_empty() {
            continue;
        }
        let strength = match level {
            -60.. => 3,
            -72.. => 2,
            _ => 1,
        };
        let secured = flags.contains("WPA") || flags.contains("WEP");
        match found.iter_mut().find(|(_, other)| other.name == name) {
            Some((best, _)) if *best >= level => {}
            Some(other) => (other.0, other.1.strength) = (level, strength),
            None => found.push((level, Network { strength, secured, saved: saved.iter().any(|(_, saved)| *saved == name), name })),
        }
    }
    found.sort_by_key(|(level, network)| (!network.saved, -level));
    found.into_iter().map(|(_, network)| network).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks_are_read_from_a_scan() {
        let text = "bssid / frequency / signal level / flags / ssid\n\
            aa\t2412\t-70\t[WPA2-PSK-CCMP][ESS]\tCaf\\xc3\\xa9\n\
            ab\t2412\t-50\t[WPA2-PSK-CCMP][ESS]\tCaf\\xc3\\xa9\n\
            ac\t2412\t-40\t[ESS]\tOpen \\\\ \\\"one\\\"\n\
            ad\t2412\t-40\t[ESS]\t\n\
            ae\t2412\t-80\t[WPA2-PSK-CCMP][ESS]\tHome\n";
        let found = networks(text, &[("0".into(), "Home".into())]);
        let short: Vec<_> = found.iter().map(|n| (n.name.as_str(), n.strength, n.secured, n.saved)).collect();
        assert_eq!(short, [("Home", 1, true, true), ("Open \\ \"one\"", 3, false, false), ("Café", 3, true, false)]);
    }
}
