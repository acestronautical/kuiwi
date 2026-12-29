//! Reading fonts: one folder per family, holding Regular, Italic, Bold and BoldItalic files.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    /// The folder's name, which must be the name the font files declare.
    pub name: String,
    /// Regular first.
    pub files: Vec<PathBuf>,
}

pub fn families(dir: &Path) -> Vec<Family> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Family> = entries
        .flatten()
        .filter_map(|entry| {
            let files: Vec<PathBuf> = ["Regular", "Italic", "Bold", "BoldItalic"]
                .iter()
                .filter_map(|face| {
                    ["ttf", "otf"]
                        .iter()
                        .map(|kind| entry.path().join(format!("{face}.{kind}")))
                        .find(|path| path.is_file())
                })
                .collect();
            let regular = files.first()?.file_stem()? == "Regular";
            regular.then(|| Family {
                name: entry.file_name().to_string_lossy().into_owned(),
                files,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}
