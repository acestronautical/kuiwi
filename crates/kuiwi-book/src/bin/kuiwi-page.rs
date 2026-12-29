//! Draws the page of a book that contains some text, to compare it with a picture of another reader.
//!
//! kuiwi-page [--no-kerning] BOOK FONT_FAMILY OUT.pgm "text on the page" FONT_FILE...

use std::{io::Write, path::PathBuf};

use anyhow::{Context, Result, bail};
use kuiwi_book::{Book, PageStyle};

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let kerning = args.first().is_none_or(|arg| arg != "--no-kerning");
    if !kerning {
        args.remove(0);
    }
    let [book, family, out, text, fonts @ ..] = args.as_slice() else {
        bail!("usage: kuiwi-page [--no-kerning] BOOK FONT_FAMILY OUT.pgm \"text on the page\" FONT_FILE...");
    };
    let mut style = PageStyle::new(1264, 1680, 300);
    style.family = family.clone();
    style.kerning = kerning;
    let fonts: Vec<PathBuf> = fonts.iter().map(PathBuf::from).collect();
    let mut book = Book::open(book.as_ref(), style, &fonts)?;
    book.finish_layout()?;
    let page = *book.find(text)?.first().context("that text is not in the book")?;
    let drawn = book.draw(page)?;
    let mut file = std::fs::File::create(out)?;
    write!(file, "P5\n{} {}\n255\n", drawn.width, drawn.height)?;
    file.write_all(&drawn.gray)?;
    println!("page {page} of {}", book.pages());
    Ok(())
}
