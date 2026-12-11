//! Searching the sample library as a server's search3 would, and its playlists and directory.

use opensubsonic::SearchResult3;
use radiobrowser::Station;

use crate::browse::{SHELF, filtered, song_text};
use crate::next::sample::artist::{album_of, artists};
use crate::next::sample::playlists::playlist_id;
use crate::next::sample::radio::directory_named;
use crate::next::sample::tracks::songs_of;
use crate::next::sample::{PLAYLISTS, Sample, cover_of, sample_albums};
use crate::next::source::Reply;
use crate::next::source::search::{PlaylistSummary, SearchSource};

const MOSAIC_COVERS: usize = 4;

/// The first of `items` whose text has every word of `query` start one of its words.
fn matching<T: Clone>(items: &[T], query: &str, text: impl Fn(&T) -> String) -> Vec<T> {
    filtered(items, query, text)
        .into_iter()
        .take(SHELF)
        .map(|at| items[at].clone())
        .collect()
}

impl SearchSource for Sample {
    fn search<'a>(&'a self, query: &'a str) -> Reply<'a, SearchResult3> {
        Box::pin(async move {
            let albums: Vec<_> = sample_albums()
                .iter()
                .enumerate()
                .map(|(index, album)| album_of(album, index))
                .collect();
            let songs: Vec<_> = sample_albums()
                .iter()
                .enumerate()
                .flat_map(|(index, album)| songs_of(album, index))
                .collect();
            let mut song = matching(&songs, query, song_text);
            self.tracks.mark(&mut song);
            Ok(SearchResult3 {
                artist: matching(&artists(), query, |artist| artist.name.clone()),
                album: matching(&albums, query, |album| {
                    format!("{} {}", album.name, album.artist.as_deref().unwrap_or(""))
                }),
                song,
            })
        })
    }

    fn playlist_summaries(&self) -> Reply<'_, Vec<PlaylistSummary>> {
        Box::pin(async {
            Ok(PLAYLISTS
                .iter()
                .enumerate()
                .map(|(index, name)| PlaylistSummary {
                    id: playlist_id(index),
                    name: (*name).into(),
                    song_count: 12 + 7 * index,
                    covers: (index..index + MOSAIC_COVERS).map(cover_of).collect(),
                })
                .collect())
        })
    }

    fn stations_named<'a>(&'a self, query: &'a str) -> Reply<'a, Vec<Station>> {
        Box::pin(async move { Ok(directory_named(query)) })
    }
}
