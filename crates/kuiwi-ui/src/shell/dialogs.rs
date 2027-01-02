//! What appears over a screen: messages, questions, and the power menu with what it leads to.

use std::{path::PathBuf, time::Instant};

use anyhow::Result;

use super::{Shell, online::Later};
use crate::canvas::{Canvas, Rect};
use crate::kiwi::{self, Kiwi};
use crate::state::UsbTransfer;
use crate::{Blocked, Brand, Elsewhere, Host, Input, Key, Six, Status, Twin, widgets};

pub(super) struct Message {
    title: String,
    text: String,
    kind: Kind,
    /// Where it is, as it was last drawn. A tap beside it closes it, which never agrees to anything.
    window: Option<Rect>,
    /// Where everything to tap is.
    touch: Vec<(Rect, Answer)>,
}

enum Kind {
    /// Only to be read.
    Note,
    /// The same, with a kiwi that feels it too.
    Kiwi(Kiwi),
    Question(Question),
    /// Until there is a network. Closing it gives up.
    Waiting(Later, Instant),
    Menu(Menu),
}

#[derive(Clone, Copy)]
enum Answer {
    Close,
    Agree,
    Choose(PowerChoice),
    Newer(Newer),
}

#[derive(Clone)]
pub(super) enum Question {
    /// Whether to give the drive to a computer.
    Share,
    /// Whether to open a book.
    Read(PathBuf),
    /// Whether to go on where another device left off.
    Elsewhere(Elsewhere),
    SendKiwi,
    ReceiveKiwi,
    /// Whether someone who leaves a book has finished it.
    Finished,
    /// Whether someone may look at the books here.
    Guest,
    /// Whether to update with little charge left, and how many more taps that takes.
    LowBattery(u8),
    Restart,
    /// Whether to leave Kuiwi for the maker's own interface.
    Stock,
    /// Whether to turn on SSH.
    Ssh,
    /// The same for a cable, which takes the USB drive away.
    SshCable,
    /// Whether to turn off airplane mode, and what for.
    Online(Later),
    /// Whether to change that airplane mode is always on.
    Lock(Option<Later>),
}

impl Question {
    /// What to tap for no and for yes.
    fn buttons(&self) -> [&'static str; 2] {
        match self {
            Self::Share => ["NOT NOW", "CONNECT"],
            Self::Read(_) => ["LATER", "READ NOW"],
            Self::Elsewhere(_) => ["STAY HERE", "GO THERE"],
            Self::SendKiwi => ["CANCEL", "SEND"],
            Self::Finished => ["NO", "MARK AS READ"],
            Self::ReceiveKiwi => ["CANCEL", "REPLACE"],
            Self::Guest => ["NO", "SHOW THEM"],
            Self::LowBattery(taps) => ["CANCEL", ["1 MORE TAP", "2 MORE TAPS", "UPDATE ANYWAY"][usize::from(taps.saturating_sub(1)).min(2)]],
            Self::Restart => ["CANCEL", "RESTART"],
            Self::Stock => ["CANCEL", "GO BACK"],
            Self::Ssh | Self::SshCable => ["CANCEL", "TURN ON"],
            Self::Online(_) => ["CANCEL", "TURN OFF"],
            Self::Lock(_) => ["CLOSE", "CHANGE"],
        }
    }
}

/// What stands for the password of a Kobo's own SSH server, which Kuiwi does not know.
pub const OWN_PASSWORD: &str = "the one you chose for it";

enum Menu {
    /// What holding the power button brings up.
    Power,
    Advanced,
    /// How to reach SSH, and whether to turn it off.
    Ssh,
    /// What was found about the firewall.
    Blocked(Blocked),
    /// There is a newer Kuiwi: which, and how large it is.
    Newer(String, u64),
}

/// What to do about a newer Kuiwi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Newer {
    Get,
    Show,
    InAWeek,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerChoice {
    Restart,
    /// Give the drive to a computer.
    Connect,
    /// What `developer` lists.
    Advanced,
    /// For people who work on Kuiwi.
    Ssh,
    SshCable,
    SshOff,
    /// Only Kuiwi, and not the device.
    Reload,
    Report,
    Blocked,
    /// Back to the maker's own interface, until the next restart.
    Stock,
}

/// A line of a menu: its name, a few words about it or none, and what tapping it does, if anything.
type Row = (String, String, Option<Answer>);

fn choice(name: &str, choice: PowerChoice) -> Row {
    (name.into(), String::new(), Some(Answer::Choose(choice)))
}

fn close(name: &str) -> Row {
    (name.into(), String::new(), Some(Answer::Close))
}

fn power_rows(status: &Status, mode: UsbTransfer) -> Vec<Row> {
    let mut rows = vec![choice("Restart", PowerChoice::Restart)];
    if status.plugged && !status.ssh_cable && mode != UsbTransfer::ChargeOnly {
        let drive = mode.allows_drive() && status.can_share_drive();
        rows.push(choice(if drive { "Connect to Computer" } else { "USB Transfer Info" }, PowerChoice::Connect));
    }
    if !developer(status).is_empty() {
        rows.push(choice("Advanced", PowerChoice::Advanced));
    }
    rows.push(close("Cancel"));
    rows
}

/// What is both in the settings and behind the power button, so that it can be reached when either does not work: its name, how it is
/// now, and what it does.
pub fn developer(status: &Status) -> Vec<(&'static str, Option<bool>, PowerChoice)> {
    let mut list = Vec::new();
    if let Some(on) = status.ssh {
        list.push(("SSH over Wi-Fi", Some(on), PowerChoice::Ssh));
        if status.brand == Brand::Kindle && (!status.mtp || status.ssh_cable) {
            list.push(("SSH over the cable", Some(status.ssh_cable), PowerChoice::SshCable));
        }
    }
    if status.unkindle {
        list.push(("Reload Kuiwi", None, PowerChoice::Reload));
        list.push(("Save a problem report", None, PowerChoice::Report));
        list.push(("Check that telemetry is blocked", None, PowerChoice::Blocked));
        list.push((status.brand.to_stock(), None, PowerChoice::Stock));
    }
    list
}

/// Menus are written with capitals, and settings are not.
fn in_capitals(name: &str) -> String {
    let word = |word: &str| match word {
        "a" | "into" | "over" | "the" | "to" => word.to_string(),
        _ => word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect(),
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

fn advanced_rows(status: &Status) -> Vec<Row> {
    let row = |(name, on, what): (&str, Option<bool>, PowerChoice)| choice(&format!("{}{}", in_capitals(name), if on == Some(true) { ": On" } else { "" }), what);
    developer(status).into_iter().map(row).chain([close("Cancel")]).collect()
}

fn ssh_rows((address, password): (String, String)) -> Vec<Row> {
    // A Kobo's own server is always there, so Wi-Fi may turn off with it.
    let until = if password == OWN_PASSWORD { "" } else { "Until then, Wi-Fi stays on." };
    vec![
        (format!("ssh root@{address}"), String::new(), None),
        (format!("Password: {password}"), String::new(), None),
        ("Turn Off".into(), until.into(), Some(Answer::Choose(PowerChoice::SshOff))),
        close("Close"),
    ]
}

fn newer_rows(size: u64) -> Vec<Row> {
    let row = |name: &str, about: String, answer| (name.to_string(), about, Some(Answer::Newer(answer)));
    vec![
        row("Update Now", format!("{} MB, and then Kuiwi starts again.", size.div_ceil(1_000_000)), Newer::Get),
        row("What’s New", String::new(), Newer::Show),
        close("Remind Me Tomorrow"),
        row("Remind Me in a Week", String::new(), Newer::InAWeek),
        row("Skip This Version", String::new(), Newer::Never),
    ]
}

/// What to say about each thing that was looked at. One that is not as it should be says what to do.
fn blocked_rows(found: &Blocked, maker: &str, ssh: bool) -> Vec<Row> {
    const AGAIN: &str = "Restart, and look here again.";
    const NO_OTHER: &str = "There is no other way around the block.";
    let row = |name: &str, about: String| (name.to_string(), about, None);
    let size = widgets::file_size(found.sent);
    let offline = format!("{maker}’s software is offline");
    let mut rows = vec![
        match (&found.running, found.offline, found.stopped) {
            (Some(running), ..) if running.is_empty() => row(&format!("{maker}’s software is not running"), "So it cannot send anything.".into()),
            (Some(running), ..) => row(&format!("{maker}’s software is running"), format!("{}. {AGAIN}", running.join(", "))),
            (None, false, _) => row(&format!("{maker}’s software is not blocked"), AGAIN.into()),
            (None, true, 0) => row(&offline, "No tries since the last start.".into()),
            (None, true, count) if found.lookups > 0 => row(&offline, format!("{count} tries stopped, {} of them address lookups.", found.lookups)),
            (None, true, count) => row(&offline, format!("{count} tries stopped.")),
        },
        row("Kuiwi can go online", format!("{size} sent since {}.", if found.running.is_some() { "Wi-Fi last came on" } else { "the last start" })),
        match (found.closed, ssh) {
            (false, _) => row("Others may be able to connect", AGAIN.into()),
            (true, true) => row("Computers nearby can connect", "SSH is on.".into()),
            (true, false) => row("Nobody can connect from outside", "Except while it is receiving books.".into()),
        },
    ];
    if !found.programs.is_empty() {
        let some = found.programs.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        let more = found.programs.len().saturating_sub(4);
        let names = if more > 0 { format!("{some} and {more} more.") } else { format!("{some}.") };
        rows.push(row(&format!("{} of {maker}’s programs are stopped", found.programs.len()), names));
    }
    rows.push(match found.six {
        Six::Off => row("IPv6 is off", NO_OTHER.into()),
        Six::Blocked => row("IPv6 is blocked too", NO_OTHER.into()),
        Six::Open => row("IPv6 is not blocked", AGAIN.into()),
    });
    rows.push(close("Close"));
    rows
}

impl<H: Host> Shell<H> {
    fn show(&mut self, title: &str, text: String, kind: Kind) {
        self.message = Some(Message { title: title.into(), text, kind, window: None, touch: Vec::new() });
    }

    pub(super) fn say_heat(&mut self, text: String) {
        self.show("The battery is very warm", text, Kind::Kiwi(kiwi::HOT));
    }

    pub(super) fn say_dizzy(&mut self, title: &str, text: String) {
        self.show(title, text, Kind::Kiwi(kiwi::DIZZY));
    }

    /// Offers a newer Kuiwi.
    pub(super) fn offer_newer(&mut self, version: &str, size: u64) {
        self.show_menu(&format!("Kuiwi {version} is here"), Menu::Newer(version.into(), size));
    }

    pub(super) fn say(&mut self, title: &str, text: String) {
        self.show(title, text, Kind::Note);
    }

    pub(super) fn ask(&mut self, title: &str, text: String, question: Question) {
        self.show(title, text, Kind::Question(question));
    }

    /// Updating with less is allowed, but not by accident.
    pub(super) fn ask_to_charge(&mut self, taps: u8) {
        let now = self.host.status().battery;
        self.ask("Charge your battery to above 50%", format!("It is at {now}% now."), Question::LowBattery(taps));
    }

    fn show_menu(&mut self, title: &str, menu: Menu) {
        self.show(title, String::new(), Kind::Menu(menu));
    }

    /// What holding the power button brings up.
    pub fn show_power_menu(&mut self) {
        self.show_menu("Power", Menu::Power);
    }

    pub fn has_power_menu(&self) -> bool {
        self.message.as_ref().is_some_and(|message| matches!(message.kind, Kind::Menu(_)))
    }

    /// Asks whether to give the drive to a computer. If so, `leaving` turns true.
    pub fn offer_to_share(&mut self) -> bool {
        if !self.settings().usb_transfer.allows_drive() || !self.host.status().can_share_drive() {
            return false;
        }
        self.ask("Connect to a computer?", "Kuiwi closes until you eject the drive.".into(), Question::Share);
        true
    }

    /// Takes the question back, as when the cable has gone.
    pub fn stop_offering(&mut self) -> bool {
        self.message.take_if(|message| matches!(message.kind, Kind::Question(Question::Share))).is_some()
    }

    /// Asks whether to let someone in who wants to look at the books here, also over a book. Takes that back when they have gone.
    /// Returns whether the screen should be drawn again.
    pub(super) fn follow_guests(&mut self) -> bool {
        let asks = match self.host.guest() {
            Some(Twin::Compare { name, sentence, .. }) => Some((name, sentence)),
            _ => None,
        };
        let is_asked = self.message.as_ref().is_some_and(|message| matches!(message.kind, Kind::Question(Question::Guest)));
        match asks {
            None if is_asked => {
                self.message = None;
                true
            }
            Some((name, sentence)) if !is_asked && self.message.is_none() && !self.guest_answered => {
                self.guest_answered = true;
                self.ask(&format!("Show your books to a {name}?"), format!("Whoever has it can look at them, and copy them. It should say: “{sentence}”."), Question::Guest);
                true
            }
            None => {
                self.guest_answered = false;
                false
            }
            Some(_) => false,
        }
    }

    /// Nobody may look at the books here any more.
    pub fn stop_guests(&mut self) {
        if self.host.guest().is_some() {
            self.host.let_browse(&self.settings().clone(), false);
            self.message.take_if(|message| matches!(message.kind, Kind::Question(Question::Guest)));
        }
    }

    /// Input while a message is up. Returns whether the screen should be drawn again.
    pub(super) fn message_input(&mut self, c: &Canvas, input: Input) -> Result<bool> {
        let s = c.scale();
        let answer = match input {
            Input::Tap { x, y } => self.message.as_ref().and_then(|message| {
                let beside = message.window.is_some_and(|window| !window.contains(x / s, y / s));
                widgets::hit(&message.touch, x / s, y / s).or(beside.then_some(Answer::Close))
            }),
            Input::Forward | Input::Back | Input::Power | Input::Key(Key::Enter) => Some(Answer::Close),
            _ => None,
        };
        let Some(answer) = answer else { return Ok(false) };
        let message = self.message.take();
        match (answer, message.map(|message| message.kind)) {
            (Answer::Agree, Some(Kind::Question(question))) => self.agree(question)?,
            (_, Some(Kind::Question(Question::ReceiveKiwi))) => self.host.discard_kiwi(),
            (_, Some(Kind::Question(Question::Guest))) => self.host.answer_guest(false),
            (_, Some(Kind::Question(Question::Finished))) => self.leave_book()?,
            (Answer::Choose(choice), _) => self.choose(choice),
            (Answer::Newer(answer), Some(Kind::Menu(Menu::Newer(version, _)))) => self.answer_newer(answer, version),
            (_, Some(Kind::Question(Question::Online(then) | Question::Lock(Some(then))) | Kind::Waiting(then, _))) => self.stay_offline(then),
            _ => {}
        }
        Ok(true)
    }

    pub(super) fn waiting_since(&self) -> Option<Instant> {
        match self.message.as_ref()?.kind {
            Kind::Waiting(_, since) => Some(since),
            _ => None,
        }
    }

    pub(super) fn stop_waiting(&mut self) -> Option<Later> {
        match self.message.take_if(|message| matches!(message.kind, Kind::Waiting(..)))?.kind {
            Kind::Waiting(then, _) => Some(then),
            _ => None,
        }
    }

    fn agree(&mut self, question: Question) -> Result<()> {
        match question {
            Question::Share => self.choose(PowerChoice::Connect),
            Question::SendKiwi => self.online(Later::Settings(crate::settings::Wish::SendKiwi)),
            Question::ReceiveKiwi => match self.host.accept_kiwi() {
                Ok(burrow) => {
                    self.change(|_, settings| settings.burrow = burrow);
                    if !self.autosave() && !self.unsaved {
                        self.say("Kiwi has moved in", "Your reading lists have been combined.".into());
                    }
                }
                Err(e) => self.say("Kiwi could not move in", format!("{e:#}.")),
            },
            Question::Read(path) => self.read_from_web(&path)?,
            Question::Finished => {
                if let Some((_, reader)) = &mut self.reader {
                    reader.finish();
                }
                self.leave_book()?;
            }
            Question::Elsewhere(there) => {
                if let Some((_, reader)) = &mut self.reader {
                    reader.go_elsewhere(&there)?;
                }
            }
            Question::Online(then) => {
                self.host.set_airplane(false);
                self.show("Connecting to Wi-Fi…", String::new(), Kind::Waiting(then, Instant::now()));
            }
            Question::Lock(then) => {
                self.show_lock();
                then.into_iter().for_each(|then| self.stay_offline(then));
            }
            Question::Guest => self.host.answer_guest(true),
            Question::LowBattery(taps @ 2..) => self.ask_to_charge(taps - 1),
            Question::LowBattery(_) => self.online_anyway(Later::Settings(crate::settings::Wish::GetUpdate)),
            Question::Restart => self.power = Some(PowerChoice::Restart),
            Question::Stock => self.power = Some(PowerChoice::Stock),
            Question::Ssh => match self.host.start_ssh() {
                Ok(()) => self.show_menu("SSH is on", Menu::Ssh),
                Err(e) => self.say("SSH did not start", format!("{e:#}")),
            },
            Question::SshCable => match self.host.start_ssh().and_then(|()| self.host.start_ssh_cable()) {
                Ok(()) => {
                    let login = self.cable_login();
                    self.say("Turning on SSH", format!("Wait ten seconds, then plug in the cable. {login} Give the computer the address 192.168.15.1."));
                }
                Err(e) => self.say("SSH did not start", format!("{e:#}")),
            },
        }
        Ok(())
    }

    fn cable_login(&self) -> String {
        let password = self.host.ssh_login().map(|(_, password)| password).unwrap_or_default();
        format!("Address: root@192.168.15.244. Password: {password}.")
    }

    /// The same from the settings, where a tap alone should not close everything.
    pub(super) fn choose_in_settings(&mut self, choice: PowerChoice) {
        match choice {
            PowerChoice::Restart if !self.host.status().plugged => self.ask("Restart?", "Kuiwi opens again by itself.".into(), Question::Restart),
            PowerChoice::Stock => self.ask(&format!("{}?", self.host.status().brand.to_stock()), "This closes Kuiwi without uninstalling it.".into(), Question::Stock),
            _ => self.choose(choice),
        }
    }

    pub(super) fn ask_about_ssh(&mut self) {
        let text = "Anyone with the password can change everything on this device. Only use it on a network you trust. Wi-Fi stays on until you turn SSH off, so airplane mode does not turn on by itself.";
        self.ask("Turn on SSH?", text.into(), Question::Ssh);
    }

    fn choose(&mut self, choice: PowerChoice) {
        let status = self.host.status();
        match choice {
            PowerChoice::Restart if status.plugged => {
                self.ask("Unplug the cable first", "Kuiwi may not start while it is in.".into(), Question::Restart);
            }
            // As when someone agrees to it once the cable goes in.
            PowerChoice::Connect if status.ssh_cable => self.say("USB networking is on", "The cable is being used for SSH.".into()),
            PowerChoice::Connect if self.settings().usb_transfer == UsbTransfer::ChargeOnly => {
                self.say("Charge only", "USB file transfers are off in Settings > Developer.".into());
            }
            PowerChoice::Connect if status.mtp || self.settings().usb_transfer == UsbTransfer::Mtp => self.say(
                "USB file transfer",
                "Kuiwi cannot transfer over MTP yet. For Wi-Fi transfers, choose Settings > Add books > Calibre > Connect as device.".into(),
            ),
            PowerChoice::Connect if !status.can_share_drive() => self.say(
                "USB file transfer",
                "No USB drive is available. For Wi-Fi transfers, choose Settings > Add books > Calibre > Connect as device.".into(),
            ),
            PowerChoice::Connect => self.leaving = true,
            PowerChoice::Advanced => self.show_menu("Advanced", Menu::Advanced),
            PowerChoice::Ssh if status.ssh == Some(true) => self.show_menu("SSH is on", Menu::Ssh),
            PowerChoice::Ssh => self.online(Later::Ssh),
            PowerChoice::SshCable if status.ssh_cable => {
                let login = self.cable_login();
                self.say("SSH over the cable is on", format!("{login} Restart to get the USB drive back."));
            }
            PowerChoice::SshCable if status.plugged => self.say("Unplug the cable first", "Then choose this again.".into()),
            PowerChoice::SshCable => {
                self.ask("Turn on SSH over the cable?", "The USB drive will not work until you restart.".into(), Question::SshCable);
            }
            PowerChoice::SshOff => {
                self.host.stop_ssh();
                self.say("SSH is off", String::new());
            }
            PowerChoice::Reload => self.restarting = true,
            PowerChoice::Report => match self.host.save_report() {
                Ok(name) => {
                    let text = format!("It is {name} on the drive. Read it before you share it: it says which model you have and when you used it. Report problems at github.com/acestronautical/kuiwi.");
                    self.say("The report is saved", text);
                }
                Err(e) => self.say("The report could not be saved", format!("{e:#}")),
            },
            PowerChoice::Blocked => {
                let found = self.host.blocked();
                self.show_menu("What is blocked", Menu::Blocked(found));
            }
            PowerChoice::Restart | PowerChoice::Stock => self.power = Some(choice),
        }
    }

    pub(super) fn draw_message(&mut self, c: &mut Canvas, status: &Status) {
        let usb = self.settings().usb_transfer;
        let Some(message) = &mut self.message else { return };
        let menu = match &message.kind {
            Kind::Menu(menu) => menu,
            kind => {
                let buttons = match kind {
                    Kind::Question(question) => &question.buttons()[..],
                    Kind::Waiting(..) => &["CANCEL"],
                    _ => &["OK"],
                };
                let room = if matches!(kind, Kind::Kiwi(_)) { 430.0 } else { 0.0 };
                let (r, places) = widgets::dialog_below(c, room, &message.title, &message.text, buttons);
                if let Kind::Kiwi(kiwi) = kind {
                    kiwi.draw(c, r.x + r.w / 2.0, r.y + 440.0, kiwi.wide(405.0));
                }
                message.window = Some(r);
                message.touch = places.into_iter().zip([Answer::Close, Answer::Agree]).collect();
                return;
            }
        };
        let rows = match menu {
            Menu::Power => power_rows(status, usb),
            Menu::Advanced => advanced_rows(status),
            Menu::Ssh => ssh_rows(self.host.ssh_login().unwrap_or_default()),
            Menu::Newer(_, size) => newer_rows(*size),
            Menu::Blocked(found) => blocked_rows(found, status.brand.maker(), status.ssh == Some(true)),
        };
        let words: Vec<(&str, &str)> = rows.iter().map(|(name, about, _)| (name.as_str(), about.as_str())).collect();
        let (window, places) = widgets::choices(c, &message.title, &words);
        message.window = Some(window);
        message.touch = places.into_iter().zip(&rows).filter_map(|(place, (.., answer))| Some((place, (*answer)?))).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mtp_offers_information_instead_of_a_drive_or_a_network_switch() {
        let mut status = Status { brand: Brand::Kindle, plugged: true, unkindle: true, mass_storage: true, ssh: Some(false), ..Status::default() };
        let cable = |s: &Status| developer(s).iter().any(|row| row.2 == PowerChoice::SshCable);
        assert!(power_rows(&status, UsbTransfer::Automatic).iter().any(|row| row.0 == "Connect to Computer") && cable(&status));
        assert!(!power_rows(&status, UsbTransfer::ChargeOnly).iter().any(|row| matches!(row.2, Some(Answer::Choose(PowerChoice::Connect)))));
        assert!(power_rows(&status, UsbTransfer::Mtp).iter().any(|row| row.0 == "USB Transfer Info"));
        status.mtp = true;
        let rows = power_rows(&status, UsbTransfer::MassStorage);
        assert!(rows.iter().any(|row| row.0 == "USB Transfer Info"));
        assert!(!rows.iter().any(|row| row.0 == "Connect to Computer") && !cable(&status));
        status.ssh_cable = true;
        assert!(cable(&status));
        assert!(!power_rows(&status, UsbTransfer::Automatic).iter().any(|row| matches!(row.2, Some(Answer::Choose(PowerChoice::Connect)))));
    }

    #[test]
    fn what_is_not_blocked_says_so() {
        let names = |found: &Blocked, ssh: bool| blocked_rows(found, "Amazon", ssh).into_iter().map(|(name, ..)| name).collect::<Vec<_>>().join("; ");
        let good = Blocked { offline: true, closed: true, ..Blocked::default() };
        assert!(!names(&good, false).contains("not blocked"));
        assert!(names(&good, true).contains("Computers nearby can connect"));
        let bad = names(&Blocked { six: Six::Open, ..Blocked::default() }, true);
        assert!(bad.contains("Amazon’s software is not blocked") && bad.contains("IPv6 is not blocked") && bad.contains("Others may"), "{bad}");
        assert_eq!(in_capitals("Check that telemetry is blocked"), "Check That Telemetry Is Blocked");
        assert_eq!(in_capitals("SSH over the cable"), "SSH over the Cable");
        let quiet = Blocked { running: Some(Vec::new()), closed: true, ..Blocked::default() };
        assert!(names(&quiet, false).contains("software is not running"));
        assert!(names(&Blocked { running: Some(vec!["nickel".into()]), ..quiet }, false).contains("software is running"));
    }
}
