//! Search without a window: what of the server's answer and the app's own lists the words show.

use opensubsonic::{AlbumID3, ArtistID3, Child, Composer, Composition, SearchResult3};

use crate::browse::{SHELF, count, duration, filtered, song_names};
use crate::next::source::search::PlaylistSummary;
use crate::next::view::tile::Tile;

/// What was found. The server searched its artists, albums and songs itself; the other lists are
/// whole, and `build` picks from them.
#[derive(Default)]
pub struct Found {
    pub server: Option<SearchResult3>,
    pub composers: Vec<Composer>,
    pub compositions: Vec<Composition>,
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(PartialEq, Debug)]
pub struct Track {
    pub title: String,
    pub artists: String,
    pub length: String,
    pub cover: String,
    pub is_loved: bool,
}

#[derive(PartialEq, Debug)]
pub struct Work {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub cover: String,
    pub is_loved: bool,
}

#[derive(Default, PartialEq, Debug)]
pub struct Shown {
    pub artists: Vec<Tile>,
    pub albums: Vec<Tile>,
    pub tracks: Vec<Track>,
    pub composers: Vec<Tile>,
    pub compositions: Vec<Work>,
    pub playlists: Vec<Tile>,
}

/// The places in `items` whose name has every word of `query` start one of its words.
pub fn named<T>(items: &[T], query: &str, name: impl Fn(&T) -> String) -> Vec<usize> {
    let mut places = filtered(items, query, name);
    places.truncate(SHELF);
    places
}

pub fn build(found: &Found, query: &str) -> Shown {
    let server = found.server.as_ref();
    Shown {
        artists: server.map_or_else(Vec::new, |server| {
            server.artist.iter().map(artist_tile).collect()
        }),
        albums: server.map_or_else(Vec::new, |server| {
            server.album.iter().map(album_tile).collect()
        }),
        tracks: server.map_or_else(Vec::new, |server| server.song.iter().map(track).collect()),
        composers: named(&found.composers, query, |composer| composer.name.clone())
            .into_iter()
            .map(|at| composer_tile(&found.composers[at]))
            .collect(),
        compositions: named(&found.compositions, query, |piece| {
            format!("{} {}", piece.name, composer_of(piece))
        })
        .into_iter()
        .map(|at| work(&found.compositions[at]))
        .collect(),
        playlists: named(&found.playlists, query, |playlist| playlist.name.clone())
            .into_iter()
            .map(|at| playlist_tile(&found.playlists[at]))
            .collect(),
    }
}

fn artist_tile(artist: &ArtistID3) -> Tile {
    Tile {
        id: artist.id.clone(),
        title: artist.name.clone(),
        cover: artist.cover_art.as_deref().unwrap_or_default().into(),
        ..Tile::default()
    }
}

fn composer_tile(composer: &Composer) -> Tile {
    Tile {
        id: composer.id.clone(),
        title: composer.name.clone(),
        cover: composer.cover_art.as_deref().unwrap_or_default().into(),
        ..Tile::default()
    }
}

fn album_tile(album: &AlbumID3) -> Tile {
    Tile {
        id: album.id.clone(),
        title: album.name.clone(),
        detail: album.artist.clone().unwrap_or_default(),
        cover: album.cover_art.as_deref().unwrap_or_default().into(),
        ..Tile::default()
    }
}

fn playlist_tile(playlist: &PlaylistSummary) -> Tile {
    Tile {
        id: playlist.id.clone(),
        title: playlist.name.clone(),
        detail: count(playlist.song_count, "song", "songs"),
        mosaic: playlist.covers.clone(),
        ..Tile::default()
    }
}

fn track(song: &Child) -> Track {
    let artists: Vec<_> = song_names(song)
        .into_iter()
        .map(|name| name.label)
        .collect();
    Track {
        title: song.title.clone(),
        artists: artists.join(", "),
        length: song.duration.map(duration).unwrap_or_default(),
        cover: song.cover_art.clone().unwrap_or_default(),
        is_loved: song.starred.is_some(),
    }
}

fn composer_of(piece: &Composition) -> &str {
    piece
        .composers
        .first()
        .map_or("", |composer| composer.name.as_str())
}

fn work(piece: &Composition) -> Work {
    let performances = piece
        .album_count
        .and_then(|albums| usize::try_from(albums).ok())
        .map(|albums| count(albums, "performance", "performances"));
    let detail: Vec<_> = [Some(composer_of(piece).to_owned()), performances]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
    Work {
        id: piece.id.clone(),
        title: piece.name.clone(),
        detail: detail.join(" · "),
        cover: piece.cover_art.clone().unwrap_or_default(),
        is_loved: piece.starred.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn found() -> Found {
        Found {
            server: None,
            composers: vec![
                from_value(json!({ "id": "c1", "name": "Johannes Brahms" })).unwrap(),
                from_value(json!({ "id": "c2", "name": "Clara Schumann" })).unwrap(),
            ],
            compositions: vec![
                from_value(json!({
                    "id": "w1", "name": "Sinfonie Nr. 1", "albumCount": 2,
                    "composers": [{ "id": "c1", "name": "Johannes Brahms" }],
                }))
                .unwrap(),
            ],
            playlists: vec![PlaylistSummary {
                id: "evenings".into(),
                name: "Brahms evenings".into(),
                song_count: 1,
                covers: Vec::new(),
            }],
        }
    }

    #[test]
    fn words_pick_from_the_apps_own_lists() {
        let shown = build(&found(), "brah");
        assert_eq!(shown.composers.len(), 1);
        assert_eq!(shown.composers[0].id, "c1");
        assert_eq!(shown.playlists[0].detail, "1 song");
        assert_eq!(
            shown.compositions[0].detail,
            "Johannes Brahms · 2 performances"
        );
    }

    #[test]
    fn words_nothing_has_show_nothing() {
        assert_eq!(build(&found(), "zydeco"), Shown::default());
    }

    #[test]
    fn a_track_says_its_artists_length_and_love() {
        let song: Child = from_value(json!({
            "id": "s", "title": "Adagio", "artist": "Hilary Hahn", "duration": 571,
            "starred": "2026-01-01T00:00:00Z", "isDir": false,
        }))
        .unwrap();
        let track = track(&song);
        assert_eq!(
            (track.artists.as_str(), track.length.as_str()),
            ("Hilary Hahn", "9:31")
        );
        assert!(track.is_loved);
    }
}
