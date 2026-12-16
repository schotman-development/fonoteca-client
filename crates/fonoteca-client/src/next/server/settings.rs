//! What the settings and the account page read and change: the preferences of this device, the
//! account, the library scan, ListenBrainz and what the downloads take.

mod devices;

pub use devices::SoundDevices;

use std::rc::Rc;

use opensubsonic::ScanStatus;

use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, loves};
use crate::next::source::settings::{AccountInfo, SettingsSource, SoundDevice};
use crate::next::source::{Reply, SourceError};
use crate::offline::Summary;
use crate::prefs::{self, Prefs};
use crate::store::{self, StoreError};
use crate::{ListenBrainz, Login};

impl SettingsSource for ServerSource {
    fn preferences(&self) -> Prefs {
        prefs::load()
    }

    fn keep_preferences(&self, preferences: &Prefs) {
        let before = prefs::load();
        prefs::save(preferences);
        let session = self.session().ok();
        self.kept_music
            .preferences_changed(&before, preferences, session.as_deref());
    }

    fn sound_devices(&self) -> Vec<SoundDevice> {
        self.sound_devices.list()
    }

    fn account(&self) -> Reply<'_, AccountInfo> {
        Box::pin(async move {
            let session = self.session()?;
            let username = match &session.login {
                Login::Password { username, .. } => username.clone(),
                Login::ApiKey(_) => session.client.token_info().await.map_err(failed)?.username,
            };
            Ok(AccountInfo {
                server_name: session.server_name.clone(),
                server_address: session.address.clone(),
                user: session
                    .read(async move |client| client.get_user(&username).await)
                    .await?,
                listenbrainz_user: store::load_listenbrainz()
                    .await
                    .map(|listenbrainz| listenbrainz.user),
                sign_in_kept: self.sign_in_kept.borrow().clone(),
            })
        })
    }

    /// Always the server's own answer: a kept one says nothing of a scan that runs now.
    fn scan_status(&self) -> Reply<'_, ScanStatus> {
        Box::pin(async move {
            let session = self.session()?;
            let status = session.client.asking_the_server().get_scan_status().await;
            status.map_err(failed)
        })
    }

    fn start_scan(&self) -> Reply<'_, ScanStatus> {
        Box::pin(async move {
            let session = self.session()?;
            session.client.start_scan().await.map_err(failed)
        })
    }

    fn download_summary(&self) -> Reply<'_, Summary> {
        Box::pin(async move {
            let session = self.session()?;
            Ok(self.kept_music.of(&session).summary())
        })
    }

    /// Where no secret store runs the token still connects, for this session.
    fn connect_listenbrainz<'a>(&'a self, token: &'a str) -> Reply<'a, bool> {
        Box::pin(async move {
            let client =
                listenbrainz::Client::new(token).map_err(|error| SourceError(error.to_string()))?;
            let validated = client.validate_token().await;
            let Some(user) = validated.map_err(|error| SourceError(error.to_string()))? else {
                return Ok(false);
            };
            let listenbrainz = ListenBrainz {
                token: token.to_owned(),
                user,
            };
            let saved = store::save_listenbrainz(listenbrainz.clone()).await;
            if !crate::token_is_saved(saved).map_err(SourceError)? {
                store::keep_listenbrainz_for_the_session(listenbrainz);
            }
            if let Ok(session) = self.session() {
                loves::sync(session);
            }
            Ok(true)
        })
    }

    fn forget_listenbrainz(&self) -> Reply<'_, ()> {
        Box::pin(async {
            store::forget_listenbrainz()
                .await
                .map_err(|error: StoreError| SourceError(error.to_string()))
        })
    }

    /// The client in use goes on sending the old password, so after a change that signs in again
    /// the account is signed in anew.
    fn change_password<'a>(&'a self, password: &'a str) -> Reply<'a, String> {
        Box::pin(async move {
            let session = self.session()?;
            let username = match &session.login {
                Login::Password { username, .. } => username.clone(),
                Login::ApiKey(_) => String::new(),
            };
            let (renewed, note) = crate::change_own_password(
                session.client.clone(),
                session.address.clone(),
                username.clone(),
                password.to_owned(),
            )
            .await
            .map_err(SourceError)?;
            if renewed.is_some() {
                let login = Login::Password {
                    username,
                    password: password.to_owned(),
                };
                let signed_in = Session::open(&session.address, login).await?;
                *self.session.borrow_mut() = Some(Rc::new(signed_in));
            }
            Ok(note)
        })
    }
}
