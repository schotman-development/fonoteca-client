//! Turns the cover ids in what the server answered into the paths of files, and fetches the files:
//! the pages draw pictures from paths.

use opensubsonic::{AlbumID3, ArtistID3, Child, Composer};

use crate::next::server::covers::Covers;

pub struct Pictures<'a> {
    covers: &'a Covers,
    wanted: Vec<String>,
}

impl<'a> Pictures<'a> {
    pub fn new(covers: &'a Covers) -> Self {
        Self {
            covers,
            wanted: Vec::new(),
        }
    }

    pub fn cover(&mut self, cover_art: &mut Option<String>) {
        self.wanted.extend(self.covers.localize(cover_art));
    }

    pub fn song(&mut self, song: &mut Child) {
        self.cover(&mut song.cover_art);
    }

    pub fn album(&mut self, album: &mut AlbumID3) {
        self.cover(&mut album.cover_art);
    }

    pub fn artist(&mut self, artist: &mut ArtistID3) {
        self.cover(&mut artist.cover_art);
        self.cover(&mut artist.banner_art);
    }

    pub fn composer(&mut self, composer: &mut Composer) {
        self.cover(&mut composer.cover_art);
    }

    /// Fetches the pictures of everything handed over that is not kept yet.
    pub async fn keep(self) {
        self.covers.keep(self.wanted).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::{covers, fixture};
    use opensubsonic::{ArtistsID3, SearchResult3};

    #[test]
    fn the_covers_of_what_was_found_become_files_and_are_wanted_once_each() {
        let mut found: SearchResult3 = fixture("searchSongs.json", "searchResult3");
        let covers = covers();
        let mut pictures = Pictures::new(&covers);
        found.song.iter_mut().for_each(|song| pictures.song(song));
        assert!(!found.song.is_empty());
        assert_eq!(
            pictures.wanted.len(),
            found
                .song
                .iter()
                .filter(|song| song.cover_art.is_some())
                .count()
        );
        assert!(
            found
                .song
                .iter()
                .filter_map(|song| song.cover_art.as_deref())
                .all(|path| path.ends_with(".png"))
        );
    }

    #[test]
    fn an_artist_has_a_cover_and_a_banner_localized() {
        let index: ArtistsID3 = fixture("getArtists.json", "artists");
        let mut artist = index
            .index
            .into_iter()
            .flat_map(|letter| letter.artist)
            .next()
            .unwrap();
        artist.banner_art = Some("banner-1".into());
        let covers = covers();
        let mut pictures = Pictures::new(&covers);
        pictures.artist(&mut artist);
        assert_eq!(
            artist.banner_art,
            Some(covers.path_of("banner-1").display().to_string())
        );
    }
}
