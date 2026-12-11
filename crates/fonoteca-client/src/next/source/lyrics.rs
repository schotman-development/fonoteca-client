//! Where the words of a song come from.

use opensubsonic::{Child, LyricsList};

use crate::next::source::Reply;

pub trait LyricsSource {
    /// Empty for a song without lyrics.
    fn lyrics<'a>(&'a self, song: &'a Child) -> Reply<'a, LyricsList>;
}
