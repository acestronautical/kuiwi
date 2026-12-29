//! Runs `kuiwi-web`, the program that loads web pages.

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, channel},
};

use anyhow::{Context, Result};
use kuiwi_ui::web::{Ask, News};

/// Where to find it and what it needs.
pub struct Web {
    program: PathBuf,
    data: PathBuf,
    downloads: PathBuf,
    fonts: Vec<PathBuf>,
    running: Option<Running>,
}

struct Running {
    child: Child,
    asks: ChildStdin,
    news: Receiver<News>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Reads one piece of news, with the picture after it.
fn hear(from: &mut impl BufRead) -> Result<News> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        return Ok(News::Gone);
    }
    let mut news = serde_json::from_str(&line)?;
    if let News::Page { width, height, picture, .. } = &mut news {
        *picture = vec![0; *width as usize * *height as usize];
        from.read_exact(picture)?;
    }
    Ok(news)
}

impl Web {
    /// Nothing if the program is not there.
    pub fn find(program: &Path, data: &Path, downloads: &Path, fonts: &Path) -> Option<Self> {
        let faces = ["Noto Sans/Regular", "Noto Sans/Bold", "Noto Sans/Italic", "Noto Serif/Regular", "Noto Serif/Bold", "Noto Serif/Italic"];
        program.is_file().then(|| Self {
            program: program.into(),
            data: data.into(),
            downloads: downloads.into(),
            fonts: faces
                .iter()
                .map(|face| fonts.join(format!("{face}.ttf")))
                // Signs that those do not have. Not for reading, so they are elsewhere.
                .chain(["DejaVuSans.ttf", "NotoEmoji.ttf"].map(|file| fonts.with_file_name("symbols").join(file)))
                .collect(),
            running: None,
        })
    }

    fn start(&self) -> Result<Running> {
        let mut child = Command::new(&self.program)
            .arg(&self.data)
            .arg(&self.downloads)
            .args(&self.fonts)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("the browser cannot start")?;
        let asks = child.stdin.take().context("the browser cannot be asked")?;
        let mut from = BufReader::new(child.stdout.take().context("the browser cannot be heard")?);
        let (sender, news) = channel();
        std::thread::spawn(move || {
            loop {
                let news = hear(&mut from).unwrap_or_else(|e| {
                    eprintln!("web: {e:#}");
                    News::Gone
                });
                let gone = news == News::Gone;
                if sender.send(news).is_err() || gone {
                    return;
                }
            }
        });
        Ok(Running { child, asks, news })
    }

    pub fn ask(&mut self, ask: &Ask) -> Result<()> {
        let line = serde_json::to_string(ask)?;
        let running = match self.running.take() {
            Some(running) => running,
            None => self.start()?,
        };
        writeln!(self.running.insert(running).asks, "{line}").context("the browser has stopped")
    }

    pub fn news(&mut self) -> Option<News> {
        let news = self.running.as_ref()?.news.try_recv().ok()?;
        if news == News::Gone {
            self.running = None;
        }
        Some(news)
    }

    pub fn stop(&mut self) {
        self.running = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_follow_their_news() {
        let line = r#"{"news":"page","url":"u","title":"t","new":true,"article":false,"y":0.0,"tall":2.0,"x":0.0,"wide":2.0,"width":2,"height":1}"#;
        let mut from = std::io::Cursor::new(format!("{line}\nab{{\"news\":\"nothing\"}}\n"));
        let News::Page { picture, new: true, .. } = hear(&mut from).unwrap() else { panic!() };
        assert_eq!(picture, b"ab");
        assert_eq!(hear(&mut from).unwrap(), News::Nothing);
        assert_eq!(hear(&mut from).unwrap(), News::Gone);
    }
}
