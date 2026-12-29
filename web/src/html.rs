//! Gets pages ready for the engine. Parts are from Primitive Browser's `kb-app/src/html.rs`.

use url::Url;

/// Small things the engine or an e-ink screen needs.
const STYLE: &str = "<style>\
select{display:inline-block;min-width:120px;min-height:30px;border:1px solid #000;background:#fff;color:#111;margin:3px 0}\
select::after{content:attr(data-kb-label)}\
.kuiwi-alt{display:inline-block;background:#e6e6e6;padding:0 4px;color:#333;font-size:.9em;line-height:1.5}\
p a,li p a,dd a{text-decoration:underline}\
</style>";

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn prepare(html: &str, pictures: bool) -> String {
    let html = without_other_styles(html);
    let html = if pictures { html } else { without_pictures(&html) };
    let lower = html.to_ascii_lowercase();
    let after = |tag: &str| lower.find(tag).and_then(|at| Some(at + lower[at..].find('>')? + 1));
    // After the doctype, so that the page is still read by the modern rules.
    let at = after("<head>").or_else(|| after("<head ")).or_else(|| after("<!doctype")).unwrap_or(0);
    format!("{}{STYLE}{}", &html[..at], &html[at..])
}

/// Swaps each tag that starts with `start` for what `with` says, or leaves it.
fn replace_tags(html: &str, start: &str, with: impl Fn(&str) -> Option<String>) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = lower[at..].find(start) {
        let from = at + found;
        let Some(end) = lower[from..].find('>').map(|end| from + end + 1) else { break };
        at = end;
        // "<img" is not the start of "<imgur-box".
        if lower.as_bytes()[from + start.len()].is_ascii_alphanumeric() {
            continue;
        }
        if let Some(new) = with(&html[from..end]) {
            out.push_str(&html[copied..from]);
            out.push_str(&new);
            copied = end;
        }
    }
    out.push_str(&html[copied..]);
    out
}

/// The words that describe each picture, instead of the picture.
fn without_pictures(html: &str) -> String {
    replace_tags(html, "<img", |tag| {
        // Some are part of the page, and some are filled in by scripts, like codes to scan.
        if attribute(tag, "src").is_none_or(|src| src.trim().is_empty() || src.trim_start().starts_with("data:")) {
            return None;
        }
        let alt = attribute(tag, "alt").unwrap_or_default();
        Some(if alt.trim().is_empty() { String::new() } else { format!("<span class=\"kuiwi-alt\">{}</span>", alt.trim().replace('<', "&lt;")) })
    })
}

/// Leaves out stylesheets for paper and for the dark, which the engine would use.
fn without_other_styles(html: &str) -> String {
    replace_tags(html, "<link", |tag| {
        let media = attribute(tag, "media").unwrap_or_default().to_ascii_lowercase();
        let other = |query: &str| query.trim() == "print" || query.contains("prefers-color-scheme: dark") || query.contains("prefers-color-scheme:dark");
        (!media.is_empty() && media.split(',').all(other)).then(String::new)
    })
}

/// An attribute of a tag, as it is written.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.match_indices(name).map(|(at, _)| at).find(|at| {
        lower[..*at].ends_with(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'') && lower[at + name.len()..].trim_start().starts_with('=')
    })?;
    let value = tag[at + name.len()..].trim_start()[1..].trim_start();
    match value.chars().next()? {
        quote @ ('"' | '\'') => value[1..].split(quote).next().map(Into::into),
        _ => value.split(|c: char| c.is_ascii_whitespace() || c == '>').next().map(Into::into),
    }
}

/// The address that a page's links start from.
pub fn base(html: &str, url: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let own = lower.find("<base").and_then(|from| {
        let href = attribute(&html[from..from + lower[from..].find('>')?], "href")?;
        Some(Url::parse(url).ok()?.join(&href.replace("&amp;", "&")).ok()?.to_string())
    });
    own.unwrap_or_else(|| url.into())
}

/// Where a page sends its readers at once, or nearly.
pub fn redirect(html: &str, base: &str) -> Option<String> {
    let mut end = html.len().min(64 * 1024);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let head = &html[..end];
    let lower = head.to_ascii_lowercase();
    let mut at = 0;
    while let Some(found) = lower[at..].find("<meta") {
        let from = at + found;
        let end = from + lower[from..].find('>')?;
        at = end;
        if !attribute(&head[from..end], "http-equiv").is_some_and(|kind| kind.eq_ignore_ascii_case("refresh")) {
            continue;
        }
        let content = attribute(&head[from..end], "content")?;
        let (seconds, rest) = content.split_once([';', ','])?;
        let rest = rest.trim();
        let target = if rest.to_ascii_lowercase().starts_with("url=") { &rest[4..] } else { rest };
        let target = target.trim_matches(|c: char| c == '\'' || c == '"' || c.is_whitespace()).replace("&amp;", "&");
        // A longer wait is for reading the page.
        if seconds.trim().parse::<f32>().ok()? > 3.0 || target.is_empty() {
            return None;
        }
        return Some(Url::parse(base).ok()?.join(&target).ok()?.to_string());
    }
    None
}

/// Text in whatever encoding the server or the page says.
pub fn decode(bytes: &[u8], content_type: &str) -> String {
    let named = |text: &str| {
        let text = text.to_ascii_lowercase();
        let name = text.split_once("charset")?.1.trim_start().strip_prefix('=')?.trim_start_matches(['"', '\'', ' ']).to_string();
        let name = name.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').next()?.to_string();
        encoding_rs::Encoding::for_label(name.as_bytes())
    };
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]);
    named(content_type).or_else(|| named(&start)).unwrap_or(encoding_rs::UTF_8).decode(bytes).0.into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_become_their_descriptions() {
        let html = "<!doctype html><head><title>x</title></head><IMG src=a.png alt='A > B kiwi'><img src=b.png><imgbox>Hi</imgbox>";
        let out = prepare(html, false);
        assert!(out.starts_with("<!doctype html><head><style>"), "{out}");
        assert!(!out.contains("b.png") && out.contains("<imgbox>Hi"), "{out}");
        assert!(prepare("<p><img alt=\"A kiwi\" src=k.png>", false).contains("\">A kiwi</span>"));
        assert!(prepare(html, true).contains("b.png"));
    }

    #[test]
    fn styles_for_paper_are_left_out() {
        let html = "<link rel=stylesheet media=print href=p.css><link rel=stylesheet media='screen, print' href=s.css><link rel=stylesheet href=a.css>";
        let out = prepare(html, true);
        assert!(!out.contains("p.css") && out.contains("s.css") && out.contains("a.css"));
    }

    #[test]
    fn short_waits_are_redirects() {
        let html = r#"<meta charset="utf-8"><meta http-equiv="refresh" content="0;URL='/a?b=1&amp;c=2'">"#;
        assert_eq!(redirect(html, "https://x.test/y").as_deref(), Some("https://x.test/a?b=1&c=2"));
        assert_eq!(redirect(r#"<meta http-equiv="refresh" content="30;URL=/next">"#, "https://x.test/"), None);
    }

    #[test]
    fn pages_can_say_where_their_links_start() {
        assert_eq!(base("<head><base target=_top href='/books/'>", "https://x.test/a/b"), "https://x.test/books/");
        assert_eq!(base("<head><title>x</title>", "https://x.test/a/b"), "https://x.test/a/b");
    }

    #[test]
    fn old_encodings_are_read() {
        assert_eq!(decode(b"caf\xe9", "text/html; charset=ISO-8859-1"), "café");
        assert_eq!(decode(b"<meta charset=\"windows-1251\">\xcf", ""), "<meta charset=\"windows-1251\">П");
        assert_eq!(decode("café".as_bytes(), "text/html"), "café");
    }
}
