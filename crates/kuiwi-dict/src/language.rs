//! Which language a dictionary explains, going by its name.

/// Two letters, three letters (some have two sets), and the name in English.
const LANGUAGES: [(&str, &[&str]); 40] = [
    ("af", &["afr", "afrikaans"]),
    ("ar", &["ara", "arabic"]),
    ("bg", &["bul", "bulgarian"]),
    ("ca", &["cat", "catalan"]),
    ("cs", &["ces", "cze", "czech"]),
    ("cy", &["cym", "wel", "welsh"]),
    ("da", &["dan", "danish"]),
    ("de", &["deu", "ger", "german", "deutsch"]),
    ("el", &["ell", "gre", "greek"]),
    ("en", &["eng", "english"]),
    ("eo", &["epo", "esperanto"]),
    ("es", &["spa", "spanish", "español"]),
    ("et", &["est", "estonian"]),
    ("fa", &["fas", "per", "persian"]),
    ("fi", &["fin", "finnish"]),
    ("fr", &["fra", "fre", "french", "français"]),
    ("ga", &["gle", "irish"]),
    ("he", &["heb", "hebrew"]),
    ("hi", &["hin", "hindi"]),
    ("hr", &["hrv", "croatian"]),
    ("hu", &["hun", "hungarian"]),
    ("id", &["ind", "indonesian"]),
    ("is", &["isl", "ice", "icelandic"]),
    ("it", &["ita", "italian", "italiano"]),
    ("ja", &["jpn", "japanese"]),
    ("ko", &["kor", "korean"]),
    ("la", &["lat", "latin"]),
    ("lt", &["lit", "lithuanian"]),
    ("lv", &["lav", "latvian"]),
    ("nl", &["nld", "dut", "dutch"]),
    ("no", &["nor", "norwegian"]),
    ("pl", &["pol", "polish"]),
    ("pt", &["por", "portuguese"]),
    ("ro", &["ron", "rum", "romanian"]),
    ("ru", &["rus", "russian"]),
    ("sk", &["slk", "slo", "slovak"]),
    ("sv", &["swe", "swedish"]),
    ("tr", &["tur", "turkish"]),
    ("uk", &["ukr", "ukrainian"]),
    ("zh", &["zho", "chi", "chinese"]),
];

/// The first language named, as dictionaries say what they explain before what they explain it in. Short codes only count
/// in pairs such as "de-en", as "it" and "no" are words too.
pub fn of_dictionary(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()).collect();
    let short = |word: &str| LANGUAGES.iter().find(|(code, _)| *code == word).map(|(code, _)| *code);
    let long = |word: &str| LANGUAGES.iter().find(|(_, names)| names.contains(&word)).map(|(code, _)| *code);
    let pair = || words.windows(2).find(|two| short(two[1]).is_some() && name.contains(&format!("{}-{}", two[0], two[1]))).and_then(|two| short(two[0]));
    // First, as a name can have the first language in its own words, which are not all known here.
    pair().or_else(|| words.iter().find_map(|word| long(word)))
}

/// "de" for "de", "de-AT" or "deu".
pub fn code(language: &str) -> Option<&'static str> {
    let first = language.split(['-', '_']).next()?.trim().to_lowercase();
    LANGUAGES.iter().find(|(code, names)| *code == first || names.contains(&first.as_str())).map(|(code, _)| *code)
}

#[cfg(test)]
mod tests {
    use super::{code, of_dictionary};

    #[test]
    fn names_say_which_language_comes_first() {
        for (name, language) in [
            ("German - English Ding/FreeDict dictionary (de-en)", Some("de")),
            ("fra-eng", Some("fr")),
            ("suomi-English FreeDict+WikDict dictionary (fi-en)", Some("fi")),
            ("en-de", Some("en")),
            ("Oxford Dictionary", None),
            ("no idea what it is", None),
            ("Le Petit dictionnaire français", Some("fr")),
        ] {
            assert_eq!(of_dictionary(name), language, "{name}");
        }
        assert_eq!((code("en-GB"), code("DEU"), code("xx"), code("")), (Some("en"), Some("de"), None, None));
    }
}
