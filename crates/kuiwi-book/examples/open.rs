//! Times opening a book: `open BOOK FONT... [--times N]`.

use std::{path::PathBuf, time::Instant};

use kuiwi_book::{Book, PageStyle};

fn main() -> anyhow::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let times = args.iter().position(|arg| arg == "--times").map_or(1, |at| args.drain(at..).nth(1).and_then(|n| n.parse().ok()).unwrap_or(1));
    let files: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    for _ in 0..times {
        let start = Instant::now();
        let mut book = Book::open(&files[0], PageStyle::new(1264, 1680, 300), &files[1..], None)?;
        let opened = start.elapsed();
        book.draw(1)?;
        let first = start.elapsed();
        book.draw(2)?;
        println!("open {:?}, page 1 {:?}, page 2 {:?}", opened, first - opened, start.elapsed() - first);
    }
    Ok(())
}
