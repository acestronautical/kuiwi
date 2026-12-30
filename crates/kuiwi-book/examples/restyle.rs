//! Times changing how pages look, as someone reading does: `restyle BOOK PAGE FONT...`. CRE_LAYOUT_PROFILE=1 says more, and TIMES=50 goes on
//! for longer, for a profiler.

use std::{path::PathBuf, time::Instant};

use kuiwi_book::{Book, PageStyle};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fonts: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
    let mut style = PageStyle::new(1264, 1680, 300);
    let start = Instant::now();
    let mut book = Book::open(args[0].as_ref(), style.clone(), &fonts, None)?;
    println!("open {:?}", start.elapsed());
    let mut page = args[1].parse()?;
    book.draw(page)?;
    let place = book.place(page)?;
    let times = std::env::var("TIMES").ok().and_then(|times| times.parse().ok()).unwrap_or(1);
    for size in [5, 4, 5, 6, 5].repeat(times) {
        style.size = size;
        eprintln!("--- size {size}");
        let start = Instant::now();
        page = book.restyle(style.clone(), &fonts, page, &place)?;
        let laid_out = start.elapsed();
        book.draw(page)?;
        println!("size {size}: laid out {laid_out:?}, drawn {:?}", start.elapsed() - laid_out);
    }
    Ok(())
}
