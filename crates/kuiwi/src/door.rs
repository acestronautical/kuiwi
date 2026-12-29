//! Lets others on the network reach Kuiwi. Kindles drop whatever they did not ask for.

use std::process::{Command, Stdio};

/// Open for as long as this exists.
pub struct Door {
    protocol: &'static str,
    port: u16,
    open: bool,
}

impl Door {
    pub fn open(protocol: &'static str, port: u16) -> Self {
        let mut door = Self { protocol, port, open: false };
        door.open = door.rule("-I");
        door
    }

    fn rule(&self, what: &str) -> bool {
        let port = self.port.to_string();
        let args = [what, "INPUT", "-p", self.protocol, "--dport", &port, "-j", "ACCEPT"];
        let mut command = Command::new("iptables");
        command.args(args).stdout(Stdio::null()).stderr(Stdio::null());
        cfg!(target_os = "linux") && command.status().is_ok_and(|status| status.success())
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        if self.open {
            self.rule("-D");
        }
    }
}
