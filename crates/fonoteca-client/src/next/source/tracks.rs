//! Every song of the library, and loving one.

use opensubsonic::Child;

use crate::next::source::Reply;

pub trait TracksSource {
    /// Every song, in the server's order.
    fn tracks(&self) -> Reply<'_, Vec<Child>>;
    /// Loves a song, or takes the love back.
    fn set_track_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()>;
}
