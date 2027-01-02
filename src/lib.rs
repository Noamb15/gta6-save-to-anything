//! GTA VI save converter: PS5 <-> any PC emulator (Victory, Mandy, VODKA, LarpCity, ...), and one PC
//! emulator <-> another (all run the Xbox Series build and keep the same save files).
//!
//! PS5 and Xbox story saves (`SARC` files, "ASAV" containers) are encrypted with the same key, so the
//! encrypted data is copied unchanged. Only the platform parts are rebuilt: the header version
//! (1 = PS5, 2 = Xbox), the header checksum, the 32-byte integrity trailer, and the slot files.
//! Every converted save is decrypted again and checked against the original before anything is written.

pub mod asav;
#[cfg(not(target_family = "wasm"))]
pub mod auto_sync;
#[cfg(not(target_family = "wasm"))]
pub mod cli;
#[cfg(not(target_family = "wasm"))]
pub mod consoles;
pub mod emu_to_emu;
pub mod files;
#[cfg(not(target_family = "wasm"))]
pub mod garlic;
#[cfg(not(target_family = "wasm"))]
pub mod garlic_saves;
pub mod inspect;
pub mod kyty;
#[cfg(not(target_family = "wasm"))]
pub mod normal_ps5;
pub mod params;
pub mod places;
#[cfg(not(target_family = "wasm"))]
pub mod report;
#[cfg(not(target_family = "wasm"))]
pub mod ps5_link;
pub mod ps5_to_victory;
#[cfg(not(target_family = "wasm"))]
pub mod story;
#[cfg(not(target_family = "wasm"))]
pub mod time_machine;
pub mod victory;
pub mod victory_to_ps5;
#[cfg(not(target_family = "wasm"))]
pub mod vote;
#[cfg(any(feature = "web", target_family = "wasm"))]
pub mod web;
#[cfg(not(target_family = "wasm"))]
pub mod xbox;
#[cfg(not(target_family = "wasm"))]
pub mod xbox_code;
#[cfg(not(target_family = "wasm"))]
pub mod xbox_fake;

use std::fmt;

/// An error. `User` errors are problems the user can fix and are shown as-is.
#[derive(Debug)]
pub enum Error {
    User(String),
    Other(String),
}

impl Error {
    pub fn user(msg: impl Into<String>) -> Self {
        Error::User(msg.into())
    }
    pub fn other(msg: impl Into<String>) -> Self {
        Error::Other(msg.into())
    }
    pub fn is_user(&self) -> bool {
        matches!(self, Error::User(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::User(m) | Error::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Where log lines go (the console, a window, or a log file).
pub type Log<'a> = &'a mut dyn FnMut(&str);

/// A path as text, the way this system writes it (Windows: with backslashes).
pub fn show_path(p: &std::path::Path) -> String {
    if cfg!(unix) {
        return p.to_string_lossy().to_string();
    }
    p.to_string_lossy().replace('/', "\\")
}
