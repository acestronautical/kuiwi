//! What needs a network, and turning airplane mode off for it.

use std::{path::PathBuf, time::Duration};

use super::{Shell, dialogs::Question};
use crate::{
    Host,
    catalog::{self, Catalog, Origin},
    settings::{self, SettingsScreen},
    state::Settings,
    web,
};

/// How long joining a network may take.
const PATIENCE: Duration = Duration::from_secs(45);

/// What goes on once there is a network.
#[derive(Clone)]
pub(super) enum Later {
    Settings(settings::Wish),
    Upload(PathBuf),
    Details(PathBuf),
    Web(web::Ask),
    Catalog(Vec<catalog::Ask>),
    Ssh,
}

impl<H: Host> Shell<H> {
    /// Does something that needs a network, or offers to turn airplane mode off for it.
    pub(super) fn online(&mut self, then: Later) {
        let status = self.host.status();
        if matches!(then, Later::Settings(settings::Wish::GetUpdate)) && !status.can_update() {
            self.ask_to_charge(3);
        } else {
            self.online_anyway(then);
        }
    }

    pub(super) fn online_anyway(&mut self, then: Later) {
        let status = self.host.status();
        if status.online {
            self.go_on(then);
        } else if !status.airplane {
            if !matches!(then, Later::Web(_) | Later::Details(_) | Later::Catalog(_)) {
                self.say("There is no network", "Connect to Wi-Fi in Settings first.".into());
            }
            self.stay_offline(then);
        } else if self.settings().is_always_offline() {
            self.ask_about_lock(Some(then));
        } else {
            self.ask("Turn off airplane mode?", "This needs Wi-Fi.".into(), Question::Online(then));
        }
    }

    pub(super) fn ask_about_lock(&mut self, then: Option<Later>) {
        self.ask("Airplane mode is always on", "This was chosen in Settings.".into(), Question::Lock(then));
    }

    /// Looks whether the network is there by now. Returns whether the screen should be drawn again.
    pub(super) fn follow_waiting(&mut self) -> bool {
        let Some(since) = self.waiting_since() else { return false };
        let is_online = self.host.status().online;
        if !is_online && since.elapsed() < PATIENCE {
            return false;
        }
        let Some(then) = self.stop_waiting() else { return false };
        if is_online {
            self.go_on(then);
        } else {
            self.stay_offline(then);
            self.say("There is no network", "Choose one in Settings, Wi-Fi and Bluetooth.".into());
        }
        true
    }

    fn position(&self, path: &std::path::Path) -> Option<usize> {
        self.library.books.iter().position(|book| book.path == path)
    }

    fn go_on(&mut self, then: Later) {
        match then {
            Later::Settings(wish) => match wish {
                settings::Wish::Calibre(on) => self.host.connect_calibre(on),
                settings::Wish::Receive => self.host.receive(true),
                settings::Wish::LetBrowse => {
                    let settings = self.settings().clone();
                    self.host.let_browse(&settings, true);
                }
                settings::Wish::StartTwin(shares) => self.host.start_twin(&self.settings, &shares),
                settings::Wish::Fetch(index) => {
                    if let Some(wanted) = self.host.offered().get(index) {
                        self.host.fetch(wanted.kind, &wanted.name);
                    }
                }
                settings::Wish::LookForUpdate => self.host.look_for_update(),
                settings::Wish::GetUpdate => self.host.get_update(),
                settings::Wish::SyncSignIn { name, password, is_new } => self.host.sync_sign_in(&name, &password, is_new),
                settings::Wish::SendKiwi | settings::Wish::ReceiveKiwi => {
                    let send = (wish == settings::Wish::SendKiwi).then(|| self.settings().burrow.clone());
                    if let Err(e) = self.host.transfer_kiwi(send) {
                        self.say("Kiwi transfer failed", format!("{e:#}."));
                    }
                }
                settings::Wish::Visit => self.open_catalog(|settings| Catalog::new(Origin::Reader, settings)),
                settings::Wish::CloudAddress => self.open_catalog(Catalog::drive),
                settings::Wish::Cloud => self.open_catalog(|settings| Catalog::new(Origin::Cloud, settings)),
                settings::Wish::ServerAddress => self.open_catalog(Catalog::server),
                settings::Wish::Server => self.open_catalog(|settings| Catalog::new(Origin::Server, settings)),
                settings::Wish::Gutenberg => self.open_catalog(|settings| Catalog::new(Origin::Gutenberg, settings)),
                settings::Wish::Library => self.open_catalog(|settings| Catalog::new(Origin::Calibre, settings)),
                _ => {}
            },
            Later::Upload(path) => {
                let drive = self.settings().cloud.drive.clone();
                if let Some(index) = self.position(&path) {
                    self.host.upload(&self.library.books[index], &drive);
                }
            }
            Later::Details(path) => {
                if let Some(index) = self.position(&path) {
                    self.host.find_details(&self.library.books[index], true);
                }
            }
            Later::Web(ask) => {
                self.ask_web(&ask);
            }
            Later::Catalog(asks) => asks.into_iter().for_each(|ask| self.host.ask_catalog(ask)),
            Later::Ssh => self.ask_about_ssh(),
        }
    }

    /// Whatever waits for an answer gets one.
    pub(super) fn stay_offline(&mut self, then: Later) {
        const WHY: &str = "There is no network";
        match then {
            Later::Web(_) => {
                if let Some(web) = &mut self.web {
                    let wish = web.hear(web::News::Failed { why: format!("{WHY}.") });
                    self.do_for_web(wish);
                }
            }
            Later::Details(_) => self.library.show_offers(Err(anyhow::anyhow!(WHY))),
            // These fail by themselves.
            Later::Catalog(asks) => asks.into_iter().for_each(|ask| self.host.ask_catalog(ask)),
            Later::Settings(_) | Later::Upload(_) | Later::Ssh => {}
        }
    }

    fn open_catalog(&mut self, new: impl FnOnce(&Settings) -> Catalog) {
        self.catalog = Some(new(self.settings()));
        self.ask_for_catalog();
    }

    /// The switch for airplane mode, which does nothing while that is always on.
    pub(super) fn switch_airplane(&mut self) {
        let is_on = self.host.status().airplane;
        if is_on && self.settings().is_always_offline() {
            self.ask_about_lock(None);
        } else {
            self.host.set_airplane(!is_on);
        }
    }

    pub(super) fn show_lock(&mut self) {
        self.quick = None;
        if self.catalog.is_some() {
            self.close_catalog();
        }
        self.settings_screen = Some(SettingsScreen::airplane());
    }

    /// Turns airplane mode on where it always should be.
    pub(super) fn stay_locked(&mut self) {
        if self.settings().is_always_offline() && !self.host.status().airplane {
            self.host.set_airplane(true);
        }
    }
}
