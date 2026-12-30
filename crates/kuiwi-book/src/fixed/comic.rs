//! Comics: pictures in a ZIP, RAR or TAR archive, one for each page.

use std::{
    cell::{Cell, RefCell},
    cmp::Ordering,
    fs::File,
    io::{BufReader, Cursor, Read, Seek, SeekFrom},
    path::Path,
    rc::Rc,
};

use anyhow::{Result, bail};
use image::GrayImage;
use zip::ZipArchive;

use crate::Details;

pub(crate) fn is_comic(path: &Path) -> bool {
    path.extension().is_some_and(|end| ["cbz", "cbr", "cbt"].iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

enum Archive {
    Zip(ZipArchive<BufReader<File>>),
    Rar(Box<rar_reader::Archive<BufReader<File>>>),
    /// With the name of each file, and where it is. Nothing is packed in these.
    Tar(BufReader<File>, Vec<(String, u64, u64)>),
}

impl Archive {
    /// Many are named after the wrong kind, so what is in them counts.
    fn open(path: &Path) -> Result<Self> {
        let mut file = BufReader::new(File::open(path)?);
        let mut start = Vec::new();
        file.by_ref().take(262).read_to_end(&mut start)?;
        file.rewind()?;
        if start.ends_with(b"ustar") {
            let mut files = Vec::new();
            for entry in tar::Archive::new(&mut file).entries_with_seek()? {
                let entry = entry?;
                if entry.header().entry_type().is_file() {
                    files.push((entry.path()?.to_string_lossy().into_owned(), entry.raw_file_position(), entry.size()));
                }
            }
            return Ok(Self::Tar(file, files));
        }
        match start.get(..4).unwrap_or_default() {
            b"Rar!" => Ok(Self::Rar(Box::new(rar_reader::Archive::new(file)?))),
            b"7z\xbc\xaf" => bail!("it is a 7-Zip file, which Kuiwi cannot read"),
            _ => Ok(Self::Zip(ZipArchive::new(file)?)),
        }
    }

    /// Every file's name, and its number.
    fn names(&self) -> Vec<(String, usize)> {
        match self {
            Self::Zip(zip) => (0..zip.len()).filter_map(|n| Some((zip.name_for_index(n)?.ok()?.into_owned(), n))).collect(),
            Self::Tar(_, files) => files.iter().enumerate().map(|(n, (name, ..))| (name.clone(), n)).collect(),
            Self::Rar(rar) => rar.entries().iter().enumerate().filter(|(_, entry)| entry.is_file()).map(|(n, entry)| (entry.name.clone(), n)).collect(),
        }
    }

    fn read(&mut self, index: usize, most: u64) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        match self {
            Self::Zip(zip) => {
                zip.by_index(index)?.take(most).read_to_end(&mut bytes)?;
            }
            Self::Rar(rar) => bytes = rar.extract_to_vec(index)?,
            Self::Tar(file, files) => {
                let (_, at, size) = files[index];
                file.seek(SeekFrom::Start(at))?;
                file.take(size.min(most)).read_to_end(&mut bytes)?;
            }
        }
        Ok(bytes)
    }
}

/// So that page 10 comes after page 9.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        match (digits(a), digits(b)) {
            (0, 0) => {
                let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else { return a.len().cmp(&b.len()) };
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
            }
            (0, _) | (_, 0) => return a.cmp(b),
            (n, m) => {
                let (x, y) = (a[..n].trim_start_matches('0'), b[..m].trim_start_matches('0'));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
                if order != Ordering::Equal {
                    return order;
                }
                (a, b) = (&a[n..], &b[m..]);
            }
        }
    }
}

fn is_picture(name: &str) -> bool {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    // What a Mac leaves in archives looks like pictures too.
    let ends = |end: &str| file.len() > end.len() && file.to_ascii_lowercase().ends_with(end);
    !file.starts_with('.') && !name.starts_with("__MACOSX") && [".jpg", ".jpeg", ".png", ".webp", ".gif", ".bmp"].iter().any(|end| ends(end))
}

pub(super) struct Comic {
    archive: RefCell<Archive>,
    /// The name and number of each page's file.
    files: Vec<(String, usize)>,
    pub is_backwards: bool,
    /// Pages that a chapter starts on, as the comic says itself.
    marked: Vec<(String, usize)>,
    sizes: Vec<Cell<Option<(f32, f32)>>>,
    /// The last few, as one page can take several screens.
    pictures: RefCell<Vec<(usize, Rc<GrayImage>)>>,
}

/// What most programs for comics write into them.
#[derive(Default)]
struct Info {
    details: Details,
    is_backwards: bool,
    marked: Vec<(String, usize)>,
}

fn read_info(text: &str) -> Option<Info> {
    let info = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let field = |name: &str| {
        let text = info.root_element().children().find(|node| node.tag_name().name() == name)?.text()?.trim();
        (!text.is_empty()).then(|| text.to_string())
    };
    let (series, number, title) = (field("Series"), field("Number").or_else(|| field("Volume")), field("Title"));
    let title = match (&series, &number) {
        (Some(series), Some(number)) => Some(match title {
            Some(title) => format!("{series} {number}: {title}"),
            None => format!("{series} {number}"),
        }),
        _ => title.or_else(|| series.clone()),
    };
    let pages = info.descendants().filter(|node| node.tag_name().name() == "Page");
    let marked = pages.filter_map(|page| {
        let name = page.attribute("Bookmark").map(str::trim).filter(|name| !name.is_empty())?;
        Some((name.to_string(), page.attribute("Image")?.parse().ok()?))
    });
    Some(Info {
        details: Details { title, author: field("Writer").or_else(|| field("Penciller")), published: field("Year"), isbn: None, description: field("Summary"), language: field("LanguageISO"), series, number },
        is_backwards: field("Manga").is_some_and(|manga| manga.eq_ignore_ascii_case("YesAndRightToLeft")),
        marked: marked.collect(),
    })
}

fn info(archive: &mut Archive) -> Info {
    let names = archive.names();
    let file = names.iter().find(|(name, _)| name.rsplit('/').next().is_some_and(|name| name.eq_ignore_ascii_case("ComicInfo.xml")));
    let text = file.and_then(|(_, index)| archive.read(*index, 4 << 20).ok());
    text.and_then(|text| read_info(&String::from_utf8_lossy(&text))).unwrap_or_default()
}

fn pages(archive: &Archive) -> Vec<(String, usize)> {
    let mut files = archive.names();
    files.retain(|(name, _)| is_picture(name));
    files.sort_by(|a, b| natural(&a.0, &b.0));
    files
}

pub(crate) fn details(path: &Path) -> Result<Details> {
    Ok(info(&mut Archive::open(path)?).details)
}

/// The files of the first few pages.
pub(crate) fn first_pictures(path: &Path, most: usize) -> Vec<Vec<u8>> {
    let Ok(mut archive) = Archive::open(path) else { return Vec::new() };
    pages(&archive).into_iter().take(most).filter_map(|(_, index)| archive.read(index, 64 << 20).ok()).collect()
}

/// Shades of gray are all there is in most comics, and all a screen can show. Leaving colours out saves half the time.
fn decoded(file: &[u8]) -> Option<GrayImage> {
    use zune_jpeg::{JpegDecoder, zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}};
    let jpeg = || {
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma));
        let gray = decoder.decode().ok()?;
        let info = decoder.info()?;
        GrayImage::from_raw(info.width.into(), info.height.into(), gray)
    };
    let picture = if file.starts_with(&[0xff, 0xd8]) { jpeg() } else { None };
    picture.or_else(|| image::load_from_memory(file).ok().map(|picture| picture.to_luma8())).filter(|picture| picture.width() > 0 && picture.height() > 0)
}

impl Comic {
    pub fn open(path: &Path) -> Result<Self> {
        let mut archive = Archive::open(path)?;
        let Info { is_backwards, marked, .. } = info(&mut archive);
        let files = pages(&archive);
        Ok(Self { sizes: vec![Cell::new(None); files.len()], archive: RefCell::new(archive), files, is_backwards, marked, pictures: RefCell::default() })
    }

    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// Without decoding the whole picture.
    pub fn size(&self, page: usize) -> (f32, f32) {
        const START: u64 = 256 << 10;
        if let Some(size) = self.sizes[page].get() {
            return size;
        }
        let archive = &mut *self.archive.borrow_mut();
        let start = match archive {
            Archive::Zip(_) | Archive::Tar(..) => archive.read(self.files[page].1, START).ok(),
            // It has to be unpacked from the beginning for each page.
            Archive::Rar(_) => None,
        };
        let size = start.and_then(|start| image::ImageReader::new(Cursor::new(start)).with_guessed_format().ok()?.into_dimensions().ok());
        let size = size.map_or((2.0, 3.0), |(w, h)| (w.max(1) as f32, h.max(1) as f32));
        self.sizes[page].set(Some(size));
        size
    }

    pub fn picture(&self, page: usize) -> Rc<GrayImage> {
        const KEPT: usize = 2;
        let mut pictures = self.pictures.borrow_mut();
        if let Some((_, picture)) = pictures.iter().find(|(known, _)| *known == page) {
            return picture.clone();
        }
        let (name, index) = &self.files[page];
        let picture = self.archive.borrow_mut().read(*index, u64::MAX).ok().and_then(|file| decoded(&file));
        let picture = Rc::new(picture.unwrap_or_else(|| {
            println!("a page cannot be shown: {name}");
            GrayImage::from_pixel(200, 300, image::Luma([255]))
        }));
        if pictures.len() == KEPT {
            pictures.remove(0);
        }
        pictures.push((page, picture.clone()));
        picture
    }

    /// Their names, how deep they are, and where they start.
    pub fn chapters(&self) -> Vec<(String, usize, Option<usize>)> {
        if !self.marked.is_empty() {
            return self.marked.iter().filter(|(_, page)| *page < self.files.len()).map(|(name, page)| (name.clone(), 0, Some(*page))).collect();
        }
        // Volumes often have a folder for each chapter.
        let folder = |page: usize| self.files[page].0.rsplit_once('/').map_or("", |(folder, _)| folder);
        let starts: Vec<usize> = (0..self.files.len()).filter(|page| *page == 0 || folder(*page) != folder(*page - 1)).collect();
        if starts.len() < 2 {
            return Vec::new();
        }
        starts.into_iter().map(|page| (folder(page).rsplit('/').next().unwrap_or_default().replace('_', " "), 0, Some(page))).filter(|(name, ..)| !name.is_empty()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{natural, is_picture, read_info};

    #[test]
    fn pages_come_in_the_order_people_count() {
        let mut names = ["p10.jpg", "p9.jpg", "P1.jpg", "p2b.jpg", "p002a.jpg", "a/1.jpg"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a/1.jpg", "P1.jpg", "p002a.jpg", "p2b.jpg", "p9.jpg", "p10.jpg"]);
        assert!(is_picture("a/1.JPG") && !is_picture("__MACOSX/a/._1.jpg") && !is_picture("ComicInfo.xml") && !is_picture(".jpg"));
    }

    #[test]
    fn a_comic_says_what_it_is() {
        let info = read_info(
            "\u{feff}<?xml version=\"1.0\"?><ComicInfo><Title>Here's Ranma</Title><Series>Ranma</Series><Number>1</Number><Writer>Rumiko Takahashi</Writer>\
             <Manga>YesAndRightToLeft</Manga><Pages><Page Image=\"0\"/><Page Image=\"4\" Bookmark=\"Part 1\"/></Pages></ComicInfo>",
        )
        .unwrap();
        assert_eq!(info.details.title.as_deref(), Some("Ranma 1: Here's Ranma"));
        assert_eq!((info.details.series.as_deref(), info.details.number.as_deref(), info.is_backwards), (Some("Ranma"), Some("1"), true));
        assert_eq!(info.marked, [("Part 1".to_string(), 4)]);
    }
}
