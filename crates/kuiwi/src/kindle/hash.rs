//! Lists of networks, as the Kindle's Wi-Fi service writes and reads them.

use std::collections::HashMap;

use kuiwi_ui::Network;

/// Reads what `lipc-hash-prop` prints: groups of `name = "text"` and `name = (number)`.
pub fn read(text: &str) -> Vec<HashMap<String, String>> {
    let mut groups = Vec::new();
    for line in text.lines() {
        if line.starts_with("Hash Index") {
            groups.push(HashMap::new());
        } else if let (Some((name, value)), Some(group)) = (line.split_once(" = "), groups.last_mut()) {
            let value = value.trim();
            let number = value.strip_prefix('(').and_then(|value| value.strip_suffix(')'));
            let text = value.strip_prefix('"').and_then(|value| value.strip_suffix('"'));
            group.insert(name.trim().to_string(), number.or(text).unwrap_or(value).to_string());
        }
    }
    groups
}

/// Puts text in quotes.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// One of each name, those saved and those nearest first.
pub fn networks(groups: &[HashMap<String, String>]) -> Vec<Network> {
    let mut found: Vec<Network> = Vec::new();
    for group in groups {
        let text = |name: &str| group.get(name).map_or("", String::as_str);
        let number = |name: &str| text(name).parse::<u32>().unwrap_or(0);
        // Those at work or school need more than a password.
        if text("essid").is_empty() || text("enterprise") == "yes" || text("supported") == "no" {
            continue;
        }
        let strength = (number("signal") * 3).div_ceil(number("signal_max").max(1)).min(3) as u8;
        let network = Network { name: text("essid").into(), strength, secured: text("secured") != "no", saved: text("known") == "yes" };
        match found.iter_mut().find(|other| other.name == network.name) {
            Some(other) => {
                other.strength = other.strength.max(network.strength);
                other.saved |= network.saved;
            }
            None => found.push(network),
        }
    }
    found.sort_by_key(|network| (!network.saved, std::cmp::Reverse(network.strength), network.name.to_lowercase()));
    found
}

#[cfg(test)]
mod tests {
    use super::{networks, quoted, read};

    #[test]
    fn a_scan_becomes_a_list() {
        let one = |name: &str, known: &str, signal: u8, more: &str| {
            format!("Hash Index: 0\n\tbssid = \"x\"\n\tessid = \"{name}\"\n\tsecured = \"yes\"\n\tknown = \"{known}\"\n\tsignal = ({signal})\n\tsignal_max = (5)\n{more}\n")
        };
        let text = [one("", "no", 5, ""), one("Far = away", "no", 1, ""), one("Home", "yes", 2, ""), one("Home", "yes", 5, ""), one("Work", "no", 5, "\tenterprise = \"yes\"\n")];
        let found = networks(&read(&text.concat()));
        let found: Vec<_> = found.iter().map(|network| (network.name.as_str(), network.strength, network.saved)).collect();
        assert_eq!(found, [("Home", 3, true), ("Far = away", 1, false)]);
        assert_eq!(quoted(r#"a "b" \"#), r#""a \"b\" \\""#);
    }
}
