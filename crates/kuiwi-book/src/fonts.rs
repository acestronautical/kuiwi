//! Reading fonts. Files can be loose or in folders, and are put together by the names inside them.

use std::path::{Path, PathBuf};

use cre_lib::fonts::{FontFace, parse_font_metadata};

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    /// As the font files declare it.
    pub name: String,
    /// The one for plain text first, then bold and italics where there are any.
    pub files: Vec<PathBuf>,
}

fn is_font(path: &Path) -> bool {
    path.extension().is_some_and(|ending| ["ttf", "otf", "ttc"].iter().any(|kind| ending.eq_ignore_ascii_case(kind)))
}

fn find(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => find(&path, files),
            Ok(kind) if kind.is_file() && is_font(&path) => files.push(path),
            _ => {}
        }
    }
}

/// The fonts in this folder for signs and writing that others do not have, in the order to look through them.
pub fn fallbacks(folder: &Path) -> Vec<PathBuf> {
    let names = ["DejaVuSans", "NotoSansThai", "NotoSansDevanagari", "NotoSansBengali", "NotoSansTamil", "DroidSansFallbackFull", "NotoEmoji"];
    names.iter().map(|name| folder.join(name).with_extension("ttf")).filter(|file| file.is_file()).collect()
}

/// The four files a book needs, from what may be many weights.
fn choose(faces: &[FontFace]) -> Vec<PathBuf> {
    let nearest = |italic: bool, weight: i32, at_least: i32| {
        faces
            .iter()
            .filter(|face| face.italic == italic && face.weight >= at_least)
            .min_by_key(|face| (face.weight - weight).abs())
            .map(|face| face.path.clone())
    };
    let plain = nearest(false, 400, 0).or_else(|| nearest(true, 400, 0));
    let mut files: Vec<PathBuf> = Vec::new();
    // A file with several weights in it serves for bold too.
    for file in [plain, nearest(true, 400, 0), nearest(false, 700, 600), nearest(true, 700, 600)].into_iter().flatten() {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    files
}

/// Every file of a family in a folder.
pub fn font_files(folder: &Path, name: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    find(folder, &mut files);
    files.retain(|file| parse_font_metadata(file).iter().any(|face| face.family == name));
    files
}

/// Every family in these folders and the folders inside them. When two folders have the same one, the later one counts.
pub fn families(folders: &[PathBuf]) -> Vec<Family> {
    let mut found: Vec<Family> = Vec::new();
    for folder in folders {
        let mut files = Vec::new();
        find(folder, &mut files);
        files.sort();
        // Emoji and pictures are no use for reading.
        let faces = files.iter().flat_map(|file| parse_font_metadata(file)).filter(|face| !face.color && !face.bitmap);
        let mut groups: Vec<(String, Vec<FontFace>)> = Vec::new();
        for face in faces {
            match groups.iter_mut().find(|(name, _)| *name == face.family) {
                Some((_, faces)) => faces.push(face),
                None => groups.push((face.family.clone(), vec![face])),
            }
        }
        for (name, faces) in groups {
            found.retain(|family| family.name != name);
            found.push(Family { name, files: choose(&faces) });
        }
    }
    found.sort_by_key(|family| family.name.to_lowercase());
    found
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::families;

    #[test]
    fn loose_files_are_put_together_by_the_names_inside_them() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        let ours = families(std::slice::from_ref(&assets));
        // Each has a folder of its own, named after it. Those with every weight in one file need fewer files.
        let folders = fs::read_dir(&assets).unwrap().flatten().filter(|entry| entry.path().is_dir()).count();
        assert_eq!(ours.len(), folders);
        for family in &ours {
            let plain = &family.files[0];
            assert!(plain.starts_with(assets.join(&family.name)), "{family:?}");
            assert!(["Regular", "Upright"].contains(&plain.file_stem().unwrap().to_str().unwrap()), "{family:?}");
        }

        let folder = std::env::temp_dir().join(format!("kuiwi-fonts-{}", std::process::id()));
        fs::create_dir_all(folder.join("inside")).unwrap();
        fs::copy(assets.join("Literata/Bold.ttf"), folder.join("a.TTF")).unwrap();
        fs::copy(assets.join("Literata/Regular.ttf"), folder.join("inside/z.ttf")).unwrap();
        fs::write(folder.join("broken.ttf"), "not a font").unwrap();
        fs::write(folder.join("._a.ttf"), "left by a Mac").unwrap();
        let found = families(std::slice::from_ref(&folder));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].files.len()), ("Literata", 2));
        assert!(found[0].files[0].ends_with("z.ttf"), "plain text comes first");

        let both = families(&[assets, folder.clone()]);
        assert_eq!(both.len(), folders);
        assert!(both.iter().any(|family| family.files[0].starts_with(&folder)), "an added one replaces ours");
        fs::remove_dir_all(&folder).unwrap();
    }
}
