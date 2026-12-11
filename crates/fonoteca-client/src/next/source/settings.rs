//! What the settings and account pages read and change.

use opensubsonic::{ScanStatus, User};

use crate::next::source::Reply;
use crate::offline::Summary;
use crate::prefs::Prefs;

/// A sound device a preset can be linked to.
#[derive(Clone, PartialEq, Debug)]
pub struct SoundDevice {
    pub key: String,
    pub name: String,
}

/// Who is signed in, and where.
pub struct AccountInfo {
    pub server_name: String,
    pub server_address: String,
    pub user: User,
    pub listenbrainz_user: Option<String>,
    /// A sentence on where the sign-in is kept.
    pub sign_in_kept: String,
}

pub trait SettingsSource {
    fn preferences(&self) -> Prefs;
    fn keep_preferences(&self, preferences: &Prefs);
    /// The sound devices there are now.
    fn sound_devices(&self) -> Vec<SoundDevice>;
    fn account(&self) -> Reply<'_, AccountInfo>;
    fn scan_status(&self) -> Reply<'_, ScanStatus>;
    fn start_scan(&self) -> Reply<'_, ScanStatus>;
    fn download_summary(&self) -> Reply<'_, Summary>;
    /// False when ListenBrainz does not accept the token.
    fn connect_listenbrainz<'a>(&'a self, token: &'a str) -> Reply<'a, bool>;
    fn forget_listenbrainz(&self) -> Reply<'_, ()>;
    /// Answers with what to tell the person.
    fn change_password<'a>(&'a self, password: &'a str) -> Reply<'a, String>;
}
