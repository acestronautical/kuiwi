//! Mobipocket paragraph spacing.
//!
//! MOBI has no CSS. A paragraph says `height="0pt" width="2em"`: the space above it and its first-line indent.
//! Converters copy those attributes into EPUBs too.

/// Kindles draw an `em` here larger than the text. Measured on an Oasis 3 with 35 px text: indents of 79 px for 2em
/// and 117 px for 3em, and spaces of about 192 px for 5em.
const INDENT_EM: f32 = 1.12;
const SPACE_EM: f32 = 1.1;

fn length(value: &str, em: f32) -> Option<(f32, &'static str)> {
    let value = value.trim();
    let (number, scale, unit) = if let Some(number) = value.strip_suffix("em") {
        (number, em, "em")
    } else if let Some(number) = value.strip_suffix("pt") {
        // Also measured: 2pt comes out as two pixels.
        (number, 1.0, "px")
    } else {
        return None;
    };
    let number: f32 = number.trim().parse().ok()?;
    Some((number * scale, unit))
}

/// The byte range of ` name="value"` in a tag, and its value.
fn attribute<'a>(tag: &'a str, lower: &str, name: &str) -> Option<(std::ops::Range<usize>, &'a str)> {
    let needle = format!("{name}=");
    let mut from = 0;
    while let Some(found) = lower[from..].find(&needle) {
        let start = from + found;
        let open = start + needle.len();
        from = open;
        if !lower[..start].ends_with(|c: char| c.is_ascii_whitespace()) {
            continue;
        }
        let quote = tag[open..].chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let close = open + 1 + tag[open + 1..].find(quote)?;
        return Some((start..close + 1, &tag[open + 1..close]));
    }
    None
}

/// Turns the spacing attributes of a block's opening tag into a `style`. `None` when it has none.
pub fn spacing_as_style(tag: &str) -> Option<String> {
    // Nearly every tag in a book ends here, so nothing is copied before it.
    let contains = |name: &str| crate::html::contains_ignore_ascii_case(tag, name);
    if !matches!(tag.as_bytes().get(1), Some(b'p' | b'P' | b'd' | b'D' | b'b' | b'B')) || !(contains("width=") || contains("height=")) {
        return None;
    }
    let lower = tag.to_ascii_lowercase();
    let name = lower.strip_prefix('<')?;
    let name = &name[..name.find(|c: char| !c.is_ascii_alphanumeric())?];
    if !matches!(name, "p" | "div" | "blockquote") {
        return None;
    }
    let height = attribute(tag, &lower, "height").and_then(|(at, value)| Some((at, length(value, SPACE_EM)?)));
    let width = attribute(tag, &lower, "width").and_then(|(at, value)| Some((at, length(value, INDENT_EM)?)));
    if height.is_none() && width.is_none() {
        return None;
    }

    let (above, unit) = height.as_ref().map_or((0.0, "px"), |(_, length)| *length);
    let mut style = format!("margin-top:{above:.2}{unit};margin-bottom:0;");
    if let Some((_, (indent, unit))) = &width {
        style.push_str(&format!("text-indent:{indent:.2}{unit};"));
    }
    let own = attribute(tag, &lower, "style");
    if let Some((_, value)) = &own {
        // Last, so the book's own style wins.
        style.push_str(value);
    }

    let mut cut: Vec<_> = [height.map(|h| h.0), width.map(|w| w.0), own.map(|o| o.0)].into_iter().flatten().collect();
    cut.sort_by_key(|range| std::cmp::Reverse(range.start));
    let mut out = tag.to_string();
    for range in cut {
        out.replace_range(range, "");
    }
    out.insert_str(1 + name.len(), &format!(" style=\"{}\"", style.replace('"', "'")));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::spacing_as_style;

    #[test]
    fn spacing_attributes_become_margins_and_an_indent() {
        assert_eq!(
            spacing_as_style("<p height=\"0pt\" width=\"2em\" align=\"justify\">").unwrap(),
            "<p style=\"margin-top:0.00px;margin-bottom:0;text-indent:2.24em;\"   align=\"justify\">"
        );
    }

    #[test]
    fn a_style_of_its_own_is_kept_and_wins() {
        let tag = spacing_as_style("<p width='1em' style='text-indent:0'>").unwrap();
        assert!(tag.contains("text-indent:1.12em;text-indent:0\""), "{tag}");
    }

    #[test]
    fn real_sizes_are_left_alone() {
        assert_eq!(spacing_as_style("<img width=\"2em\">"), None);
        assert_eq!(spacing_as_style("<div width=\"100%\">"), None);
        assert_eq!(spacing_as_style("<p data-width=\"2em\">"), None);
        assert_eq!(spacing_as_style("<pre width=\"2em\">"), None);
    }
}
