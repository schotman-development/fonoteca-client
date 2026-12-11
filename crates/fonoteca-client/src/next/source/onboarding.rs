//! Finding a server, signing in to it, and what is kept of that.

use opensubsonic::Auth;

use crate::next::source::Reply;

/// A server that answered on the network.
pub struct ServerFound {
    pub name: String,
    pub address: String,
}

pub trait OnboardingSource {
    /// The address of the sign-in kept from an earlier run, if there is one.
    fn kept_sign_in(&self) -> Reply<'_, Option<String>>;
    /// Keeps the sign-in for the next run. `auth` holds a secret: it belongs in the platform's
    /// secret store, never in a plain file.
    fn keep_sign_in(&self, address: &str, auth: &Auth);
    fn forget_sign_in(&self);
    fn find_servers(&self) -> Reply<'_, Vec<ServerFound>>;
    /// An error when no music server answers at the address.
    fn check_server<'a>(&'a self, address: &'a str) -> Reply<'a, ()>;
    /// An error, in the server's words, when it refuses.
    fn sign_in<'a>(&'a self, address: &'a str, auth: &'a Auth) -> Reply<'a, ()>;
}
