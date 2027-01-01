//! What someone can send along with a problem, without anything about them or their books in it.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

/// Longer lines are cut, as whatever makes them long is seldom ours.
const LONGEST: usize = 200;

/// Only counts and capabilities, never the gadget's serial number or storage paths.
pub fn usb(sys: &std::path::Path, filesystems: &str) -> String {
    let registered = |name: &str| {
        if filesystems.is_empty() {
            "unknown"
        } else if filesystems.lines().any(|line| line.split_whitespace().last() == Some(name)) {
            "yes"
        } else {
            "no"
        }
    };
    let controllers = match std::fs::read_dir(sys.join("class/udc")) {
        Ok(entries) => entries.count().to_string(),
        Err(e) => format!("unknown ({})", e.kind()),
    };
    let gadgets = sys.join("kernel/config/usb_gadget");
    format!(
        "controllers: {controllers}, configfs gadgets: {}, MTP gadget: {}, FunctionFS: {}, GadgetFS: {}",
        gadgets.is_dir(), crate::usb::uses_mtp(sys), registered("functionfs"), registered("gadgetfs")
    )
}

/// Takes out names of books, web addresses, and text that a crash quotes.
pub fn clean(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = ["/mnt/us/", "/mnt/onboard/", "http://", "https://", "`"].iter().filter_map(|start| rest.find(start)).min() {
        out += &rest[..at];
        rest = &rest[at..];
        if let Some(quoted) = rest.strip_prefix('`') {
            // One that does not end here goes on in the next line.
            out += "(text)";
            rest = quoted.find('`').map_or("", |end| &quoted[end + 1..]);
        } else if rest.starts_with("http") {
            out += "(a web address)";
            rest = rest.find([' ', ')', '"']).map_or("", |end| &rest[end..]);
        } else {
            // Names there cannot have a colon in them, so one ends the path.
            let end = rest.find(": ").unwrap_or(rest.len());
            let path = &rest[..end];
            let ours = ["/mnt/us/kuiwi/", "/mnt/us/unkindle/", "/mnt/onboard/.adds/kuiwi/", "/mnt/onboard/.adds/unkindle/"].iter().any(|folder| path.starts_with(folder));
            if ours && !path.contains("/data/books/") {
                out += path;
            } else {
                let kind = path.rsplit_once('.').map(|(_, kind)| kind).filter(|kind| kind.len() < 6 && !kind.contains('/'));
                out += &format!("(a file{})", kind.map(|kind| format!(", {kind}")).unwrap_or_default());
            }
            rest = &rest[end..];
        }
    }
    out += rest;
    if out.chars().count() > LONGEST { out.chars().take(LONGEST).chain(['…']).collect() } else { out }
}

/// The last lines of a log, cleaned. Lines that do not start like one of ours may be the rest of a quoted text.
pub fn tail(log: &str, most: usize) -> String {
    let mut quoting = false;
    let mut lines = Vec::new();
    for line in log.lines().filter(|line| !line.starts_with("answered Key")) {
        let odd = line.matches('`').count() % 2 == 1;
        if quoting {
            quoting = !odd;
            continue;
        }
        quoting = odd;
        lines.push(clean(line) + "\n");
    }
    lines.split_off(lines.len().saturating_sub(most)).concat()
}

/// Packets a chain of the firewall has turned away, how many of those were lookups, and bytes it let Kuiwi send. From what
/// `iptables -L CHAIN -n -v -x` says. Nothing if it lets everything through.
pub fn counts(listing: &str) -> Option<(u64, u64, u64)> {
    let mut counts = None;
    let mut sent = 0;
    for line in listing.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |at: usize| words.get(at).and_then(|word| word.parse::<u64>().ok()).unwrap_or(0);
        match words.get(2) {
            Some(&"REJECT" | &"DROP") => {
                let (stopped, lookups) = counts.unwrap_or((0, 0));
                counts = Some((stopped + number(0), lookups + if line.contains("dpt:53") { number(0) } else { 0 }));
            }
            Some(&"ACCEPT") if line.contains("GID match") => sent += number(1),
            _ => {}
        }
    }
    counts.map(|(stopped, lookups)| (stopped, lookups, sent))
}

/// The programs Unkindle has stopped, from its log since it last started.
pub fn programs(log: &str) -> Vec<String> {
    let last = log.rfind("stopping the stock interface").map_or(log, |at| &log[at..]);
    last.lines().filter_map(|line| line.split_once(" stopped ")).map(|(_, name)| name.trim().to_string()).filter(|name| !name.contains(' ')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_report_distinguishes_missing_kernel_info_from_unregistered_filesystems() {
        let sys = std::env::temp_dir().join(format!("kuiwi-usb-{}", std::process::id()));
        std::fs::create_dir(&sys).unwrap();
        assert!(usb(&sys, "").contains("FunctionFS: unknown"));
        std::fs::create_dir_all(sys.join("class/udc/private-name")).unwrap();
        let functions = sys.join("kernel/config/usb_gadget/reader/functions");
        std::fs::create_dir_all(functions.join("ffs.adb")).unwrap();
        assert!(usb(&sys, "").contains("MTP gadget: false"));
        for name in ["ffs.mtp", "mtp.usb0"] {
            std::fs::create_dir(functions.join(name)).unwrap();
            assert!(usb(&sys, "").contains("MTP gadget: true"));
            std::fs::remove_dir(functions.join(name)).unwrap();
        }
        std::fs::create_dir_all(sys.join("kernel/config/usb_gadget/mtpgadget")).unwrap();
        let result = usb(&sys, "nodev\tfunctionfs\nnodev\tconfigfs\n");
        std::fs::remove_dir_all(sys).unwrap();
        assert!(result.contains("controllers: 1") && !result.contains("private-name"));
        assert!(result.contains("MTP gadget: true, FunctionFS: yes, GadgetFS: no"));
    }

    #[test]
    fn a_report_says_nothing_about_anyone() {
        assert_eq!(clean("/mnt/us/documents/A: secret"), "(a file): secret");
        assert_eq!(clean("/mnt/onboard/Smith/Diary.epub: locked"), "(a file, epub): locked");
        assert_eq!(clean("/mnt/us/documents/My Diary.v2.epub: it is locked with DRM"), "(a file, epub): it is locked with DRM");
        assert_eq!(clean("cannot read /mnt/us/kuiwi/data/settings.json: x"), "cannot read /mnt/us/kuiwi/data/settings.json: x");
        assert_eq!(clean("web: https://clinic.org/search?q=my+illness: timed out"), "web: (a web address) timed out");
        assert_eq!(clean("http://b.org:80/x and \"https://a.org\" too"), "(a web address) and \"(a web address)\" too");
        assert_eq!(clean("byte index 5 is not a char boundary; it is inside 'é' of `Dear diary, é`[...]"), "byte index 5 is not a char boundary; it is inside 'é' of (text)[...]");
        assert_eq!(clean(&"é".repeat(300)).chars().count(), LONGEST + 1);
        assert_eq!(clean("drew 14x20 in 36 + 32 ms"), "drew 14x20 in 36 + 32 ms");
        assert_eq!(tail("a\nanswered Key(Char('p')) in 70 ms\nb\nc\n", 2), "b\nc\n");
        assert_eq!(tail("inside `Dear\ndiary\nthe end`[...]\ndrew\n", 9), "inside (text)\ndrew\n");
    }

    #[test]
    fn what_was_stopped_is_counted() {
        let listing = "Chain UNKINDLE_OUT (1 references)\n    pkts      bytes target     prot opt in     out     source               destination\n     812    90112 ACCEPT     all  --  *      lo      0.0.0.0/0            0.0.0.0/0\n     300    45000 ACCEPT     all  --  *      *       0.0.0.0/0            0.0.0.0/0            owner GID match 7331\n    1187   150000 REJECT     udp  --  *      *       0.0.0.0/0            0.0.0.0/0            udp dpt:53 reject-with icmp-port-unreachable\n      17     1020 REJECT     all  --  *      *       0.0.0.0/0            0.0.0.0/0            reject-with icmp-port-unreachable\n";
        assert_eq!(counts(listing), Some((1204, 1187, 45000)));
        assert_eq!(counts("Chain OUTPUT (policy ACCEPT)\n"), None);
        let log = "03:37:40 stopped old\n13:30:45 stopping the stock interface\nlab126_gui stop/waiting\n13:30:49 stopped tmd\n13:30:49 stopped rcm\n13:30:50 starting Kuiwi\n";
        assert_eq!(programs(log), ["tmd", "rcm"]);
    }
}
