//! The poll "What should I add next?": one press sends one vote to this project's own visit counter (GoatCounter),
//! as a named event. Only the choice is sent. Nothing is sent before the person presses Send.

use crate::{Error, Result};
use std::time::Duration;

pub struct Choice {
    /// the end of the event's name: "vote-app-save-card"
    pub id: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

/// The same choices, in the same order, as in site/index.html and on X.
pub const CHOICES: [Choice; 2] = [
    Choice { id: "save-card", title: "Save Card", text: "Make a picture of your progress to share: your save's name, story percentage and date." },
    Choice { id: "auto-sync", title: "Auto Sync", text: "Keep your emulators on the same save. Off until you turn it on: all of them at once, or only the ones you pick." },
];

const COUNTER: &str = "https://gta6save.goatcounter.com/count";
/// The last day the app shows the poll (over: Auto Sync won and is in v4.1.0).
const LAST_DAY: (i32, u32, u32) = (2026, 12, 25);

pub fn is_open() -> bool {
    chrono::NaiveDate::from_ymd_opt(LAST_DAY.0, LAST_DAY.1, LAST_DAY.2).is_some_and(|d| chrono::Local::now().date_naive() <= d)
}

/// The address that counts a vote. `poll` is "vote", or another name in tests.
fn address(poll: &str, choice: &Choice) -> String {
    format!("{COUNTER}?p={poll}-app-{}&t={}&e=true", choice.id, choice.title.replace(' ', "%20"))
}

/// Sends the vote. An error says why in plain words, and that nothing was counted.
pub fn send(choice: &Choice) -> Result<()> {
    let poll = std::env::var("GTA6SAVE_VOTE_NAME").unwrap_or_else(|_| "vote".into());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        // the counter takes a name without "Mozilla/5.0" for a robot and doesn't count it
        .user_agent(format!("Mozilla/5.0 ({}) GTA6-Save-to-Anything/{}", if cfg!(windows) { "Windows NT 10.0; Win64; x64" } else { "X11; Linux x86_64" }, env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let why = match agent.get(address(&poll, choice)).call() {
        Ok(r) if r.status().is_success() => return Ok(()),
        Ok(r) => format!("The counter answered with an error ({}).", r.status().as_u16()),
        Err(ureq::Error::Timeout(_)) => "It took too long.".to_string(),
        Err(_) => "There's no internet connection, or something blocks it.".to_string(),
    };
    Err(Error::user(format!("{why} Your vote wasn't sent. Try again when you're online.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_has_only_the_choice() {
        assert_eq!(address("vote", &CHOICES[1]), "https://gta6save.goatcounter.com/count?p=vote-app-auto-sync&t=Auto%20Sync&e=true");
    }
}
