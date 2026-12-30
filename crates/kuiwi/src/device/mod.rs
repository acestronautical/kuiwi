//! Kuiwi on a device: what it does with the screen, touch, buttons and sleep. What differs between a Kindle and a Kobo is in `kindle`
//! and `kobo`, and the build picks one of them.

#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod clock;
mod frame;
#[cfg(target_os = "linux")]
mod input;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod system;

#[cfg(target_os = "linux")]
pub use {
    app::start,
    clock::Time,
    system::{address, lock, run, supply},
};
