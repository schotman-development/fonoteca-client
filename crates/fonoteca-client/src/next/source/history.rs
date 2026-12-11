//! What the person has played.

use opensubsonic::Child;

use crate::next::source::Reply;

#[derive(Clone, Debug)]
pub struct Listen {
    pub song: Child,
    /// Seconds since 1970.
    pub listened_at: i64,
    /// False for a listen from elsewhere of a song the library does not hold.
    pub in_library: bool,
}

pub trait HistorySource {
    /// Every listen, the latest first.
    fn history(&self) -> Reply<'_, Vec<Listen>>;
}
