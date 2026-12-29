//! What someone can send along with a problem, without anything about them or their books in it.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

/// Takes out names of books, and everything of a web address but the site.
pub fn clean(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = ["/mnt/us/", "http://", "https://"].iter().filter_map(|start| rest.find(start)).min() {
        out += &rest[..at];
        rest = &rest[at..];
        if rest.starts_with("http") {
            let site = rest.find("://").map_or(0, |at| at + 3);
            let end = rest[site..].find(['/', '?', ' ', ':']).map_or(rest.len(), |at| at + site);
            out += &rest[..end];
            let gone = rest[end..].find([' ', ')', '"']).map_or(rest.len(), |at| at + end);
            if gone > end {
                out += "/…";
            }
            rest = &rest[gone..];
        } else {
            // Names there cannot have a colon in them, so one ends the path.
            let end = rest.find(": ").unwrap_or(rest.len());
            let path = &rest[..end];
            let ours = ["/mnt/us/kuiwi/", "/mnt/us/unkindle/"].iter().any(|folder| path.starts_with(folder));
            if ours && !path.contains("/data/books/") {
                out += path;
            } else {
                let kind = path.rsplit_once('.').map(|(_, kind)| kind).filter(|kind| kind.len() < 6 && !kind.contains('/'));
                out += &format!("(a file{})", kind.map(|kind| format!(", {kind}")).unwrap_or_default());
            }
            rest = &rest[end..];
        }
    }
    out + rest
}

/// The last lines of a log, cleaned.
pub fn tail(log: &str, most: usize) -> String {
    let lines: Vec<&str> = log.lines().filter(|line| !line.starts_with("answered Key")).collect();
    lines[lines.len().saturating_sub(most)..].iter().map(|line| clean(line) + "\n").collect()
}

/// How many packets a chain of the firewall has turned away, from what `iptables -L CHAIN -n -v -x` says. Nothing if it lets
/// everything through.
pub fn stopped(listing: &str) -> Option<u64> {
    let rules = listing.lines().map(|line| line.split_whitespace().collect::<Vec<_>>());
    rules.filter(|rule| matches!(rule.get(2), Some(&"REJECT" | &"DROP"))).filter_map(|rule| rule[0].parse().ok()).reduce(|a: u64, b: u64| a + b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_nothing_about_anyone() {
        assert_eq!(clean("/mnt/us/documents/A: secret"), "(a file): secret");
        assert_eq!(clean("/mnt/us/documents/My Diary.v2.epub: it is locked with DRM"), "(a file, epub): it is locked with DRM");
        assert_eq!(clean("cannot read /mnt/us/kuiwi/data/settings.json: x"), "cannot read /mnt/us/kuiwi/data/settings.json: x");
        assert_eq!(clean("web: https://a.org/search?q=my+illness: timed out"), "web: https://a.org/… timed out");
        assert_eq!(clean("https://a.org failed, then http://b.org:80/x too"), "https://a.org failed, then http://b.org/… too");
        assert_eq!(clean("drew 14x20 in 36 + 32 ms"), "drew 14x20 in 36 + 32 ms");
        assert_eq!(tail("a\nanswered Key(Char('p')) in 70 ms\nb\nc\n", 2), "b\nc\n");
    }

    #[test]
    fn what_was_stopped_is_counted() {
        let listing = "Chain UNKINDLE_OUT (1 references)\n    pkts      bytes target     prot opt in     out     source               destination\n     812    90112 ACCEPT     all  --  *      lo      0.0.0.0/0            0.0.0.0/0\n    1204   155000 REJECT     all  --  *      *       0.0.0.0/0            0.0.0.0/0            reject-with icmp-port-unreachable\n";
        assert_eq!(stopped(listing), Some(1204));
        assert_eq!(stopped("Chain OUTPUT (policy ACCEPT)\n"), None);
    }
}
