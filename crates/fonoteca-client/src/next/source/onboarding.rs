//! Finding a server, signing in to it, and what is kept of that.

use opensubsonic::Auth;

use crate::next::source::Reply;

/// A server that answered on the network.
pub struct ServerFound {
    pub name: String,
    pub address: String,
}

/// What the server has beyond what every server has: the rest is hidden.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Offers {
    pub compositions: bool,
    pub tags: bool,
    pub playlist_folders: bool,
    pub smart_playlists: bool,
    /// Whether the smart playlists take rules in groups.
    pub smart_playlist_groups: bool,
}

/// The server didn't answer the sign-in kept: what this device holds is shown.
pub struct Unreachable {
    pub problem: String,
    pub has_downloads: bool,
}

pub trait OnboardingSource {
    fn offers(&self) -> Offers;
    /// None while the server answers.
    fn unreachable(&self) -> Option<Unreachable>;
    /// Signs in again after the server didn't answer.
    fn reconnect(&self) -> Reply<'_, ()>;
    /// Brings the hearts and ListenBrainz's loves in step, when there is a token.
    fn sync_loves(&self);
    /// The address of the sign-in kept from an earlier run, if there is one.
    fn kept_sign_in(&self) -> Reply<'_, Option<String>>;
    /// Keeps the sign-in for the next run. `auth` holds a secret: it belongs in the platform's
    /// secret store, never in a plain file.
    fn keep_sign_in(&self, address: &str, auth: &Auth);
    fn forget_sign_in(&self);
    /// Has the next reads ask the server rather than show what was kept.
    fn expect_fresh(&self) {}
    fn find_servers(&self) -> Reply<'_, Vec<ServerFound>>;
    /// Whether the server takes API keys. An error when no music server answers at the address.
    fn check_server<'a>(&'a self, address: &'a str) -> Reply<'a, bool>;
    /// An error, in the server's words, when it refuses.
    fn sign_in<'a>(&'a self, address: &'a str, auth: &'a Auth) -> Reply<'a, ()>;
}
