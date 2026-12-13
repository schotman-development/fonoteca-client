//! The answer of every method of the server source that nobody has built yet.

use crate::next::source::{Reply, SourceError};

/// `what` is a phrase in lower case, such as "the playlists".
pub fn not_built<'a, Answer: 'a>(what: &'static str) -> Reply<'a, Answer> {
    Box::pin(async move { Err(SourceError(format!("Not built yet for a server: {what}."))) })
}
