//! Keeps the [`Account`]'s login, the account's server and the
//! [`ListenBrainz`] token, each in an entry of its own, in the OS secret
//! store: the Keychain on macOS, the
//! Secret Service (GNOME Keyring, KWallet, KeePassXC) on Linux, and on Android
//! the app's preferences, encrypted with a key in the Keystore. It is never
//! written anywhere else, so without a secret store nothing is saved. The
//! server and the token are apart from the login so that signing out or in
//! as someone else leaves them as they are.
//!
//! The browser preview has no secret store and keeps both, unencrypted, in
//! the page's localStorage, the account until sign out and the token until
//! it is removed. A cookie would hand them to the dev server with every
//! request.

use std::fmt;
use std::sync::Mutex;

use crate::{Account, ListenBrainz};

/// What to tell the user where nothing keeps secrets. It says what is used
/// until the app quits, and what to run to keep it.
pub const UNAVAILABLE_NOTE: &str = "Nothing on this computer keeps secrets (no Secret Service is running), so the sign-in and the ListenBrainz token can't be remembered. They are used until you quit. To keep them, run GNOME Keyring, KWallet or KeePassXC (with its Secret Service integration on).";

/// Why the secret store did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// No Secret Service runs or can be started, so nothing can be kept here.
    /// A locked store or a cancelled unlock prompt is not this: the store is
    /// there and may answer next time.
    Unavailable,
    Failed(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Unavailable => f.write_str("no Secret Service is running."),
            StoreError::Failed(reason) => f.write_str(reason),
        }
    }
}

#[cfg(not(target_family = "wasm"))]
use native as backend;
#[cfg(not(target_family = "wasm"))]
pub use native::*;

#[cfg(target_family = "wasm")]
use browser as backend;
#[cfg(target_family = "wasm")]
pub use browser::*;

/// The token of a ListenBrainz that was connected where no Secret Service
/// runs. It lives in memory until the app quits and is never written
/// anywhere.
static LISTENBRAINZ_FOR_THE_SESSION: Mutex<Option<ListenBrainz>> = Mutex::new(None);

pub fn keep_listenbrainz_for_the_session(listenbrainz: ListenBrainz) {
    *LISTENBRAINZ_FOR_THE_SESSION.lock().unwrap() = Some(listenbrainz);
}

/// The token kept for the session, else the saved one, if there is one and
/// the store hands it out.
pub async fn load_listenbrainz() -> Option<ListenBrainz> {
    let for_the_session = LISTENBRAINZ_FOR_THE_SESSION.lock().unwrap().clone();
    match for_the_session {
        Some(listenbrainz) => Some(listenbrainz),
        None => backend::load_listenbrainz().await,
    }
}

/// Forgets the token, the one kept for the session too. With no Secret
/// Service there is nothing saved to forget.
pub async fn forget_listenbrainz() -> Result<(), StoreError> {
    *LISTENBRAINZ_FOR_THE_SESSION.lock().unwrap() = None;
    match backend::forget_listenbrainz().await {
        Err(StoreError::Unavailable) => Ok(()),
        forgotten => forgotten,
    }
}

#[cfg(not(target_family = "wasm"))]
mod native {
    use std::sync::OnceLock;

    use keyring_core::Entry;
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::{Account, ListenBrainz, StoreError};

    pub const PLACE: &str = "your system's secret store";

    const ACCOUNT: &str = "account";
    const SERVER: &str = "server";
    const LISTENBRAINZ: &str = "listenbrainz";

    /// D-Bus's words for nothing owning, or being able to start, the name
    /// of the Secret Service.
    const MISSING_SERVICE: [&str; 2] = ["ServiceUnknown", "NameHasNoOwner"];

    pub(super) fn classify(error: &keyring_core::Error) -> StoreError {
        match error {
            keyring_core::Error::PlatformFailure(cause)
                if MISSING_SERVICE
                    .iter()
                    .any(|name| cause.to_string().contains(name)) =>
            {
                StoreError::Unavailable
            }
            other => StoreError::Failed(other.to_string()),
        }
    }

    fn entry(name: &str) -> Result<Entry, StoreError> {
        static STORE: OnceLock<Result<(), StoreError>> = OnceLock::new();
        STORE
            .get_or_init(|| {
                #[cfg(test)]
                let store = keyring_core::mock::Store::new();
                #[cfg(all(not(test), target_os = "linux"))]
                let store = zbus_secret_service_keyring_store::Store::new();
                #[cfg(all(not(test), target_os = "macos"))]
                let store = apple_native_keyring_store::keychain::Store::new();
                #[cfg(all(not(test), target_os = "android"))]
                let store = android_native_keyring_store::Store::new();
                store
                    .map(|store| keyring_core::set_default_store(store))
                    .map_err(|e| classify(&e))
            })
            .clone()?;
        Entry::new("fonoteca-client", name).map_err(|e| classify(&e))
    }

    /// Whether a Secret Service answers. A locked one does; the first thing
    /// that needs it will ask to unlock it.
    pub async fn is_available() -> bool {
        let asked = off_the_ui_thread(|| {
            let found = entry(SERVER)?.get_password();
            found.map(drop).map_err(|e| classify(&e))
        })
        .await;
        asked != Err(StoreError::Unavailable)
    }

    /// The saved account, if there is one and the store hands it out.
    pub async fn load() -> Option<Account> {
        let mut account: Account = read(ACCOUNT).await?;
        if account.server.is_empty() {
            account.server = load_server().await?;
        }
        Some(account)
    }

    pub async fn save(account: Account) -> Result<(), StoreError> {
        save_server(account.server.clone()).await?;
        write(ACCOUNT, account).await
    }

    /// Forgets the login only; the server stays.
    pub async fn forget() -> Result<(), StoreError> {
        remove(ACCOUNT).await
    }

    pub async fn load_server() -> Option<String> {
        read(SERVER).await
    }

    pub async fn save_server(server: String) -> Result<(), StoreError> {
        write(SERVER, server).await
    }

    pub async fn forget_server() -> Result<(), StoreError> {
        remove(SERVER).await
    }

    /// The saved token, if there is one and the store hands it out.
    pub async fn load_listenbrainz() -> Option<ListenBrainz> {
        read(LISTENBRAINZ).await
    }

    pub async fn save_listenbrainz(listenbrainz: ListenBrainz) -> Result<(), StoreError> {
        write(LISTENBRAINZ, listenbrainz).await
    }

    pub async fn forget_listenbrainz() -> Result<(), StoreError> {
        remove(LISTENBRAINZ).await
    }

    /// Makes the next call on the ListenBrainz entry fail as `error`.
    #[cfg(test)]
    pub fn fail_next_listenbrainz_call(error: keyring_core::Error) {
        let entry = entry(LISTENBRAINZ).expect("the mock store");
        let mock: &keyring_core::mock::Cred = entry.as_any().downcast_ref().expect("a mock entry");
        mock.set_error(error);
    }

    async fn read<T: DeserializeOwned + Send + 'static>(name: &'static str) -> Option<T> {
        off_the_ui_thread(move || {
            let json = entry(name)?.get_password().map_err(|e| classify(&e))?;
            serde_json::from_str(&json).map_err(|e| StoreError::Failed(e.to_string()))
        })
        .await
        .ok()
    }

    async fn write<T: Serialize + Send + 'static>(
        name: &'static str,
        value: T,
    ) -> Result<(), StoreError> {
        off_the_ui_thread(move || {
            let json =
                serde_json::to_string(&value).map_err(|e| StoreError::Failed(e.to_string()))?;
            entry(name)?.set_password(&json).map_err(|e| classify(&e))
        })
        .await
    }

    async fn remove(name: &'static str) -> Result<(), StoreError> {
        off_the_ui_thread(move || match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(classify(&e)),
        })
        .await
    }

    /// The store can wait on an unlock prompt, which must not freeze the window.
    async fn off_the_ui_thread<T: Send + 'static>(
        work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|e| StoreError::Failed(e.to_string()))?
    }
}

#[cfg(target_family = "wasm")]
mod browser {
    use serde::Serialize;
    use serde::de::DeserializeOwned;
    use web_sys::Storage;

    use super::{Account, ListenBrainz, StoreError};

    pub const PLACE: &str = "this browser";

    const ACCOUNT: &str = "fonoteca-client.account";
    const SERVER: &str = "fonoteca-client.server";
    const LISTENBRAINZ: &str = "fonoteca-client.listenbrainz";

    fn storage() -> Result<Storage, StoreError> {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .ok_or_else(|| StoreError::Failed("this browser blocks site storage.".into()))
    }

    /// The browser's storage is there to be used, blocked or not; the
    /// secret store's note does not apply.
    pub async fn is_available() -> bool {
        true
    }

    pub async fn load() -> Option<Account> {
        let mut account: Account = read(ACCOUNT)?;
        if account.server.is_empty() {
            account.server = load_server().await?;
        }
        Some(account)
    }

    pub async fn save(account: Account) -> Result<(), StoreError> {
        save_server(account.server.clone()).await?;
        write(ACCOUNT, &account)
    }

    /// Forgets the login only; the server stays.
    pub async fn forget() -> Result<(), StoreError> {
        remove(ACCOUNT)
    }

    pub async fn load_server() -> Option<String> {
        read(SERVER)
    }

    pub async fn save_server(server: String) -> Result<(), StoreError> {
        write(SERVER, &server)
    }

    pub async fn forget_server() -> Result<(), StoreError> {
        remove(SERVER)
    }

    pub async fn load_listenbrainz() -> Option<ListenBrainz> {
        read(LISTENBRAINZ)
    }

    pub async fn save_listenbrainz(listenbrainz: ListenBrainz) -> Result<(), StoreError> {
        write(LISTENBRAINZ, &listenbrainz)
    }

    pub async fn forget_listenbrainz() -> Result<(), StoreError> {
        remove(LISTENBRAINZ)
    }

    fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
        let json = storage().ok()?.get_item(key).ok()??;
        serde_json::from_str(&json).ok()
    }

    fn write<T: Serialize>(key: &str, value: &T) -> Result<(), StoreError> {
        let json = serde_json::to_string(value).map_err(|e| StoreError::Failed(e.to_string()))?;
        storage()?
            .set_item(key, &json)
            .map_err(|_| StoreError::Failed("the browser refused to store it.".into()))
    }

    fn remove(key: &str) -> Result<(), StoreError> {
        // Without storage nothing was saved.
        let Ok(storage) = storage() else {
            return Ok(());
        };
        storage
            .remove_item(key)
            .map_err(|_| StoreError::Failed("the browser refused to remove it.".into()))
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    fn platform_failure(text: &str) -> keyring_core::Error {
        keyring_core::Error::PlatformFailure(std::io::Error::other(text.to_owned()).into())
    }

    #[test]
    fn a_missing_secret_service_is_unavailable() {
        for name in ["ServiceUnknown", "NameHasNoOwner"] {
            let error = platform_failure(&format!("zbus error: org.freedesktop.DBus.Error.{name}"));
            assert_eq!(native::classify(&error), StoreError::Unavailable);
        }
    }

    #[test]
    fn a_locked_store_or_a_cancelled_prompt_is_not_unavailable() {
        let cause = || std::io::Error::other("ServiceUnknown in the words of a prompt");
        let refused = keyring_core::Error::NoStorageAccess(cause().into());
        assert!(matches!(native::classify(&refused), StoreError::Failed(_)));
        let other = platform_failure("org.freedesktop.Secret.Error.IsLocked");
        assert!(matches!(native::classify(&other), StoreError::Failed(_)));
    }
}
