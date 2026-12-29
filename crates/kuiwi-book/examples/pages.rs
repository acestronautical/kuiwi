//! Prints a checksum of every page of a book, to compare two versions.
use std::{hash::{DefaultHasher, Hash, Hasher}, path::PathBuf};
fn main() {
    let fonts: Vec<PathBuf> = ["Regular", "Bold", "Italic", "BoldItalic"].iter().map(|n| format!("assets/fonts/Libron/{n}.ttf").into()).collect();
    for book in std::env::args().skip(1) {
        let mut b = kuiwi_book::Book::open(book.as_ref(), kuiwi_book::PageStyle::new(632, 840, 150), &fonts, None).unwrap();
        b.finish_layout().unwrap();
        let mut h = DefaultHasher::new();
        for page in 1..=b.pages() { b.draw(page).unwrap().gray.hash(&mut h); }
        println!("{:016x} {} pages {}", h.finish(), b.pages(), book.rsplit('/').next().unwrap());
    }
}
