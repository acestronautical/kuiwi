//! Files that are not web pages: books go to the library.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use kb_net::Opened;
use url::Url;

/// What Kuiwi can open. The same list is in `kuiwi-book/src/details.rs`.
const BOOKS: [&str; 8] = ["epub", "mobi", "azw", "azw3", "prc", "fb2", "txt", "md"];

fn extension(name: &str) -> String {
    Path::new(name).extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

/// `%20` and the like, turned back.
fn decoded(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, others @ ..] = rest {
        let code = if *first == b'%' { others.get(..2).and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()) } else { None };
        out.push(code.unwrap_or(*first));
        rest = if code.is_some() { &others[2..] } else { others };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The name the server gives a file.
fn given(disposition: &str) -> Option<String> {
    let parts = || disposition.split(';').filter_map(|part| part.trim().split_once('='));
    let find = |name: &str| parts().find(|(key, _)| key.trim().eq_ignore_ascii_case(name)).map(|(_, value)| value.trim().trim_matches('"'));
    let name = match find("filename*") {
        Some(name) => decoded(name.rsplit("''").next()?),
        None => decoded(find("filename")?),
    };
    Some(name).filter(|name| !name.is_empty())
}

/// What to call a file, with an extension that says what it is.
fn name_of(url: &str, content_type: &str, disposition: &str) -> String {
    let last = || Url::parse(url).ok().and_then(|url| url.path_segments()?.next_back().map(decoded)).filter(|name| !name.is_empty());
    let name = given(disposition).or_else(last).unwrap_or_else(|| "Download".into());
    // No folders, and nothing that other computers do not allow in names.
    let mut name: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    name = name.trim_start_matches('.').trim().to_string();
    let kind = match content_type.split(';').next().unwrap_or("").trim() {
        "application/epub+zip" => "epub",
        "application/x-mobipocket-ebook" => "mobi",
        "application/vnd.amazon.ebook" | "application/vnd.amazon.mobi8-ebook" => "azw3",
        "application/x-fictionbook+xml" => "fb2",
        "application/pdf" => "pdf",
        _ => "",
    };
    // Project Gutenberg has books called "1342.epub3.images".
    let known = BOOKS.contains(&extension(&name).as_str());
    if !known && !kind.is_empty() && extension(&name) != kind {
        name = format!("{name}.{kind}");
    }
    let (stem, dot) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(stem, dot)| (stem, format!(".{dot}")));
    let stem: String = stem.chars().take(100).collect();
    format!("{}{dot}", stem.trim())
}

/// What a book will be called, or why it is of no use.
pub fn check(opened: &Opened) -> Result<String, String> {
    if !(200..300).contains(&opened.status) {
        return Err(format!("The site answered with error {}.", opened.status));
    }
    let name = name_of(&opened.url, &opened.content_type, &opened.disposition);
    let kind = extension(&name);
    if !BOOKS.contains(&kind.as_str()) {
        return Err(match kind.as_str() {
            "" => "Kuiwi can’t open this kind of file.".into(),
            kind => format!("Kuiwi can’t open {} files.", kind.to_uppercase()),
        });
    }
    Ok(name)
}

/// Saves a book in a folder. `progress` gets how much of it is here, in percent.
pub fn save(opened: Opened, name: &str, folder: &Path, progress: impl FnMut(Option<u64>)) -> Result<String, String> {
    let failed = |e: std::io::Error| format!("{name} could not be saved. {e}.");
    fs::create_dir_all(folder).map_err(failed)?;
    let part = folder.join(format!("{name}.part"));
    let done = copy(opened, &part, progress).and_then(|()| {
        let to = free(folder, name);
        fs::rename(&part, &to)?;
        Ok(to)
    });
    match done {
        Ok(to) => Ok(to.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(failed(e))
        }
    }
}

/// A name that is not taken.
fn free(folder: &Path, name: &str) -> PathBuf {
    let (stem, dot) = name.rsplit_once('.').unwrap_or((name, ""));
    (1..).map(|n| folder.join(if n == 1 { name.into() } else { format!("{stem} ({n}).{dot}") })).find(|path| !path.exists()).unwrap_or_default()
}

fn copy(opened: Opened, to: &Path, mut progress: impl FnMut(Option<u64>)) -> std::io::Result<()> {
    let length = opened.length.filter(|length| *length > 0);
    let mut file = File::create(to)?;
    let mut from = opened.reader();
    let mut buffer = vec![0; 64 * 1024];
    let (mut copied, mut told) = (0, Instant::now());
    progress(None);
    loop {
        let count = from.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        copied += count as u64;
        if told.elapsed() > Duration::from_secs(1) {
            told = Instant::now();
            progress(length.map(|length| (copied * 100 / length).min(100)));
        }
    }
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_get_sensible_names() {
        let name = |url: &str, kind: &str, disposition: &str| name_of(url, kind, disposition);
        assert_eq!(name("https://x.test/ebooks/1342.epub3.images", "application/epub+zip", ""), "1342.epub3.images.epub");
        assert_eq!(name("https://x.test/a/Moby%20Dick.epub?x=1", "application/octet-stream", ""), "Moby Dick.epub");
        assert_eq!(name("https://x.test/get", "", "attachment; filename=\"../../War: Peace.epub\""), "_.._War_ Peace.epub");
        assert_eq!(name("https://x.test/get", "", "attachment; filename=\"a.epub\"; filename*=UTF-8''%C3%89mile.epub"), "Émile.epub");
        assert_eq!(name("https://x.test/", "application/pdf", ""), "Download.pdf");
        assert!(name(&format!("https://x.test/{}.epub", "a".repeat(300)), "", "").len() < 120);
    }
}
