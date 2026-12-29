//! Loads web pages for Kuiwi. It reads what to do from its input and answers with pictures of pages, so that a page that
//! goes wrong takes only this program with it.
//!
//!   kuiwi-web DATA DOWNLOADS FONT...

mod files;
mod html;
mod talk;

use std::{
    io::{BufRead, Read, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::Ordering,
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    time::{Duration, Instant},
};

use kb_engine::{ClickKind, Page, Submit};
use kb_net::SyncNet;
use talk::{Ask, Look, News};

/// The most HTML in a page, and the most bytes in a picture or anything else it needs.
const LARGEST: u64 = 8 * 1024 * 1024;
/// Pages left in memory for going back.
const KEPT: usize = 2;
/// How often a page may change by itself, and for how long after the last touch.
const LIVE: Duration = Duration::from_secs(3);
const LIVE_FOR: Duration = Duration::from_secs(10 * 60);

type Outcome<T> = Result<T, String>;

struct Open {
    page: Page,
    /// The whole page, while only its article is on show.
    whole: Option<Page>,
    net: Arc<SyncNet>,
    url: String,
    look: Look,
    /// Pictures that had arrived when it was last drawn.
    arrived: usize,
}

struct Browser {
    downloads: PathBuf,
    open: Option<Open>,
    kept: Vec<Open>,
    /// The picture Kuiwi has, and screens drawn ahead with their heights.
    shown: Vec<u8>,
    ahead: Vec<(f64, Vec<u8>)>,
    /// A book that is ready to be downloaded, and its name.
    offer: Option<(kb_net::Opened, String)>,
}

fn say(news: &News, picture: &[u8]) {
    let mut out = std::io::stdout().lock();
    let line = serde_json::to_string(news).unwrap_or_default();
    let sent = writeln!(out, "{line}").and_then(|()| out.write_all(picture)).and_then(|()| out.flush());
    if sent.is_err() {
        // Kuiwi has gone.
        std::process::exit(0);
    }
}

/// Links are often a mid gray, which is faint on e-ink. This darkens the darker half and leaves the rest.
fn darken(picture: &mut [u8]) {
    let mut table: [u8; 256] = std::array::from_fn(|gray| gray as u8);
    for (gray, to) in table.iter_mut().enumerate().take(160) {
        *to = ((gray as f32 / 160.0).powf(1.7) * 160.0) as u8;
    }
    picture.iter_mut().for_each(|gray| *gray = table[*gray as usize]);
}

fn arrived(net: &SyncNet) -> usize {
    let stats = net.stats();
    stats.done.load(Ordering::Relaxed) + stats.deferred_done.load(Ordering::Relaxed)
}

fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Where a link really leads, when a search engine counts clicks on the way.
fn direct(url: String) -> String {
    let real = url::Url::parse(&url).ok().filter(|url| url.domain().is_some_and(|name| name.ends_with("duckduckgo.com")) && url.path() == "/l/");
    real.and_then(|url| url.query_pairs().find(|(name, _)| name == "uddg").map(|(_, to)| to.into_owned())).unwrap_or(url)
}

impl Open {
    fn new(html: &str, url: &str, look: &Look) -> Self {
        let net = Arc::new(SyncNet::new(LARGEST));
        net.set_images_allowed(look.pictures);
        // Words first.
        net.set_defer_images(true);
        let page = Page::new_scaled(&html::prepare(html, look.pictures), &html::base(html, url), look.width, look.height, net.clone(), &mut || true, Some(look.css_width));
        let arrived = arrived(&net);
        Self { page, whole: None, net, url: url.into(), look: look.clone(), arrived }
    }

    /// The height of the next screen or the one before. No line is cut in two between them.
    fn next(&self, forward: bool) -> f64 {
        let (y, tall) = (self.page.scroll_y(), f64::from(self.look.height));
        let lines = self.page.text_lines();
        let to = if forward {
            // Lines at the very foot of the screen are cut. Something in the way, like a tall picture, should not hold it up.
            let cut = lines.iter().find(|line| line.bottom > y + tall && line.top < y + tall && line.top > y + tall * 0.7);
            cut.map_or(y + tall, |line| line.top.floor())
        } else {
            let from = y - tall;
            let first = lines.iter().find(|line| line.top >= from && line.top < from + tall * 0.3);
            first.map_or(from, |line| line.top.floor())
        };
        to.clamp(0.0, self.page.max_scroll())
    }
}

impl Browser {
    fn draw(&mut self) -> Vec<u8> {
        let mut picture = self.open.as_mut().map(|open| open.page.render_gray()).unwrap_or_default();
        darken(&mut picture);
        picture
    }

    /// Sends Kuiwi the page as it is now.
    fn show(&mut self, new: bool) {
        let y = self.open.as_ref().map_or(0.0, |open| open.page.scroll_y());
        let ready = self.ahead.iter().position(|(at, _)| *at == y).map(|at| self.ahead.swap_remove(at).1);
        let picture = ready.unwrap_or_else(|| self.draw());
        let Some(open) = &self.open else { return say(&News::Nothing, &[]) };
        let news = News::Page {
            url: open.url.clone(),
            title: open.page.title.clone(),
            new,
            article: open.whole.is_some(),
            y,
            tall: open.page.content_height(),
            x: open.page.scroll_x(),
            wide: open.page.content_width(),
            width: open.look.width,
            height: open.look.height,
        };
        say(&news, &picture);
        self.shown = picture;
    }

    /// Sends the page only if it looks different. Returns whether it did.
    fn show_changes(&mut self) -> bool {
        self.ahead.clear();
        let picture = self.draw();
        let changed = picture != self.shown;
        if changed {
            let y = self.open.as_ref().map_or(0.0, |open| open.page.scroll_y());
            self.ahead.push((y, picture));
            self.show(false);
        }
        changed
    }

    fn scroll(&mut self, y: f64) {
        if let Some(open) = &mut self.open {
            open.page.scroll_to(y);
        }
        self.show(false);
    }

    /// Goes to an address, and wherever that leads.
    fn go(&mut self, url: &str, form: Option<&[(String, String)]>, look: &Look, y: f64) -> Outcome<()> {
        let (mut url, mut form) = (url.to_string(), form);
        for _ in 0..6 {
            say(&News::Loading { url: url.clone() }, &[]);
            let opened = kb_net::open(&url, form.take()).map_err(|e| explain(&e))?;
            let (at, kind, status) = (opened.url.clone(), opened.content_type.to_ascii_lowercase(), opened.status);
            let is = |some: &[&str]| some.iter().any(|name| kind.starts_with(name));
            let is_page = kind.is_empty() || is(&["text/html", "application/xhtml"]);
            let is_text = is(&["text/", "application/json", "application/xml", "application/rss", "application/atom"]);
            let is_file = opened.disposition.trim_start().to_ascii_lowercase().starts_with("attachment");
            if is_file || !(is_page || is_text || is(&["image/"])) {
                let name = files::check(&opened)?;
                say(&News::Offer { name: name.clone(), size: opened.length }, &[]);
                self.offer = Some((opened, name));
                return Ok(());
            }
            let html = if is_page {
                body(opened, &kind)?
            } else if is_text {
                format!("<!doctype html><title>{}</title><pre style=\"white-space:pre-wrap\">{}</pre>", html::escape(&at), html::escape(&body(opened, &kind)?))
            } else {
                format!("<!doctype html><title>{0}</title><img style=\"max-width:100%\" alt=\"A picture\" src=\"{0}\">", html::escape(&at))
            };
            if html.trim().is_empty() {
                return Err(if status == 200 { "The page is empty.".into() } else { format!("The site answered with error {status}.") });
            }
            if let Some(to) = html::redirect(&html, &at) {
                url = to;
                continue;
            }
            // Room for the new page.
            if let Some(old) = self.open.take() {
                self.kept.insert(0, old);
                self.kept.truncate(KEPT);
            }
            self.ahead.clear();
            let open = Open::new(&html, &at, look);
            let next = open.page.take_navigation();
            self.open = Some(open);
            if let Some(to) = next.and_then(|to| self.open.as_ref()?.page.resolve(&to)).filter(|to| *to != at) {
                self.open = None;
                url = to;
                continue;
            }
            self.arrive(y);
            return Ok(());
        }
        Err("The site keeps sending Kuiwi from one address to another.".into())
    }

    /// Shows a page that has just been opened, and starts on its pictures.
    fn arrive(&mut self, y: f64) {
        if let Some(open) = &mut self.open {
            open.page.render_gray();
            let part = open.url.split_once('#').map(|(_, part)| part.to_string());
            if y > 0.0 {
                open.page.scroll_to(y);
            } else if let Some(part) = part {
                open.page.scroll_to_fragment(&part);
            }
            open.page.start_deferred_images();
        }
        self.show(true);
        kb_net::save_cookies();
    }

    fn follow(&mut self, submit: Submit) -> Outcome<()> {
        let Some(look) = self.open.as_ref().map(|open| open.look.clone()) else { return Ok(()) };
        match submit {
            Submit::Get(url) => self.go(&url, None, &look, 0.0),
            Submit::Post { url, fields } => self.go(&url, Some(&fields), &look, 0.0),
        }
    }

    fn tap(&mut self, x: f32, y: f32) -> Outcome<()> {
        let Some(open) = &mut self.open else {
            say(&News::Nothing, &[]);
            return Ok(());
        };
        let page = &mut open.page;
        if let Some(select) = page.select_at(x, y) {
            say(&News::Choices { field: select.key, choices: select.options }, &[]);
            return Ok(());
        }
        if let Some(field) = page.input_at(x, y) {
            say(&News::Field { field: field.key, text: field.value, password: field.password }, &[]);
            return Ok(());
        }
        let ticked = page.toggle_choice_at(x, y);
        let (link, submit) = (page.link_at(x, y).map(direct), page.form_submit_at(x, y));
        let click = page.click_at(x, y);
        let sent = page.take_navigation().and_then(|to| page.resolve(&to));
        let to = sent.or(link.filter(|_| click != ClickKind::Prevented)).filter(|to| is_web(to));
        if let Some(to) = to {
            let (before, part) = to.split_once('#').unwrap_or((&to, ""));
            if to.contains('#') && open.url.split('#').next() == Some(before) && page.scroll_to_fragment(part) {
                self.show(false);
                return Ok(());
            }
            return self.follow(Submit::Get(to));
        }
        if click != ClickKind::Prevented
            && let Some(submit) = submit
            && page.form_submit_allowed(x, y)
        {
            return self.follow(submit);
        }
        if !(ticked || click != ClickKind::None) || !self.show_changes() {
            say(&News::Nothing, &[]);
        }
        Ok(())
    }

    fn article(&mut self, on: bool) -> Outcome<()> {
        let Some(open) = &mut self.open else { return Ok(()) };
        if on && open.whole.is_none() {
            let html = open.page.reader_html().ok_or("There is no article on this page.")?;
            let look = &open.look;
            let article = Page::new_scaled(&html, open.page.base_url(), look.width, look.height, open.net.clone(), &mut || true, Some(look.css_width));
            open.whole = Some(std::mem::replace(&mut open.page, article));
        } else if !on && let Some(whole) = open.whole.take() {
            open.page = whole;
        }
        self.ahead.clear();
        self.show(false);
        Ok(())
    }

    fn answer(&mut self, ask: Ask) -> Outcome<()> {
        let offer = self.offer.take();
        match ask {
            Ask::Save => {
                let (opened, name) = offer.ok_or("There is nothing to download.")?;
                let saved = files::save(opened, &name, &self.downloads, |percent| say(&News::Saving { name: name.clone(), percent }, &[]))?;
                say(&News::Saved { name: saved }, &[]);
            }
            Ask::Open { url, look, y, back } => {
                let same = |open: &Open| back && open.url == url && open.look == look;
                if let Some(at) = self.kept.iter().position(same) {
                    self.open = Some(self.kept.remove(at));
                    self.ahead.clear();
                    self.show(true);
                    return Ok(());
                }
                self.go(&url, None, &look, y)?;
            }
            Ask::Turn { forward } => match self.open.as_ref().map(|open| (open.page.scroll_y(), open.next(forward))) {
                Some((from, to)) if (from - to).abs() > 1.0 => {
                    self.ahead.push((from, std::mem::take(&mut self.shown)));
                    self.scroll(to);
                }
                _ => say(&News::Nothing, &[]),
            },
            Ask::Side { x, y, by } => match self.open.as_mut().and_then(|open| open.page.scroll_side(x, y, by)) {
                Some(true) if self.show_changes() => {}
                Some(_) => say(&News::Nothing, &[]),
                None => return self.answer(Ask::Turn { forward: by > 0.0 }),
            },
            Ask::Tap { x, y } => self.tap(x, y)?,
            Ask::Type { field, text, enter } => {
                let Some(open) = &mut self.open else { return Ok(()) };
                open.page.set_input_value(field, &text);
                let submit = if enter { open.page.submit_field(field) } else { None };
                let sent = open.page.take_navigation().and_then(|to| open.page.resolve(&to));
                if let Some(submit) = sent.map(Submit::Get).or(submit) {
                    // It shows what was typed while the next page loads.
                    self.show_changes();
                    return self.follow(submit);
                }
                if !self.show_changes() {
                    say(&News::Nothing, &[]);
                }
            }
            Ask::Pick { field, choice } => {
                if let Some(open) = &mut self.open {
                    open.page.select_pick(field, choice);
                }
                if !self.show_changes() {
                    say(&News::Nothing, &[]);
                }
            }
            Ask::Article { on } => self.article(on)?,
            Ask::Forget => {
                kb_net::forget();
                self.kept.clear();
                say(&News::Nothing, &[]);
            }
        }
        Ok(())
    }

    /// Draws the next screen and the one before while nobody is waiting. Returns whether there was anything to do.
    fn look_ahead(&mut self) -> bool {
        let Some(open) = &self.open else { return false };
        let y = open.page.scroll_y();
        let near = [open.next(true), open.next(false)];
        self.ahead.retain(|(at, _)| near.contains(at));
        let Some(to) = near.into_iter().find(|to| (to - y).abs() > 1.0 && !self.ahead.iter().any(|(at, _)| at == to)) else { return false };
        let scroll = |browser: &mut Self, y| {
            if let Some(open) = &mut browser.open {
                open.page.scroll_to(y);
            }
        };
        scroll(self, to);
        let picture = self.draw();
        scroll(self, y);
        self.ahead.push((to, picture));
        true
    }

    /// How long after the last time the page may change again, if more pictures have come or scripts want to run.
    fn live_after(&self) -> Option<Duration> {
        let open = self.open.as_ref().filter(|open| open.whole.is_none())?;
        let now = arrived(&open.net);
        if now == open.arrived {
            return open.page.is_waiting().then_some(LIVE);
        }
        // Together, if the rest are still on their way.
        let stats = open.net.stats();
        let all = stats.requested.load(Ordering::Relaxed) + stats.deferred.load(Ordering::Relaxed);
        Some(if now >= all { LIVE / 6 } else { LIVE })
    }

    fn live(&mut self, passed: Duration) {
        let Some(open) = &mut self.open else { return };
        let now = arrived(&open.net);
        let pictures = std::mem::replace(&mut open.arrived, now) != now;
        if open.page.tick(passed) || pictures {
            open.page.refresh();
            self.show_changes();
        }
    }

    fn run(&mut self, asks: &Receiver<Ask>) {
        let (mut touched, mut ticked) = (Instant::now(), Instant::now());
        loop {
            let ask = match asks.try_recv() {
                Ok(ask) => Ok(ask),
                Err(_) if touched.elapsed() > Duration::from_millis(100) && self.look_ahead() => continue,
                Err(_) => asks.recv_timeout(Duration::from_millis(250)),
            };
            match ask {
                Ok(ask) => {
                    if let Err(why) = self.answer(ask) {
                        say(&News::Failed { why }, &[]);
                    }
                    (touched, ticked) = (Instant::now(), Instant::now());
                }
                Err(RecvTimeoutError::Timeout) if touched.elapsed() < LIVE_FOR && self.live_after().is_some_and(|after| ticked.elapsed() >= after) => {
                    let passed = ticked.elapsed();
                    self.live(passed);
                    ticked = Instant::now();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn body(opened: kb_net::Opened, kind: &str) -> Outcome<String> {
    let mut bytes = Vec::new();
    opened.reader().take(LARGEST).read_to_end(&mut bytes).map_err(|e| explain(&e.to_string()))?;
    Ok(html::decode(&bytes, kind))
}

/// Problems with the network, for people.
fn explain(problem: &str) -> String {
    eprintln!("web: {problem}");
    let has = |some: &[&str]| some.iter().any(|part| problem.to_ascii_lowercase().contains(part));
    if has(&["dns", "resolve", "lookup", "host not found"]) {
        "The site could not be found. Check its address and your Wi-Fi.".into()
    } else if has(&["timeout", "timed out"]) {
        "The site took too long to answer.".into()
    } else if has(&["certificate", "tls", "rustls"]) {
        "The site’s certificate could not be checked, so the connection is not safe. If your clock is wrong, set it and try again.".into()
    } else if has(&["unsupported scheme"]) {
        "Kuiwi can only open web addresses.".into()
    } else {
        "The site could not be reached. Check your Wi-Fi and try again.".into()
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(data), Some(downloads)) = (args.next(), args.next()) else {
        eprintln!("usage: kuiwi-web DATA DOWNLOADS FONT...");
        std::process::exit(2);
    };
    let fonts: Vec<String> = args.collect();
    // SAFETY: there are no other threads yet.
    unsafe {
        std::env::set_var("KB_DATA", data);
        std::env::set_var("KB_FONTS", fonts.join(","));
    }
    // If memory runs out, this goes before Kuiwi does.
    let _ = std::fs::write("/proc/self/oom_score_adj", "900");

    let (sender, asks) = channel();
    // Pages can be nested deeply.
    let worker = std::thread::Builder::new().stack_size(32 << 20).spawn(move || {
        Browser { downloads: downloads.into(), open: None, kept: Vec::new(), shown: Vec::new(), ahead: Vec::new(), offer: None }.run(&asks);
    });
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match serde_json::from_str(&line) {
            Ok(ask) => {
                if sender.send(ask).is_err() {
                    break;
                }
            }
            Err(e) => eprintln!("web: {e} in {line}"),
        }
    }
    // Kuiwi has gone, or wants this to stop at once. A worker that panicked ends up here too.
    drop(worker);
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::direct;

    #[test]
    fn search_results_lead_straight_to_their_sites() {
        let link = "https://duckduckgo.com/l/?uddg=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FKiwi&rut=1";
        assert_eq!(direct(link.into()), "https://en.wikipedia.org/wiki/Kiwi");
        assert_eq!(direct("https://example.org/l/?uddg=x".into()), "https://example.org/l/?uddg=x");
    }
}
