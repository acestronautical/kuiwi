//! Kuiwi on a computer.
//!
//! kuiwi BOOK [--port 8780] [--screen 1264x1680@300] [--font NAME] [--fonts DIR]... [--no-kerning]
//!
//! Opens in a web browser. With --do, runs steps instead and then ends:
//! tap:X,Y  swipe:X,Y,X,Y  next  back  page:N  find:TEXT  shot:FILE.pgm

mod view;

use std::{io::Write, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use kuiwi_book::{Book, PageStyle, families};
use kuiwi_ui::{Canvas, Input, Outcome, Reader, ReaderSettings, Status, Way};

/// How far a finger may slip and still tap, in pixels.
const SLOP: f32 = 28.0;

struct Options {
    book: PathBuf,
    port: u16,
    screen: (u32, u32, u32),
    font: String,
    fonts: Vec<PathBuf>,
    kerning: bool,
    steps: Vec<String>,
}

fn options() -> Result<Options> {
    let mut found = Options {
        book: PathBuf::new(),
        port: 8780,
        screen: (1264, 1680, 300),
        font: "Literata".into(),
        fonts: vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"))],
        kerning: true,
        steps: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => found.port = value()?.parse()?,
            "--screen" => {
                let text = value()?;
                let numbers: Vec<u32> = text.split(['x', '@']).filter_map(|n| n.parse().ok()).collect();
                let [w, h, dpi] = numbers[..] else { bail!("--screen looks like 1264x1680@300") };
                found.screen = (w, h, dpi);
            }
            "--font" => found.font = value()?,
            "--fonts" => found.fonts.push(value()?.into()),
            "--no-kerning" => found.kerning = false,
            "--do" => found.steps.push(value()?),
            _ => found.book = arg.into(),
        }
    }
    if found.book.as_os_str().is_empty() {
        bail!("usage: kuiwi BOOK [--port 8780] [--screen 1264x1680@300] [--font NAME] [--fonts DIR]");
    }
    Ok(found)
}

fn finger(from: (f32, f32), to: (f32, f32)) -> Input {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs().max(dy.abs()) < SLOP {
        return Input::Tap { x: from.0, y: from.1 };
    }
    let way = match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
        (true, true, _) => Way::Right,
        (true, false, _) => Way::Left,
        (false, _, true) => Way::Down,
        (false, _, false) => Way::Up,
    };
    Input::Swipe { way, from, to }
}

struct App {
    reader: Reader,
    canvas: Canvas,
    width: u32,
    height: u32,
}

impl App {
    fn new(options: &Options) -> Result<Self> {
        let (width, height, dpi) = options.screen;
        let families: Vec<_> = options.fonts.iter().flat_map(|dir| families(dir)).collect();
        let mut canvas = Canvas::new(width, height, dpi);
        for family in &families {
            canvas.add_font(&family.files[0]);
        }
        let mut style = PageStyle::new(width, height, dpi);
        style.kerning = options.kerning;
        style.family.clone_from(&options.font);
        let font = families
            .iter()
            .find(|family| family.name == style.family)
            .with_context(|| format!("there is no font called {}", style.family))?;
        let book = Book::open(&options.book, style, &font.files)?;
        let reader = Reader::new(book, families, ReaderSettings::default())?;
        Ok(Self { reader, canvas, width, height })
    }

    fn draw(&mut self) -> Result<()> {
        let status = Status { time: "9:41 PM".into(), battery: 80, charging: false };
        self.reader.draw(&mut self.canvas, &status)
    }

    /// Does one step. Returns whether the screen should be drawn again.
    fn step(&mut self, step: &str) -> Result<bool> {
        let (what, rest) = step.split_once(':').unwrap_or((step, ""));
        let numbers: Vec<f32> = rest.split(',').filter_map(|n| n.parse().ok()).collect();
        let input = match (what, &numbers[..]) {
            ("tap", [x, y]) => Input::Tap { x: *x, y: *y },
            ("swipe", [x, y, to_x, to_y]) => finger((*x, *y), (*to_x, *to_y)),
            ("next", _) => Input::Forward,
            ("back", _) => Input::Back,
            ("page", [n]) => return self.reader.go_to(*n as usize).map(|()| true),
            ("find", _) => {
                let page = self.reader.find(rest)?.with_context(|| format!("{rest:?} is not in the book"))?;
                return self.reader.go_to(page).map(|()| true);
            }
            ("shot", _) => {
                let mut file = std::fs::File::create(rest)?;
                write!(file, "P5\n{} {}\n255\n", self.width, self.height)?;
                file.write_all(&self.canvas.gray)?;
                println!("{rest}: page {}", self.reader.page());
                return Ok(false);
            }
            _ => bail!("unknown step {step:?}"),
        };
        match self.reader.input(&self.canvas, input)? {
            Outcome::Nothing => Ok(false),
            Outcome::Redraw => Ok(true),
            Outcome::Library => {
                println!("the library comes next");
                Ok(false)
            }
        }
    }

    /// Waits until everything has been drawn.
    fn settle(&mut self) -> Result<()> {
        self.draw()?;
        while self.reader.idle()? || !self.reader.settled() {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.draw()
    }
}

fn main() -> Result<()> {
    let options = options()?;
    let mut app = App::new(&options)?;
    if options.steps.is_empty() {
        return view::serve(&mut app, options.port);
    }
    app.settle()?;
    for step in &options.steps {
        app.step(step)?;
        app.settle()?;
    }
    Ok(())
}
