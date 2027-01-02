//! Kuiwi on a device: what it does with the screen, touch, buttons and sleep. What differs between a Kindle and a Kobo is in `kindle`
//! and `kobo`, and the build picks one of them.

#[cfg(any(target_os = "linux", test))]
pub mod accessories;
#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod clock;
mod frame;
#[cfg(target_os = "linux")]
pub mod drive;
#[cfg(target_os = "linux")]
mod guard;
#[cfg(target_os = "linux")]
mod hidden;
#[cfg(target_os = "linux")]
mod input;
#[cfg(target_os = "linux")]
mod joining;
#[cfg(any(all(feature = "kobo", target_os = "linux"), test))]
pub mod kobo_light;
#[cfg(target_os = "linux")]
pub mod problem;
#[cfg_attr(not(feature = "kobo"), allow(dead_code))]
pub mod scan;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
pub mod ssh;
#[cfg(target_os = "linux")]
mod system;

#[cfg(target_os = "linux")]
pub use {
    app::{has_cable_network, start},
    clock::Time,
    joining::{Joining, key, settle},
    system::{Heat, Lately, address, lock, run, supply},
};
