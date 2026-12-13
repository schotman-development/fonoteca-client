//! The library as a real OpenSubsonic server gives it. One file per trait of `Source`: the
//! methods nobody has built answer `not_built`, so each group replaces its own stubs.

mod album;
mod albums;
mod artist;
mod booklets;
mod composer;
mod covers;
mod downloads;
mod folders;
mod genres;
mod history;
mod home;
mod listenbrainz;
mod listening;
mod lyrics;
mod made_for_you;
mod not_built;
mod onboarding;
mod pictures;
mod player;
mod playlists;
mod radio;
mod search;
mod session;
mod settings;
mod similar_albums;
mod tags;
mod tracks;

use std::cell::RefCell;
use std::rc::Rc;

use crate::next::server::player::ServerPlayer;
use crate::next::server::session::{Session, Slot};
use crate::next::source::{Album, Reply, Source, SourceError};

pub struct ServerSource {
    /// None until someone is signed in.
    session: Slot,
    /// The sentence on where the sign-in is kept, which the account page says.
    sign_in_kept: Rc<RefCell<String>>,
    /// What is kept on this device, and fetched for it.
    kept_music: downloads::KeptMusic,
    sound_devices: settings::SoundDevices,
}

impl ServerSource {
    pub fn new() -> Self {
        Self {
            session: Slot::default(),
            sign_in_kept: Rc::default(),
            kept_music: downloads::KeptMusic::new(),
            sound_devices: settings::SoundDevices::default(),
        }
    }

    /// The player of the same account: it plays with whoever is signed in here.
    pub fn player(&self) -> ServerPlayer {
        ServerPlayer::new(self.session.clone())
    }

    fn session(&self) -> Result<Rc<Session>, SourceError> {
        self.session
            .borrow()
            .clone()
            .ok_or_else(|| SourceError("Nobody is signed in.".into()))
    }
}

impl Source for ServerSource {
    fn albums(&self) -> Reply<'_, Vec<Album>> {
        Box::pin(async move {
            let session = self.session()?;
            albums::all(&session).await
        })
    }
}

#[cfg(test)]
mod tests {
    //! What the mapping tests share: answers recorded from a throwaway Navidrome, kept in
    //! tests/fixtures/navidrome. Record more with the same `curl` calls and `python3 -m json.tool`;
    //! keep no credentials in them.

    use std::sync::Arc;

    use opensubsonic::{Auth, Client};
    use serde::de::DeserializeOwned;
    use serde_json::Value;

    use crate::next::server::covers::Covers;

    /// `key` of the `subsonic-response` in the recorded file, as the type the client reads it as.
    pub fn fixture<Answer: DeserializeOwned>(file: &str, key: &str) -> Answer {
        let path = format!(
            "{}/tests/fixtures/navidrome/{file}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).expect("the fixture is recorded");
        let mut answer: Value = serde_json::from_str(&text).expect("the fixture is JSON");
        serde_json::from_value(answer["subsonic-response"][key].take())
            .expect("the fixture is what the client reads")
    }

    pub fn covers() -> Covers {
        let client = Client::new("http://localhost:1", Auth::None).expect("an address");
        Covers::new("test-account", Arc::new(client)).expect("a place for covers")
    }
}
