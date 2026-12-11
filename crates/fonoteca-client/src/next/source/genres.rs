//! The genres of the library, and what one genre's page holds.

use std::path::PathBuf;

use opensubsonic::Genre;

use crate::next::source::{Album, Reply};
use crate::radio::Station;

#[derive(Clone, Debug)]
pub struct GenreEntry {
    pub genre: Genre,
    pub cover: PathBuf,
}

pub trait GenreSource {
    /// Every genre, those under another one too.
    fn genres(&self) -> Reply<'_, Vec<GenreEntry>>;
    /// The albums that carry the genre or one under it.
    fn genre_albums<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Album>>;
    /// The popular radio stations of the genre.
    fn genre_stations<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Station>>;
}
