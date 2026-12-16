//! A server with one account. Only the address of the sign-in is remembered, and only while the
//! app runs: the secret is dropped, as nothing here could keep it safely.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Auth;

use crate::next::sample::Sample;
use crate::next::sample::settings::{SERVER_ADDRESS, USERNAME};
use crate::next::source::onboarding::{Offers, OnboardingSource, ServerFound, Unreachable};
use crate::next::source::{Reply, SourceError};

pub const PASSWORD: &str = "sample-password";
pub const API_KEY: &str = "sample-api-key";

pub struct Session {
    kept_address: RefCell<Option<String>>,
    /// Switched by a test to have the sample server not answer.
    pub is_unreachable: Rc<Cell<bool>>,
}

impl Session {
    pub fn signed_out() -> Self {
        Self {
            kept_address: RefCell::new(None),
            is_unreachable: Default::default(),
        }
    }
}

/// Signed in, so that the pages have a library to show.
impl Default for Session {
    fn default() -> Self {
        Self {
            kept_address: RefCell::new(Some(SERVER_ADDRESS.into())),
            is_unreachable: Default::default(),
        }
    }
}

/// The sample server answers with and without encryption, so that the warning can be seen.
fn host(address: &str) -> &str {
    address.split_once("://").map_or(address, |(_, host)| host)
}

impl OnboardingSource for Sample {
    fn offers(&self) -> Offers {
        Offers {
            compositions: true,
            tags: true,
            playlist_folders: true,
            smart_playlists: true,
            smart_playlist_groups: true,
        }
    }

    fn unreachable(&self) -> Option<Unreachable> {
        self.onboarding.is_unreachable.get().then(|| Unreachable {
            problem: "Your server didn't answer: it is switched off".into(),
            has_downloads: true,
        })
    }

    fn reconnect(&self) -> Reply<'_, ()> {
        Box::pin(async {
            match self.onboarding.is_unreachable.get() {
                true => Err(SourceError("It is still switched off.".into())),
                false => Ok(()),
            }
        })
    }

    fn sync_loves(&self) {}

    fn kept_sign_in(&self) -> Reply<'_, Option<String>> {
        Box::pin(async { Ok(self.onboarding.kept_address.borrow().clone()) })
    }

    fn keep_sign_in(&self, address: &str, _auth: &Auth) {
        *self.onboarding.kept_address.borrow_mut() = Some(address.into());
    }

    fn forget_sign_in(&self) {
        *self.onboarding.kept_address.borrow_mut() = None;
    }

    fn find_servers(&self) -> Reply<'_, Vec<ServerFound>> {
        Box::pin(async {
            Ok(vec![ServerFound {
                name: "Sample server".into(),
                address: SERVER_ADDRESS.into(),
            }])
        })
    }

    fn check_server<'a>(&'a self, address: &'a str) -> Reply<'a, bool> {
        Box::pin(async move {
            if host(address) == host(SERVER_ADDRESS) {
                Ok(true)
            } else {
                Err(SourceError(format!("Nothing answers at {address}.")))
            }
        })
    }

    fn sign_in<'a>(&'a self, _address: &'a str, auth: &'a Auth) -> Reply<'a, ()> {
        Box::pin(async move {
            let refusal = match auth {
                Auth::ApiKey(key) if key == API_KEY => return Ok(()),
                Auth::Password { username, password }
                    if username == USERNAME && password == PASSWORD =>
                {
                    return Ok(());
                }
                Auth::ApiKey(_) => "Invalid API key.",
                Auth::Password { .. } | Auth::None => "Wrong username or password.",
            };
            Err(SourceError(refusal.into()))
        })
    }
}
