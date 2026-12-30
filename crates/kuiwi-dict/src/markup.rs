//! Turns the HTML that dictionaries are written in, and formats like it, into plain lines.

use crate::Line;

/// The letter for an entity such as `&amp;`, without its `&` and `;`.
fn letter(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        _ => {
            let number = name.strip_prefix('#')?;
            let number = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(number)?
        }
    })
}

fn decode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match rest.find(';').filter(|end| *end <= 10).and_then(|end| Some((letter(&rest[..end])?, end))) {
            Some((letter, end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            None => out.push('&'),
        }
    }
    out + rest
}

#[derive(Default)]
struct Writer {
    lines: Vec<Line>,
    text: String,
    /// The open tags that change how a line looks, by how many are open.
    strong: usize,
    slanted: usize,
    /// Whether all of the line so far has been strong, or slanted.
    all_strong: bool,
    all_slanted: bool,
    /// The line is one of a list.
    item: bool,
}

impl Writer {
    fn push(&mut self, text: &str) {
        if !text.trim().is_empty() {
            let first = self.text.trim().is_empty();
            self.all_strong = (first || self.all_strong) && self.strong > 0;
            self.all_slanted = (first || self.all_slanted) && self.slanted > 0;
        }
        self.text.push_str(text);
    }

    fn end_line(&mut self) {
        let text = self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        self.text.clear();
        if text.is_empty() {
            return;
        }
        self.lines.push(if self.all_strong {
            Line::Part { name: text, said: String::new() }
        } else if self.all_slanted {
            Line::Example(text.trim_matches(['"', '“', '”']).to_string())
        } else if self.item {
            Line::Definition(text)
        } else {
            Line::Text(text)
        });
        self.item = false;
    }
}

pub fn lines(html: &str) -> Vec<Line> {
    let mut out = Writer::default();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push(&decode(&rest[..at]));
        rest = &rest[at + 1..];
        // A "<" that does not start a tag is a letter like any other.
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            out.push("<");
            continue;
        }
        let Some(end) = rest.find('>') else {
            rest = "";
            break;
        };
        let tag = rest[..end].to_ascii_lowercase();
        rest = &rest[end + 1..];
        let (closing, tag) = tag.strip_prefix('/').map_or((false, tag.as_str()), |tag| (true, tag));
        let name = tag.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let count = |open: &mut usize| *open = if closing { open.saturating_sub(1) } else { *open + 1 };
        match name {
            // The word itself, which is shown already, and things that are not text.
            "k" | "style" | "script" | "head" if !closing => {
                let close = format!("</{name}");
                let after = rest.to_ascii_lowercase().find(&close).map_or(rest.len(), |at| at + close.len());
                rest = rest[after..].split_once('>').map_or("", |(_, rest)| rest);
            }
            // Coloured words are mostly parts of speech.
            "b" | "strong" | "font" | "pos" | "gr" => count(&mut out.strong),
            "i" | "em" | "ex" => count(&mut out.slanted),
            "li" => {
                out.end_line();
                out.item = !closing;
            }
            "br" | "div" | "p" | "tr" | "ul" | "ol" | "dl" | "dt" | "dd" | "hr" | "table" | "blockquote" | "def" | "article" | "h1"
            | "h2" | "h3" | "h4" | "h5" | "h6" | "section" => {
                // A block inside a list item is still the item.
                let item = out.item && out.text.trim().is_empty();
                out.end_line();
                out.item = item;
            }
            "td" | "th" => out.push(" "),
            _ => {}
        }
    }
    out.push(&decode(rest));
    out.end_line();
    out.lines
}

/// Text on one line, for a name that may hold tags.
pub fn unmarked(text: &str) -> String {
    let lines = lines(text).into_iter().map(|line| match line {
        Line::Part { name: text, .. } | Line::Definition(text) | Line::Example(text) | Line::Similar(text) | Line::Origin(text) | Line::Text(text) => text,
    });
    lines.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::lines;
    use crate::Line;

    fn text(text: &str) -> Line {
        Line::Text(text.into())
    }

    #[test]
    fn real_articles_become_tidy_lines() {
        let part = |name: &str| Line::Part { name: name.into(), said: String::new() };
        assert_eq!(
            lines("<div>/<font color=\"gray\">ʃənij</font>/<br>\n<font color=\"green\">noun, female</font><br><div>caterpillar</div></div>"),
            [text("/ʃənij/"), part("noun, female"), text("caterpillar")]
        );
        assert_eq!(
            lines("<div><ol><li><div>Europe</div></li><li><div>Europa</div></li></ol></div>"),
            [Line::Definition("Europe".into()), Line::Definition("Europa".into())]
        );
        assert_eq!(lines("<k>word</k>\n<b>n</b> a &amp; b<ex>an example</ex>"), [text("n a & ban example")]);
        assert_eq!(lines("a<br/><i>“one”</i>"), [text("a"), Line::Example("one".into())]);
    }

    #[test]
    fn broken_markup_loses_nothing_important() {
        assert_eq!(lines("5 < 6 &amp; 7 & 8 &#233;&#xE9; &bogus;"), [text("5 < 6 & 7 & 8 éé &bogus;")]);
        assert_eq!(lines("open <b>tag"), [text("open tag")]);
        assert_eq!(lines("cut off <div class="), [text("cut off")]);
        assert!(lines("").is_empty());
    }
}
