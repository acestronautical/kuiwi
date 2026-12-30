//! Small byte-level helpers for the HTML payload MOBI and KF8 store.
//!
//! MOBI/KF8 markup is HTML with attributes our renderer cannot use directly
//! (`filepos`, `recindex`, `kindle:pos:fid`…) and with no anchors at the byte
//! offsets internal links point at. Both readers therefore pre-process the
//! markup textually before it ever reaches a parser, which needs: tag
//! enumeration, attribute rewriting and anchor insertion at a byte offset. A
//! real parser would normalise the markup and lose the byte offsets the links
//! are expressed in, which is why this is textual (crengine does the same in
//! `pdbfmt.cpp`, and calibre in `mobi6.py`/`markup.py`).

/// Walks the markup and lets `f` replace each `<…>` tag.
pub fn rewrite_tags(data: &[u8], mut f: impl FnMut(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 256);
    let mut at = 0usize;
    while at < data.len() {
        match data[at..].iter().position(|byte| *byte == b'<') {
            None => {
                out.extend_from_slice(&data[at..]);
                break;
            }
            Some(relative) => {
                let start = at + relative;
                out.extend_from_slice(&data[at..start]);
                let Some(end_relative) = data[start..].iter().position(|byte| *byte == b'>') else {
                    out.extend_from_slice(&data[start..]);
                    break;
                };
                let end = start + end_relative + 1;
                out.extend_from_slice(&f(&data[start..end]));
                at = end;
            }
        }
    }
    out
}

/// A start tag split into its prefix and attributes, so attributes can be
/// rewritten or added without disturbing the rest of the tag.
#[derive(Clone, Debug)]
pub struct Tag {
    /// From `<` through the tag name, e.g. `<img` or `<a`.
    pub prefix: String,
    pub attributes: Vec<(String, String)>,
    pub self_closing: bool,
}

impl Tag {
    /// Parses a start tag; `None` for end tags and comments.
    pub fn parse(tag: &[u8]) -> Option<Self> {
        let text = String::from_utf8_lossy(tag);
        let trimmed = text.trim_end_matches('>');
        let self_closing = trimmed.trim_end().ends_with('/');
        let body = trimmed.trim_end().trim_end_matches('/');
        let mut chars = body.char_indices();
        if chars.next().map(|(_, ch)| ch) != Some('<') {
            return None;
        }
        let mut prefix_end = body.len();
        for (index, ch) in body.char_indices().skip(1) {
            if ch.is_whitespace() {
                prefix_end = index;
                break;
            }
        }
        let prefix = body[..prefix_end].to_string();
        if prefix.len() <= 1 || prefix.starts_with("</") || prefix.starts_with("<!") {
            return None;
        }
        let mut attributes = Vec::new();
        let mut rest = body[prefix_end..].trim_start();
        while !rest.is_empty() {
            let name_end = rest
                .find(|ch: char| ch.is_whitespace() || ch == '=' || ch == '/')
                .unwrap_or(rest.len());
            if name_end == 0 {
                rest = rest[1..].trim_start();
                continue;
            }
            let name = rest[..name_end].to_string();
            let mut after = rest[name_end..].trim_start();
            let mut value = String::new();
            if let Some(stripped) = after.strip_prefix('=') {
                let stripped = stripped.trim_start();
                if let Some(quote) = stripped
                    .chars()
                    .next()
                    .filter(|ch| *ch == '"' || *ch == '\'')
                {
                    let inner = &stripped[1..];
                    let end = inner.find(quote).unwrap_or(inner.len());
                    value = inner[..end].to_string();
                    after = inner.get(end + 1..).unwrap_or("");
                } else {
                    let end = stripped
                        .find(|ch: char| ch.is_whitespace() || ch == '>')
                        .unwrap_or(stripped.len());
                    value = stripped[..end].to_string();
                    after = &stripped[end..];
                }
            }
            attributes.push((name, value));
            rest = after.trim_start();
        }
        Some(Self {
            prefix,
            attributes,
            self_closing,
        })
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn set_attribute(&mut self, name: &str, value: &str) {
        if let Some(existing) = self
            .attributes
            .iter_mut()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
        {
            existing.1 = value.to_string();
            return;
        }
        self.attributes.push((name.to_string(), value.to_string()));
    }

    pub fn rename_attribute(&mut self, from: &str, to: &str) {
        if let Some(existing) = self
            .attributes
            .iter_mut()
            .find(|(key, _)| key.eq_ignore_ascii_case(from))
        {
            existing.0 = to.to_string();
        }
    }

    pub fn remove_attribute(&mut self, name: &str) {
        self.attributes
            .retain(|(key, _)| !key.eq_ignore_ascii_case(name));
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = String::with_capacity(self.prefix.len() + 32);
        out.push_str(&self.prefix);
        for (name, value) in &self.attributes {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            out.push_str(&escape_attribute(value));
            out.push('"');
        }
        if self.self_closing {
            out.push('/');
        }
        out.push('>');
        out.into_bytes()
    }
}

fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// One start tag and where it sits in the markup.
pub struct StartTag {
    pub start: usize,
    /// Index of the closing `>`.
    pub gt: usize,
    pub tag: Tag,
}

/// Finds the start tag a byte offset belongs to.
///
/// The offset is either inside a start tag (then that tag is returned), or it
/// sits in text (then the start tag that follows it, after whitespace, is
/// returned). Self-closing tags are skipped: an id on them would be useless and
/// crengine does the same (`findStartTagAt` in `pdbfmt.cpp`).
pub fn start_tag_at(data: &[u8], pos: usize) -> Option<StartTag> {
    // Inside a tag?
    if pos < data.len() {
        let mut index = pos;
        let mut inside = false;
        while index > 0 {
            index -= 1;
            match data[index] {
                b'<' => {
                    inside = data.get(index + 1) != Some(&b'/');
                    break;
                }
                b'>' => break,
                _ => {}
            }
        }
        if inside {
            let mut gt = pos;
            while gt < data.len() && data[gt] != b'>' {
                if data[gt] == b'<' {
                    return None;
                }
                gt += 1;
            }
            if gt < data.len() {
                let span = &data[index..=gt];
                if let Some(tag) = Tag::parse(span)
                    && !tag.self_closing
                {
                    return Some(StartTag {
                        start: index,
                        gt,
                        tag,
                    });
                }
            }
        }
    }
    // Otherwise the following start tag, skipping whitespace and self-closing
    // tags.
    let mut at = pos;
    if data.get(at) == Some(&b'>') {
        at += 1;
    }
    loop {
        while at < data.len() && data[at].is_ascii_whitespace() {
            at += 1;
        }
        if data.get(at) != Some(&b'<') || data.get(at + 1) == Some(&b'/') {
            return None;
        }
        let mut gt = at + 1;
        while gt < data.len() && data[gt] != b'>' && data[gt] != b'<' {
            gt += 1;
        }
        if gt >= data.len() || data[gt] != b'>' {
            return None;
        }
        let tag = Tag::parse(&data[at..=gt])?;
        if !tag.self_closing {
            return Some(StartTag { start: at, gt, tag });
        }
        at = gt + 1;
    }
}

/// Inserts an attribute into the start tag ending at `gt`, before the `>` (and
/// before a trailing `/` for self-closing tags).
pub fn insert_attribute_at(gt: usize, data: &[u8], name: &str, value: &str) -> Vec<u8> {
    let mut tag = Vec::with_capacity(64);
    let mut cut = gt;
    while cut > 0 && data[cut - 1].is_ascii_whitespace() {
        cut -= 1;
    }
    let self_closing = cut > 0 && data[cut - 1] == b'/';
    let cut_at = if self_closing { cut - 1 } else { gt };
    tag.extend_from_slice(&data[..cut_at]);
    tag.push(b' ');
    tag.extend_from_slice(name.as_bytes());
    tag.extend_from_slice(b"=\"");
    tag.extend_from_slice(value.as_bytes());
    tag.extend_from_slice(b"\"");
    if self_closing {
        tag.extend_from_slice(&data[cut - 1..gt]);
    }
    tag.extend_from_slice(&data[gt..]);
    tag
}

/// Anchors to insert at a byte offset, resolved to an id.
pub struct AnchorTarget {
    pub offset: usize,
    pub id: String,
}

/// Inserts one anchor per target, in ascending offset order.
///
/// A target whose offset lands in (or immediately before) a start tag gets the
/// id as an attribute on that tag; only targets in the middle of text become a
/// standalone `<a id="…"></a>`, which is what crengine and calibre both do so
/// text nodes are not split unnecessarily.
pub fn insert_anchors(data: &[u8], targets: &[AnchorTarget]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + targets.len() * 24);
    let mut copied = 0usize;
    let mut last = "";
    // A tag has room for one id. Others that mean the same tag come right after it.
    let beside = |out: &mut Vec<u8>, id: &str| {
        out.extend_from_slice(b"<a id=\"");
        out.extend_from_slice(id.as_bytes());
        out.extend_from_slice(b"\"></a>");
    };
    for target in targets {
        if std::mem::replace(&mut last, &target.id) == target.id {
            continue;
        }
        match start_tag_at(data, target.offset) {
            Some(found) => {
                let insert_at = found.start;
                if insert_at < copied {
                    beside(&mut out, &target.id);
                    continue;
                }
                out.extend_from_slice(&data[copied..insert_at]);
                let span = &data[insert_at..=found.gt];
                out.extend_from_slice(&insert_attribute_at(span.len() - 1, span, "id", &target.id));
                copied = found.gt + 1;
            }
            None => {
                let at = target.offset.min(data.len());
                if at < copied {
                    beside(&mut out, &target.id);
                    continue;
                }
                out.extend_from_slice(&data[copied..at]);
                beside(&mut out, &target.id);
                copied = at;
            }
        }
    }
    out.extend_from_slice(&data[copied.min(data.len())..]);
    out
}

/// The words of some HTML that begin with a letter or apostrophe, each with where it starts.
fn words(html: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut inside = false;
    let mut start = None;
    html.char_indices().chain([(html.len(), '<')]).filter_map(move |(at, letter)| {
        let is_word = !inside && letter.is_alphabetic();
        match letter {
            '<' => inside = true,
            '>' => inside = false,
            _ => {}
        }
        if is_word {
            start.get_or_insert(at);
            return None;
        }
        start.take().map(|from| (from, &html[from..at]))
    })
}

/// Puts back the space after a large first letter that is a word, as in `<font size="7">I</font>was`. Whoever made the book left
/// it to the look of the letter, which is gone. Whether it is a word goes by the rest of the book: "was" is in there, and "Iwas"
/// is not. "It" is.
pub fn part_first_letters(html: &str) -> String {
    let mut found = Vec::new();
    for letter in ["I", "A"] {
        for (at, _) in html.match_indices(&format!(">{letter}</")) {
            let mut end = at + 1 + letter.len();
            while html[end..].starts_with("</")
                && let Some(close) = html[end..].find('>')
            {
                end += close + 1;
            }
            let rest: String = html[end..].chars().take_while(|letter| letter.is_alphabetic()).collect();
            if rest.chars().next().is_some_and(char::is_lowercase) {
                found.push((end, format!("{letter}{rest}").to_lowercase(), rest));
            }
        }
    }
    if found.is_empty() {
        return html.into();
    }
    let mut counts: std::collections::HashMap<&str, usize> = found.iter().flat_map(|(_, both, rest)| [(both.as_str(), 0), (rest.as_str(), 0)]).collect();
    for (_, word) in words(html) {
        if let Some(count) = counts.get_mut(word.to_lowercase().as_str()) {
            *count += 1;
        }
    }
    // Itself, it counts as one.
    let mut at: Vec<usize> = found.iter().filter(|(_, both, rest)| counts[both.as_str()] == 0 && counts[rest.as_str()] > 1).map(|(at, ..)| *at).collect();
    at.sort_unstable();
    let mut out = String::with_capacity(html.len() + at.len());
    let mut copied = 0;
    for at in at {
        out.push_str(&html[copied..at]);
        out.push(' ');
        copied = at;
    }
    out.push_str(&html[copied..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_rewrites_attributes() {
        let tag = Tag::parse(b"<a filepos=0000010 class='x'>").unwrap();
        assert_eq!(tag.prefix, "<a");
        assert_eq!(tag.attribute("filepos"), Some("0000010"));
        assert_eq!(tag.attribute("class"), Some("x"));
        let mut tag = tag;
        tag.remove_attribute("filepos");
        tag.set_attribute("href", "#filepos10");
        assert_eq!(
            String::from_utf8(tag.to_bytes()).unwrap(),
            "<a class=\"x\" href=\"#filepos10\">"
        );
    }

    #[test]
    fn finds_the_start_tag_after_an_offset() {
        let data = b"text<div>more</div>";
        let found = start_tag_at(data, 4).unwrap();
        assert_eq!(&data[found.start..=found.gt], b"<div>");
    }

    #[test]
    fn a_large_first_letter_that_is_a_word_gets_its_space_back() {
        let book = "<p><b><font size=\"7\">I</font></b>was here.</p><p><font>I</font>t was. <i>It</i> is not.</p><p><font>I</font>thaca</p><p><font>A</font> cat</p>";
        let fixed = book.replace("</b>was", "</b> was");
        assert_eq!(part_first_letters(book), fixed);
        assert_eq!(part_first_letters(&fixed), fixed);
    }

    #[test]
    fn no_anchor_is_lost_where_two_mean_the_same_tag() {
        let target = |offset, id: &str| AnchorTarget { offset, id: id.into() };
        let targets = [target(0, "a"), target(2, "b"), target(2, "b"), target(5, "c")];
        let out = insert_anchors(b"<h1>One</h1>", &targets);
        assert_eq!(String::from_utf8(out).unwrap(), "<h1 id=\"a\"><a id=\"b\"></a>O<a id=\"c\"></a>ne</h1>");
    }

    #[test]
    fn anchors_go_on_the_tag_when_possible() {
        let data = b"x <p>hello</p>";
        let out = insert_anchors(
            data,
            &[AnchorTarget {
                offset: 2,
                id: "filepos2".to_string(),
            }],
        );
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "x <p id=\"filepos2\">hello</p>"
        );
    }

    #[test]
    fn anchors_become_a_marker_in_text() {
        let data = b"<p>hello</p>";
        let out = insert_anchors(
            data,
            &[AnchorTarget {
                offset: 5,
                id: "filepos5".to_string(),
            }],
        );
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "<p>he<a id=\"filepos5\"></a>llo</p>"
        );
    }
}
