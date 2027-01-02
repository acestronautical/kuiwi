//! The choices and current values on each settings page.

use super::{Action, Page, Row, SettingsScreen, Value, AIRPLANE, FLASHES, SLEEP, airplane_after, flashes, gigabytes, minutes};
use crate::device::{Extra, ExtraKind, Fetch, Offered};
use crate::help::TOPICS;
use crate::state::{Settings, UsbTransfer, ZONES};
use crate::{Clock, Past, PowerChoice, Refresh, Status, Syncing, developer, icons};

fn missing(row: Row) -> Row {
    Row { value: Value::Missing, detail: "Not in this demo".into(), ..row }
}

impl SettingsScreen {
    pub(super) fn rows(&mut self, settings: &Settings, status: &Status) -> Vec<Row> {
        match self.page() {
            Page::Main => {
                let mut rows = vec![
                    Row { name: self.wireless_title(Page::Wireless).unwrap_or_else(|| Page::Wireless.name().into()), ..Row::page(icons::wireless, Page::Wireless) },
                    Row::page(icons::open_book, Page::Reading),
                    Row::page(icons::sun, Page::Screen),
                    Row::page(icons::download, Page::Books),
                    Row::page(icons::sync, Page::Syncs),
                    Row::page(icons::device, Page::Device),
                ];
                if settings.kiwi {
                    rows.push(Row::page(icons::egg, Page::Kiwi));
                }
                let web = Row { icon: Some(icons::globe), ..Row::more("Web browser", "", "", Action::Web) };
                if status.has_web {
                    rows.push(web);
                } else if status.demo {
                    rows.push(missing(web));
                }
                rows.extend([Row::page(icons::question, Page::Help), Row::page(icons::info, Page::About)]);
                rows
            }
            Page::Books => {
                let row = |icon: icons::Icon, name, action| Row { icon: Some(icon), ..Row::more(name, "", "", action) };
                let online = |row: Row| if status.demo { missing(row) } else { row };
                vec![
                    row(icons::send, "Send from phone", Action::Open(Page::Receive)),
                    row(icons::shelf, "Calibre", Action::Open(Page::Calibre)),
                    online(row(icons::open_book, "Project Gutenberg", Action::Gutenberg)),
                    online(row(icons::cloud, "Cloud drive", Action::Open(Page::Cloud))),
                    online(row(icons::globe, "Book server", Action::Open(Page::Server))),
                    online(row(icons::library, "Browse another Kuiwi", Action::Open(Page::Browse))),
                ]
            }
            Page::Syncs => {
                let row = |icon: icons::Icon, name, about, action| Row { icon: Some(icon), ..Row::more(name, about, "", action) };
                let rows = [
                    row(icons::send, "Sync two readers", "Copies books between your own, and more if you like", Action::Open(Page::Shares)),
                    row(icons::sync, "Sync your place", "With an account, wherever you are", Action::Open(Page::Sync)),
                ];
                rows.into_iter().map(|row| if status.demo { missing(row) } else { row }).collect()
            }
            Page::Find => Vec::new(),
            Page::Found => self.found_rows(settings, status),
            Page::Kiwi => {
                let show = Row::switch("Show Kiwi", "", settings.kiwi, Action::Kiwi);
                if !settings.kiwi {
                    return vec![show];
                }
                let mut rows = vec![Row::more("Visit Kiwi", "", "", Action::Open(Page::Burrow))];
                let backup = Row::more(Page::Backup.name(), "", "", Action::Open(Page::Backup));
                if status.demo {
                    rows.push(missing(backup));
                } else {
                    rows.push(backup);
                    match &self.syncing {
                        Syncing::Transferring => rows.push(Row::more("Transferring Kiwi…", "", "", Action::Nothing)),
                        Syncing::On { .. } => rows.extend([
                            Row::more("Send Kiwi", "Replace the copy on your sync account", "", Action::SendKiwi),
                            Row::more("Receive Kiwi", "Check the copy before bringing it here", "", Action::ReceiveKiwi),
                        ]),
                        Syncing::Off { .. } | Syncing::Busy => rows.push(Row::more("Move to another reader", "Sign in to sync first, on both", "", Action::Open(Page::Sync))),
                    }
                }
                rows.push(show);
                rows
            }
            Page::Calibre => {
                let device = Row::more("Connect as device", "", "", Action::Open(Page::FromCalibre));
                let library = Row::more("Browse your library", "", "", Action::Library);
                if status.demo {
                    return vec![device, missing(library)];
                }
                let typed = &settings.own_calibre.address;
                let address = Row::more("Address of your library", "", if typed.is_empty() { "Automatic" } else { typed }, Action::LibraryAddress);
                vec![device, library, address]
            }
            Page::Cloud => {
                let drive = &settings.cloud.drive;
                if !drive.is_known() {
                    return vec![Row::more("Connect your cloud drive", "Nextcloud, a NAS and others that have WebDAV", "", Action::CloudAddress)];
                }
                vec![
                    Row::more(&format!("Browse {}", drive.title()), "", "", Action::Cloud),
                    Row::more("Address", "", &drive.address, Action::CloudAddress),
                    Row::more("Disconnect", "Your books stay where they are", "", Action::LeaveCloud),
                ]
            }
            Page::Server => {
                let server = &settings.server;
                if !server.at.is_known() {
                    return vec![Row::more("Connect your book server", "Calibre-Web, Kavita, Komga and others with OPDS", "", Action::ServerAddress)];
                }
                vec![
                    Row::more(&format!("Browse {}", server.title()), "", "", Action::Server),
                    Row::more("Address", "", &server.at.address, Action::ServerAddress),
                    Row::more("Disconnect", "Your books stay where they are", "", Action::LeaveServer),
                ]
            }
            Page::Sync => match &self.syncing {
                Syncing::Transferring => vec![Row::more("Transferring Kiwi…", "", "", Action::Nothing)],
                Syncing::Busy => vec![Row { value: Value::Fact("Signing in…".into()), ..Row::more("Account", "", "", Action::Nothing) }],
                Syncing::On { name, .. } => vec![
                    Row { value: Value::Fact(name.clone()), ..Row::more("Signed in as", "", "", Action::Nothing) },
                    Row::more("Sign out", "Your places stay on this device", "", Action::SyncSignOut),
                ],
                Syncing::Off { server, .. } => vec![
                    Row::more("Create an account", "A name and a password are enough", "", Action::SyncSignIn(true)),
                    Row::more("Sign in", "Accounts from KOReader work too", "", Action::SyncSignIn(false)),
                    Row::more("Server", "", server.split("://").last().unwrap_or_default(), Action::TypeServer),
                ],
            },
            Page::SyncName | Page::SyncPassword | Page::SyncServer | Page::TwinSearch => Vec::new(),
            Page::Shares => Self::share_rows(settings),
            Page::Browse => vec![
                Row::more("Look at another reader", "It has to be open to others, or looking too", "", Action::StartTwin(false)),
                Row::switch("Let others browse this one", "While you read on", status.shared, Action::LetBrowse),
            ],
            Page::Twin => self.twin_rows(),
            Page::Past if self.past.is_empty() => Vec::new(),
            Page::Burrow => Vec::new(),
            Page::Backup => {
                let mut rows = vec![Row::more("Save a backup", "The kiwi, its things and your reading list", "", Action::KeepKiwi)];
                if let Some(kept) = &self.kept {
                    let books = if kept.books == 1 { "1 book".into() } else { format!("{} books", kept.books) };
                    rows.push(Row { detail: format!("Saved {}, after {books}", kept.day).into(), ..Row::more("Bring it here", "", "", Action::AskKiwi) });
                }
                rows
            }
            Page::Lab => [
                (Refresh::Quick, "Quick", "Black and white only, for things that move"),
                (Refresh::Quiet, "Quiet", "Every gray, for menus"),
                (Refresh::Page, "Page", "Takes traces away, for turning pages"),
                (Refresh::Flash, "Flash", "Leaves nothing behind"),
            ]
            .map(|(way, name, detail)| Row { detail: detail.into(), ..Row::choice(name, self.lab.way == way, Action::LabWay(way)) })
            .into(),
            Page::Past => {
                let past = |(n, past): (usize, &Past)| Row {
                    icon: None,
                    name: past.title.clone(),
                    look: "".into(),
                    detail: if past.author.is_empty() { past.when.clone() } else { format!("{}  |  {}", past.when, past.author) }.into(),
                    value: Value::Bin(Action::AskPast(n)),
                    action: Action::Nothing,
                };
                let export = Row::more("Take it with you", "As a file for StoryGraph, BookWyrm, Hardcover and others", "", Action::ExportPast);
                std::iter::once(export).chain(self.past.iter().enumerate().map(past)).collect()
            }
            Page::FromCalibre | Page::Receive => Vec::new(),
            Page::Device => {
                let mut rows = vec![
                    Row::more("Date and time", "", &status.time, Action::Open(Page::Time)),
                    Row::more("Storage", "", "", Action::Open(Page::Storage)),
                    Row::more("Sleep timer", "", &minutes(settings.sleep_after), Action::Open(Page::Sleep)),
                    Row::switch("Let Kuiwi check for updates", "Once a day on Wi-Fi. It asks before installing", settings.updates.check, Action::CheckUpdates),
                ];
                if !settings.kiwi {
                    // Out of the way, but not out of reach.
                    rows.push(Row::more(Page::Kiwi.name(), "", "", Action::Open(Page::Kiwi)));
                }
                if !developer(status).is_empty() {
                    rows.push(Row::more(Page::Developer.name(), "", "", Action::Open(Page::Developer)));
                }
                rows.push(Row::more("Restart", "", "", Action::Power(PowerChoice::Restart)));
                rows
            }
            Page::Time => {
                let zone = ZONES.iter().find(|(_, zone)| Some(*zone) == settings.zone.as_deref()).map_or("Default", |(city, _)| city);
                vec![
                    Row::switch("Set automatically over Wi-Fi", "", settings.auto_time, Action::AutoTime),
                    Row::more("Time zone", "", zone, Action::Open(Page::Zone)),
                    Row::switch("24-hour clock", "", settings.whole_day_clock, Action::WholeDay),
                ]
            }
            Page::Zone => {
                let row = |(index, (city, zone)): (usize, &(&str, &str))| Row::choice(city, settings.zone.as_deref() == Some(zone), Action::Zone(Some(index)));
                std::iter::once(Row::choice("Default", settings.zone.is_none(), Action::Zone(None))).chain(ZONES.iter().enumerate().map(row)).collect()
            }
            Page::Developer => {
                let row = |(name, on, choice): (&str, Option<bool>, PowerChoice)| {
                    let now = on.map_or("", |on| if on { "On" } else { "Off" });
                    Row::more(name, "", now, Action::Power(choice))
                };
                let lab = Row::more(Page::Lab.name(), "", "", Action::Open(Page::Lab));
                let usb = Row::more(Page::UsbTransfer.name(), "", settings.usb_transfer.name(), Action::Open(Page::UsbTransfer));
                developer(status).into_iter().map(row).chain([usb, lab]).collect()
            }
            Page::UsbTransfer => {
                let choice = |mode: UsbTransfer, detail: &'static str, available: bool| {
                    let mut row = Row::choice(mode.name(), settings.usb_transfer == mode, Action::UsbTransfer(mode));
                    row.detail = detail.into();
                    if !available {
                        row.value = Value::Missing;
                        row.action = Action::Nothing;
                    }
                    row
                };
                let drive = status.can_share_drive();
                let automatic = if status.ssh_cable {
                    "USB is in use by SSH."
                } else if status.mtp {
                    "MTP detected. Use Calibre over Wi-Fi."
                } else if drive {
                    "USB drive: ask before sharing."
                } else {
                    "No USB drive. Use Calibre over Wi-Fi."
                };
                vec![
                    choice(UsbTransfer::Automatic, automatic, true),
                    choice(UsbTransfer::MassStorage, if drive { "Eject the drive to resume reading." } else { "Drive unavailable on this setup." }, drive),
                    choice(UsbTransfer::Mtp, "Unavailable: no verified reader yet.", false),
                    choice(UsbTransfer::ChargeOnly, "Never offer USB file transfers.", true),
                ]
            }
            Page::Storage => {
                let fact = |name: &str, value: String| Row { icon: None, name: name.into(), look: "".into(), detail: "".into(), value: Value::Fact(value), action: Action::Nothing };
                match status.storage {
                    Some((free, all)) => vec![fact("Free", gigabytes(free)), fact("Used", gigabytes(all.saturating_sub(free))), fact("Total", gigabytes(all))],
                    None => vec![fact("Free", "Unknown".into())],
                }
            }
            Page::Night => {
                let time = |minutes: u32| Clock { hour: minutes / 60, minute: minutes % 60, ..Clock::default() }.time(settings.whole_day_clock);
                let steps = |name: &str, at: u32, action: fn(bool) -> Action| Row {
                    icon: None,
                    name: name.into(),
                    look: "".into(),
                    detail: "".into(),
                    value: Value::Steps(time(at), action(false), action(true)),
                    action: action(true),
                };
                let mut rows = vec![Row::switch("Warm the screen at night", "", settings.night.on, Action::Night)];
                if settings.night.on {
                    rows.push(steps("From", settings.night.from, Action::NightFrom));
                    rows.push(steps("Until", settings.night.to, Action::NightTo));
                }
                rows
            }
            Page::AirplaneAfter => AIRPLANE.iter().map(|n| Row::choice(&airplane_after(*n), *n == settings.airplane_after, Action::AirplaneAfter(*n))).collect(),
            Page::Sleep => SLEEP.iter().map(|n| Row::choice(&minutes(*n), *n == settings.sleep_after, Action::Sleep(*n))).collect(),
            Page::Screen => {
                let mut rows = vec![
                    Row::switch(
                        "Show book cover while asleep",
                        "",
                        settings.cover_when_asleep,
                        Action::CoverWhenAsleep,
                    ),
                    Row::more(
                        "Appearance",
                        "",
                        if settings.dark { "Dark mode" } else { "Light mode" },
                        Action::Open(Page::Appearance),
                    ),
                ];
                if let Some(flipped) = status.flipped {
                    let locked = settings.rotation_lock.is_some();
                    rows.push(Row::switch("Rotation lock", "", locked, Action::RotationLock((!locked).then_some(flipped))));
                }
                if status.lights.brightness.is_some() {
                    let warm = status.lights.warmth.is_some();
                    rows.push(Row::more(
                        if warm { "Brightness and warmth" } else { "Brightness" },
                        "",
                        "",
                        Action::Quick,
                    ));
                    if let Some(auto) = status.lights.auto {
                        rows.push(Row::switch("Auto brightness", "", auto, Action::AutoBrightness));
                    }
                    if warm {
                        let now = if settings.night.on { "On" } else { "Off" };
                        rows.push(Row::more("Warmth schedule", "", now, Action::Open(Page::Night)));
                    }
                }
                rows
            }
            Page::Appearance => vec![
                Row::choice("Light mode", !settings.dark, Action::Dark(false)),
                Row::choice("Dark mode", settings.dark, Action::Dark(true)),
            ],
            Page::Reading => {
                let mut rows =
                    vec![Row::more("Page refresh", "", &flashes(settings.flash_every), Action::Open(Page::Flashes))];
                if status.buttons {
                    let now = if settings.upper_goes_back { "Top goes back" } else { "Top goes forward" };
                    rows.push(Row::more("Page-turn buttons", "", now, Action::Open(Page::Buttons)));
                }
                rows.push(Row::switch("Show time left in chapter", "", settings.times(), Action::ReadingSpeed));
                rows.push(Row::switch("Highlights and bookmarks", "", settings.marks(), Action::Marks));
                rows.push(Row::switch("More font sizes", "", settings.fine_sizes, Action::FineSizes));
                rows.push(Row::more("Fonts and dictionaries", "", "", Action::Open(Page::Extras)));
                rows.push(Row::more(Page::Past.name(), "", "", Action::Open(Page::Past)));
                rows
            }
            Page::Flashes => FLASHES.iter().map(|n| Row::choice(&flashes(*n), *n == settings.flash_every, Action::Flashes(*n))).collect(),
            Page::Extras => {
                let count = |kind: ExtraKind| self.extras.iter().filter(|extra| extra.kind == kind).count().to_string();
                let row = |kind: ExtraKind| Row::more(Page::Extra(kind).name(), "", &count(kind), Action::Open(Page::Extra(kind)));
                vec![row(ExtraKind::Font), row(ExtraKind::Dictionary)]
            }
            Page::Extra(kind) => {
                // Those someone added come first.
                let mut some: Vec<(usize, &Extra)> = self.extras.iter().enumerate().filter(|(_, extra)| extra.kind == kind).collect();
                some.sort_by_key(|(_, extra)| !extra.added);
                let row = |(index, extra): (usize, &Extra)| {
                    let value = if extra.kept { Value::Fact("Always here".into()) } else { Value::Bin(Action::Ask(index)) };
                    Row { icon: None, name: extra.name.clone(), look: "".into(), detail: "".into(), value, action: Action::Keep }
                };
                let mut rows: Vec<Row> = some.into_iter().map(row).collect();
                let more = Row::more("Download more", "", "", Action::Open(Page::Offered(kind)));
                if self.offered.iter().any(|offered| offered.kind == kind) {
                    rows.insert(0, more);
                } else if status.demo {
                    rows.insert(0, Row { value: Value::Missing, ..more });
                }
                rows
            }
            page @ (Page::Offered(kind) | Page::OfferedIn(kind, _)) => {
                let groups = self.groups(kind);
                let group = if let Page::OfferedIn(_, n) = page { groups.get(n).copied().unwrap_or_default() } else { "" };
                let row = |(index, offered): (usize, &Offered)| {
                    let (value, action) = match offered.state {
                        Fetch::Ready if offered.size == 0 => (Value::Get(offered.about.clone()), Action::Fetch(index)),
                        Fetch::Ready => {
                            let size = format!("{:.1} MB", offered.size as f64 / 1e6);
                            let about = if offered.about.is_empty() { size } else { format!("{}, {size}", offered.about) };
                            (Value::Get(about), Action::Fetch(index))
                        }
                        Fetch::Waiting => (Value::Fact("Waiting".into()), Action::Nothing),
                        Fetch::Getting(percent) => (Value::Fact(format!("{percent}%")), Action::Nothing),
                        Fetch::Here => (Value::Fact("Added".into()), Action::Nothing),
                        Fetch::Failed => (Value::Get("Try again".into()), Action::Fetch(index)),
                    };
                    Row { icon: None, name: offered.title.clone(), look: offered.look.clone(), detail: "".into(), value, action }
                };
                let here = self.offered.iter().enumerate().filter(|(_, offered)| offered.kind == kind && offered.group == group);
                let mut rows: Vec<Row> = here.map(row).collect();
                if page == Page::Offered(kind) {
                    let count = |group: &str| self.offered.iter().filter(|offered| offered.kind == kind && offered.group == group).count().to_string();
                    let lists: Vec<Row> = groups.iter().enumerate().map(|(n, group)| Row::more(group, "", &count(group), Action::Open(Page::OfferedIn(kind, n)))).collect();
                    // Before the fonts that are suggested, as nobody would look for them at the end.
                    rows.splice(0..0, lists);
                }
                rows
            }
            // Kiwi is a surprise until someone has finished a book.
            Page::Help => TOPICS.iter().enumerate().filter(|(_, (name, _))| *name != Page::Kiwi.name() || settings.kiwi && self.tally.finished > 0).map(|(n, (name, _))| Row::more(name, "", "", Action::Open(Page::Topic(n)))).collect(),
            Page::Topic(_) => Vec::new(),
            Page::Buttons => vec![
                Row::choice("Top goes back", settings.upper_goes_back, Action::UpperBack(true)),
                Row::choice("Top goes forward", !settings.upper_goes_back, Action::UpperBack(false)),
            ],
            Page::About | Page::News => Vec::new(),
            page => self.wireless_rows(page, settings),
        }
    }
}
