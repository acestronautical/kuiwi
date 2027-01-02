//! Wi-Fi and Bluetooth: finding networks and devices, and typing passwords.

use super::{Action, Ask, Page, Row, SettingsScreen, Value, Wish, airplane_after};
use crate::canvas::{Align, BLACK, Canvas, GRAY, Rect, Type, WHITE, bold, plain};
use crate::device::{Link, Radio};
use crate::keyboard::{Key, Keyboard};
use crate::state::Settings;
use crate::{Network, icons, widgets};

/// The shortest password Wi-Fi allows.
const SHORTEST: usize = 8;

impl SettingsScreen {
    fn is_connected(&self, name: &str) -> bool {
        matches!(&self.wireless.link, Link::Connected { name: now, .. } if now == name)
    }

    fn known(&self) -> Option<&Network> {
        self.wireless.networks.iter().find(|network| network.name == self.network)
    }

    pub(super) fn wireless_rows(&self, page: Page, settings: &Settings) -> Vec<Row> {
        let wireless = &self.wireless;
        let fact = |name: &str, value: &str| Row { icon: None, name: name.into(), look: "".into(), detail: "".into(), value: Value::Fact(value.into()), action: Action::Nothing };
        let button = |name: &str, action: Action| Row { action, ..fact(name, "") };
        match page {
            Page::Wireless => {
                let why = if settings.is_always_offline() { "Wi-Fi and Bluetooth stay off" } else { "Turns on when nothing uses Wi-Fi for a while" };
                let mut rows = vec![
                    Row::switch("Airplane mode", "", wireless.airplane, Action::Airplane),
                    Row::more("Automatic airplane mode", why, &airplane_after(settings.airplane_after), Action::Open(Page::AirplaneAfter)),
                ];
                if !wireless.airplane {
                    let now = match &wireless.link {
                        Link::Connected { name, .. } => name.as_str(),
                        Link::Connecting(_) => "Connecting…",
                        Link::None | Link::Failed { .. } => "Not connected",
                    };
                    rows.push(Row::more("Wi-Fi", "", now, Action::Open(Page::Wifi)));
                    if let Some(bluetooth) = &wireless.bluetooth {
                        let now = if bluetooth.on { "On" } else { "Off" };
                        rows.push(Row::more("Bluetooth", "", now, Action::Open(Page::Bluetooth)));
                    }
                }
                rows
            }
            Page::Wifi => {
                let row = |(n, network): (usize, &Network)| {
                    let icon: icons::Icon = match network.strength {
                        0 | 1 => |c, x, y, ink| icons::wifi(c, x, y, 1, ink),
                        2 => |c, x, y, ink| icons::wifi(c, x, y, 2, ink),
                        _ => |c, x, y, ink| icons::wifi(c, x, y, 3, ink),
                    };
                    let now = match &wireless.link {
                        Link::Connected { name, .. } if *name == network.name => "Connected",
                        Link::Connecting(name) if *name == network.name => "Connecting…",
                        _ if network.saved => "Saved",
                        _ if !network.secured => "Open",
                        _ => "",
                    };
                    Row { icon: Some(icon), ..Row::more(&network.name, "", now, Action::Network(n)) }
                };
                wireless.networks.iter().enumerate().map(row).collect()
            }
            Page::Network => {
                let mut rows = Vec::new();
                if let Link::Connected { name, address } = &wireless.link
                    && *name == self.network
                {
                    rows.push(fact("Address", address));
                } else {
                    rows.push(button("Connect", Action::Join));
                }
                if self.known().is_some_and(|network| network.saved) {
                    rows.push(button("Forget this network", Action::AskForget));
                }
                rows
            }
            Page::Bluetooth => {
                let Some(bluetooth) = &wireless.bluetooth else { return Vec::new() };
                let mut rows = vec![Row::switch("Bluetooth", "", bluetooth.on, Action::Bluetooth(!bluetooth.on))];
                if bluetooth.on {
                    rows.extend(bluetooth.devices.iter().enumerate().map(|(n, device)| {
                        let now = match (device.link, device.paired) {
                            (Radio::On, _) => "Connected",
                            (Radio::Changing, _) => "Connecting…",
                            (Radio::Off, true) => "Not connected",
                            (Radio::Off, false) => "New",
                        };
                        Row::more(&device.name, "", now, Action::Device(n))
                    }));
                }
                rows
            }
            Page::OneDevice => {
                let Some(device) = self.device() else { return Vec::new() };
                let mut rows = vec![match device.link {
                    Radio::On => button("Disconnect", Action::DeviceLink(false)),
                    Radio::Changing => fact("Connecting…", ""),
                    Radio::Off => button("Connect", Action::DeviceLink(true)),
                }];
                if device.paired {
                    rows.push(button("Forget this device", Action::AskForget));
                }
                rows
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn device(&self) -> Option<&crate::Device> {
        self.wireless.bluetooth.as_ref()?.devices.iter().find(|device| device.id == self.device)
    }

    /// The title of a page about one network or device.
    pub(super) fn wireless_title(&self, page: Page) -> Option<String> {
        match page {
            Page::Network | Page::Password => Some(self.network.clone()),
            Page::OneDevice => self.device().map(|device| device.name.clone()),
            Page::Wireless if self.wireless.bluetooth.is_none() => Some("Wi-Fi".into()),
            _ => None,
        }
    }

    pub(super) fn wireless_act(&mut self, action: Action) -> Wish {
        match action {
            Action::Network(n) => {
                let Some(network) = self.wireless.networks.get(n).cloned() else { return Wish::Nothing };
                self.network.clone_from(&network.name);
                if network.saved || self.is_connected(&network.name) {
                    self.open(Page::Network);
                } else if network.secured {
                    self.start_typing(Page::Password);
                } else {
                    return Wish::Join { name: network.name, password: None };
                }
            }
            Action::Other => {
                self.network.clear();
                self.start_typing(Page::NetworkName);
            }
            Action::Join => {
                self.pages.pop();
                return Wish::Join { name: self.network.clone(), password: None };
            }
            Action::Device(n) => {
                let devices = self.wireless.bluetooth.as_ref().map_or(&[][..], |bluetooth| &bluetooth.devices);
                let Some(device) = devices.get(n) else { return Wish::Nothing };
                self.device.clone_from(&device.id);
                self.open(Page::OneDevice);
            }
            Action::DeviceLink(on) => {
                self.pages.pop();
                return Wish::DeviceLink { id: self.device.clone(), on };
            }
            Action::AskForget => {
                self.asking = Some(if self.page() == Page::OneDevice { Ask::Device(self.device.clone()) } else { Ask::Network(self.network.clone()) });
            }
            Action::Key(key) => return self.press(key),
            _ => {}
        }
        Wish::Redraw
    }

    pub(super) fn is_typing(&self) -> bool {
        matches!(self.page(), Page::Password | Page::NetworkName | Page::SyncName | Page::SyncPassword | Page::SyncServer | Page::TwinSearch | Page::Find)
    }

    pub(super) fn start_typing(&mut self, page: Page) {
        self.typed.clear();
        self.keyboard = Keyboard::default();
        self.open(page);
    }

    fn can_go(&self) -> bool {
        match self.page() {
            Page::TwinSearch => true,
            Page::Find => !self.typed.trim().is_empty(),
            Page::NetworkName | Page::SyncServer => !self.typed.trim().is_empty(),
            // The server uses it for something else.
            Page::SyncName => !self.typed.trim().is_empty() && !self.typed.contains(':'),
            Page::SyncPassword => !self.typed.is_empty(),
            // One typed by name may turn out to be open.
            _ => self.typed.chars().count() >= SHORTEST || self.typed.is_empty() && self.known().is_none(),
        }
    }

    fn press(&mut self, key: Key) -> Wish {
        if !self.keyboard.press(key, &mut self.typed) {
            return Wish::Redraw;
        }
        if !self.can_go() {
            return Wish::Nothing;
        }
        match self.page() {
            Page::TwinSearch => {
                self.search_twin();
                return Wish::Redraw;
            }
            Page::Find => return self.seek(),
            Page::SyncName => {
                self.signing_in.0 = self.typed.trim().into();
                self.pages.pop();
                self.start_typing(Page::SyncPassword);
                return Wish::Redraw;
            }
            Page::SyncPassword => {
                self.pages.pop();
                let (name, is_new) = self.signing_in.clone();
                return Wish::SyncSignIn { name, password: std::mem::take(&mut self.typed), is_new };
            }
            Page::SyncServer => {
                self.pages.pop();
                return Wish::SyncServer(std::mem::take(&mut self.typed));
            }
            _ => {}
        }
        if self.page() == Page::NetworkName {
            self.network = self.typed.trim().to_string();
            self.pages.pop();
            self.start_typing(Page::Password);
            return Wish::Redraw;
        }
        self.pages.pop();
        let password = std::mem::take(&mut self.typed);
        Wish::Join { name: self.network.clone(), password: Some(password).filter(|password| !password.is_empty()) }
    }

    /// Typing a password or a name.
    pub(super) fn draw_typing(&mut self, c: &mut Canvas, page: Page) {
        let w = c.width();
        let is_new = self.signing_in.1;
        let (name, hint, go) = match page {
            Page::TwinSearch => ("A title or an author", "", "Find"),
            Page::Find => ("What are you looking for?", "Any word for it will do, such as dark, font or clock.", "Find"),
            Page::NetworkName => ("Name of the network", "Capital letters matter.", "Next"),
            Page::SyncName if is_new => ("Name", "Any name that nobody has yet. Capital letters matter.", "Next"),
            Page::SyncName => ("Name", "Capital letters matter.", "Next"),
            Page::SyncPassword if is_new => ("Password", "Use one that you use nowhere else, and write it down. Nobody can send you a new one.", "Create"),
            Page::SyncPassword => ("Password", "", "Sign In"),
            Page::SyncServer => ("Address of the server", "For a server of your own, or another one that works with KOReader.", "Save"),
            _ if self.known().is_none() => ("Password", "At least 8 characters, or empty for an open network.", "Connect"),
            _ => ("Password", "At least 8 characters.", "Connect"),
        };
        c.text(65.0, 320.0, name, bold(33.0), Align::Left);
        let field = Rect::new(65.0, 352.0, w - 130.0, 104.0);
        c.panel(field, 14.0, 4.0, BLACK, WHITE);
        // The end is what is being typed.
        let mut shown = self.typed.as_str();
        while c.text_width(shown, plain(40.0)) > field.w - 90.0 {
            shown = shown.char_indices().nth(1).map_or("", |(at, _)| &shown[at..]);
        }
        let shown = shown.to_string();
        let wide = c.text(field.x + 34.0, field.y + 67.0, &shown, plain(40.0), Align::Left);
        c.fill(Rect::new(field.x + 38.0 + wide, field.y + 26.0, 3.0, 52.0), BLACK);
        let (lines, _) = c.paragraph(65.0, 510.0, w - 130.0, 40.0, 2, hint, Type { gray: 90, ..plain(29.0) }, None);
        let on = self.can_go();
        let go = widgets::pill(c, 65.0, 510.0 + 40.0 * lines.max(1) as f32, 45.0, go, None, on, on);
        self.touch.push((go, Action::Key(Key::Enter)));
        let keys = self.keyboard.draw(c);
        self.touch.extend(keys.into_iter().map(|(place, key)| (place, Action::Key(key))));
    }

    /// What is going on, and what else can be done, under a list of networks or devices.
    pub(super) fn draw_below(&mut self, c: &mut Canvas, page: Page) {
        let (w, h) = (c.width(), c.height());
        let wireless = self.wireless.clone();
        let (says, buttons) = match page {
            Page::Wifi => {
                let says = match &wireless.link {
                    Link::Failed { name, why } => format!("Could not connect to {name}. {why}"),
                    _ if wireless.scanning => "Looking for networks…".into(),
                    _ if wireless.networks.is_empty() => "No networks were found.".into(),
                    _ => String::new(),
                };
                (says, vec![("Look Again", Action::Scan, !wireless.scanning), ("Other Network", Action::Other, true)])
            }
            _ => {
                let Some(bluetooth) = wireless.bluetooth.filter(|bluetooth| bluetooth.on) else { return };
                let says = match bluetooth.note {
                    Some(note) => note,
                    None if bluetooth.searching => "Looking for devices…".into(),
                    None => "To find a new device, turn on its pairing mode first.".into(),
                };
                (says, vec![("Look for Devices", Action::Search, !bluetooth.searching)])
            }
        };
        c.paragraph(65.0, h - 190.0, w - 130.0, 40.0, 2, &says, Type { gray: GRAY - 38, ..plain(29.0) }, None);
        let mut x = 65.0;
        for (name, action, on) in buttons {
            let r = widgets::pill(c, x, h - 128.0, 35.0, name, None, false, on);
            self.touch.push((r, if on { action } else { Action::Nothing }));
            x += r.w + 15.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Action, Page, SettingsScreen, Wish};
    use crate::canvas::Canvas;
    use crate::device::{Link, Wireless};
    use crate::state::Settings;
    use crate::{Input, Key, Network, Status};

    fn network(name: &str, secured: bool, saved: bool) -> Network {
        Network { name: name.into(), strength: 2, secured, saved }
    }

    #[test]
    fn joining_a_network_asks_for_a_password_only_when_needed() {
        let mut c = Canvas::new(1072, 1448, 300);
        let (mut screen, mut settings, status) = (SettingsScreen::new(), Settings::default(), Status::default());
        screen.wireless = Wireless {
            networks: vec![network("Home", true, true), network("Café", false, false), network("Next door", true, false)],
            link: Link::Connected { name: "Home".into(), address: "10.0.0.2".into() },
            ..Wireless::default()
        };
        let mut act = |screen: &mut SettingsScreen, action: Action| {
            screen.draw(&mut c, &settings, &status);
            let (r, _) = *screen.touch.iter().rev().find(|(_, there)| *there == action).unwrap_or_else(|| panic!("no {action:?}"));
            screen.input(&c, &mut settings, Input::Tap { x: r.x + r.w / 2.0, y: r.y + r.h / 2.0 })
        };
        act(&mut screen, Action::Open(Page::Wireless));
        assert_eq!(act(&mut screen, Action::Open(Page::Wifi)), Wish::Scan, "opening the list looks for networks");
        assert_eq!(act(&mut screen, Action::Network(1)), Wish::Join { name: "Café".into(), password: None });

        act(&mut screen, Action::Network(2));
        assert_eq!(screen.page(), Page::Password);
        for _ in 0..7 {
            act(&mut screen, Action::Key(Key::Char('a')));
        }
        assert_eq!(act(&mut screen, Action::Key(Key::Enter)), Wish::Nothing, "too short");
        act(&mut screen, Action::Key(Key::Char('b')));
        let join = Wish::Join { name: "Next door".into(), password: Some("aaaaaaab".into()) };
        assert_eq!((act(&mut screen, Action::Key(Key::Enter)), screen.page()), (join, Page::Wifi));

        act(&mut screen, Action::Network(0));
        act(&mut screen, Action::AskForget);
        assert_eq!(act(&mut screen, Action::Yes), Wish::ForgetNetwork("Home".into()));
        assert_eq!(screen.page(), Page::Wifi);
    }
}
