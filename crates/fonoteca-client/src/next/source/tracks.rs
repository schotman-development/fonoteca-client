//! Every song of the library, and loving one.

use opensubsonic::Child;

use crate::next::source::Reply;

pub trait TracksSource {
    /// Every song, in the server's order.
    fn tracks(&self) -> Reply<'_, Vec<Child>>;
    /// The songs from the one at `from` on, as many as one request brings; none past the end.
    fn tracks_from(&self, from: usize) -> Reply<'_, Vec<Child>> {
        Box::pin(async move {
            let mut songs = self.tracks().await?;
            Ok(songs.split_off(from.min(songs.len())))
        })
    }
    /// Loves a song, or takes the love back.
    fn set_track_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()>;
}
