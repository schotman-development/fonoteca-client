//! Finding a server, signing in to it, and keeping the sign-in where the old app keeps it, so
//! that both apps share it.

use std::rc::Rc;

use opensubsonic::Auth;

use crate::next::server::session::Session;
use crate::next::server::{ServerSource, loves};
use crate::next::source::onboarding::{Offers, OnboardingSource, ServerFound, Unreachable};
use crate::next::source::{Reply, SourceError};
use crate::store::{self, StoreError};
use crate::{Account, Login};

fn login_of(auth: &Auth) -> Result<Login, SourceError> {
    match auth {
        Auth::ApiKey(key) => Ok(Login::ApiKey(key.clone())),
        Auth::Password { username, password } => Ok(Login::Password {
            username: username.clone(),
            password: password.clone(),
        }),
        Auth::None => Err(SourceError("There is nothing to sign in with.".into())),
    }
}

/// The sentence on where the sign-in is kept, from how keeping it went.
pub fn kept_note(saved: Result<(), StoreError>) -> String {
    match saved {
        Ok(()) => format!("Saved in {}.", store::PLACE),
        Err(StoreError::Unavailable) => store::UNAVAILABLE_NOTE.into(),
        Err(error) => format!("Not saved, so the next start asks again: {error}"),
    }
}

fn host(address: &str) -> &str {
    address.split_once("://").map_or(address, |(_, host)| host)
}

impl OnboardingSource for ServerSource {
    fn offers(&self) -> Offers {
        let session = self.session.borrow();
        let supports = |extension| {
            session
                .as_ref()
                .is_some_and(|session| session.client.supports(extension))
        };
        Offers {
            compositions: supports(crate::browse::COMPOSITIONS),
            tags: supports(crate::browse::TAGS),
            playlist_folders: supports(crate::browse::FOLDERS),
            smart_playlists: supports(crate::browse::SMART_PLAYLISTS),
            smart_playlist_groups: session.as_ref().is_some_and(|session| {
                (session.client).supports_version(
                    crate::browse::SMART_PLAYLISTS,
                    crate::browse::smart::GROUPS_VERSION,
                )
            }),
        }
    }

    fn unreachable(&self) -> Option<Unreachable> {
        let session = self.session.borrow();
        let session = session.as_ref()?;
        let problem = session.problem.as_ref()?;
        Some(Unreachable {
            problem: format!("Your server didn't answer: {problem}"),
            has_downloads: self.kept_music.has_songs_from(&session.address),
        })
    }

    fn reconnect(&self) -> Reply<'_, ()> {
        Box::pin(async move {
            let unreached = self.session()?;
            if unreached.problem.is_none() {
                return Ok(());
            }
            let signed_in = Session::open(&unreached.address, unreached.login.clone()).await?;
            let mut session = self.session.borrow_mut();
            // Signed out while this was under way, and maybe in again since.
            if session
                .as_ref()
                .is_some_and(|now| Rc::ptr_eq(now, &unreached))
            {
                *session = Some(Rc::new(signed_in));
            }
            Ok(())
        })
    }

    fn expect_fresh(&self) {
        if let Ok(session) = self.session() {
            session.expect_fresh();
        }
    }

    fn sync_loves(&self) {
        if let Ok(session) = self.session() {
            loves::sync(session);
        }
    }

    /// Signs in with what was kept, so that a start opens the library.
    fn kept_sign_in(&self) -> Reply<'_, Option<String>> {
        Box::pin(async move {
            if let Some(session) = &*self.session.borrow() {
                return Ok(Some(session.address.clone()));
            }
            let Some(account) = store::load().await else {
                return Ok(None);
            };
            let session = match Session::open(&account.server, account.login.clone()).await {
                Ok(session) => session,
                // Still signed in: the library opens on what this device kept.
                Err(error) => Session::unreached(&account.server, account.login, error.0)?,
            };
            let address = session.address.clone();
            *self.session.borrow_mut() = Some(Rc::new(session));
            *self.sign_in_kept.borrow_mut() = kept_note(Ok(()));
            Ok(Some(address))
        })
    }

    fn keep_sign_in(&self, address: &str, auth: &Auth) {
        let Ok(login) = login_of(auth) else { return };
        let account = Account {
            server: address.to_owned(),
            login,
            legacy_listenbrainz: None,
        };
        let note = self.sign_in_kept.clone();
        *note.borrow_mut() = "Saving…".into();
        slint::spawn_local(async move {
            *note.borrow_mut() = kept_note(store::save(account).await);
        })
        .expect("the event loop is running while a person signs in");
    }

    /// Forgets the login and what the device kept for it; the server stays, as in the old app.
    fn forget_sign_in(&self) {
        if let Some(session) = self.session.borrow_mut().take()
            && let Err(error) = session.forget()
        {
            eprintln!("What this device kept of the account wasn't all removed: {error}");
        }
        if let Err(error) = self.kept_music.remove_all() {
            eprintln!("The downloads weren't all removed: {error}");
        }
        slint::spawn_local(async {
            if let Err(error) = store::forget().await {
                eprintln!("The sign-in wasn't forgotten: {error}");
            }
        })
        .expect("the event loop is running while a person signs out");
    }

    /// There is no search of the network for servers; the one kept is offered.
    fn find_servers(&self) -> Reply<'_, Vec<ServerFound>> {
        Box::pin(async {
            Ok(store::load_server()
                .await
                .map(|address| ServerFound {
                    name: host(&address).to_owned(),
                    address,
                })
                .into_iter()
                .collect())
        })
    }

    fn check_server<'a>(&'a self, address: &'a str) -> Reply<'a, bool> {
        Box::pin(async move { crate::find_server(address).await.map_err(SourceError) })
    }

    fn sign_in<'a>(&'a self, address: &'a str, auth: &'a Auth) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = Session::open(address, login_of(auth)?).await?;
            *self.session.borrow_mut() = Some(Rc::new(session));
            *self.sign_in_kept.borrow_mut() = String::new();
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_and_a_key_become_the_logins_the_old_app_keeps() {
        let key = login_of(&Auth::ApiKey("k".into())).unwrap();
        assert!(matches!(key, Login::ApiKey(key) if key == "k"));
        let password = Auth::Password {
            username: "u".into(),
            password: "p".into(),
        };
        assert!(
            matches!(login_of(&password), Ok(Login::Password { username, .. }) if username == "u")
        );
        assert!(login_of(&Auth::None).is_err());
    }

    #[test]
    fn the_note_says_where_it_is_kept_or_why_not() {
        assert_eq!(kept_note(Ok(())), format!("Saved in {}.", store::PLACE));
        assert_eq!(
            kept_note(Err(StoreError::Unavailable)),
            store::UNAVAILABLE_NOTE
        );
        assert!(kept_note(Err(StoreError::Failed("locked".into()))).contains("locked"));
    }

    #[test]
    fn a_server_is_named_by_its_host() {
        assert_eq!(host("https://music.example.org"), "music.example.org");
        assert_eq!(host("music.example.org"), "music.example.org");
    }
}
