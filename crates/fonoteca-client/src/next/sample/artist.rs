//! Invented artist pages: who made the albums of the sample library, what is said about them,
//! their most played songs and their rating.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use opensubsonic::{AlbumID3, ArtistID3, ArtistWithAlbumsID3, Child};
use serde_json::{from_value, json};

use crate::next::sample::tracks::{artist_id, songs_of};
use crate::next::sample::{ALBUMS, COVER_DIRECTORY, Sample, cover_of, sample_albums};
use crate::next::source::artist::{ArtistNotes, ArtistSource, Relations};
use crate::next::source::{Album, Reply, SourceError};
use crate::next::view::artist::Tile;

const BANNER_COUNT: usize = 2;
const TOP_SONGS: usize = 10;
const SIMILAR_ARTISTS: usize = 4;
const BIOGRAPHY_SOURCE: &str = "Last.fm";
/// Which albums of the sample are not plain albums, by their place in it.
const EPS: [usize; 3] = [8, 15, 23];
const SINGLES: [usize; 2] = [18, 25];
const COMPILATIONS: [usize; 2] = [21, 27];

// Name, born, country, biography paragraphs. An artist with no biography has no paragraphs.
type Profile = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
const PROFILES: [Profile; 9] = [
    (
        "Ines Valcourt",
        "1984",
        "France",
        &[
            "A pianist and bandleader who writes in the small hours and records in the morning, \
with whoever is awake.",
            "Her records are quiet on purpose: a few instruments, a room, and no second takes \
unless the first one was wrong.",
            "She has played the same upright piano on every album since her first.",
        ],
    ),
    (
        "The Harbour Lights",
        "2009",
        "United Kingdom",
        &["Four friends from a fishing town who started out playing the pub on the quay."],
    ),
    (
        "Tomas Reyes Quartet",
        "2011",
        "Spain",
        &[
            "A jazz quartet built around a double bass that is older than any of its players.",
            "They tour most of the year and record in two days, live, with the doors open.",
        ],
    ),
    (
        "Mara Eklund",
        "1991",
        "Sweden",
        &["A singer and songwriter who builds her songs from field recordings of her own street."],
    ),
    ("Ferro & Vale", "2007", "Portugal", &[]),
    (
        "Oskar Brandt",
        "1988",
        "Germany",
        &[
            "Makes electronic music from the sounds of machines that were meant to be silent.",
            "Each record starts as a single recording of a room and is taken apart from there.",
        ],
    ),
    (
        "Wren Callaway",
        "1995",
        "Ireland",
        &["Writes folk songs about maps, weather and the people who read them."],
    ),
    (
        "Lyra Voss",
        "1990",
        "Canada",
        &[
            "A rock singer with a voice like a slammed door and a gift for the quiet verse before it.",
            "Her band has changed three times and her songs have not.",
        ],
    ),
    (
        "Northern Chamber Orchestra",
        "1962",
        "Norway",
        &[
            "A chamber orchestra of thirty players that plays the classics in the hall where it was founded.",
        ],
    ),
];

/// The stars the sample listener gave, which the artist page changes.
#[derive(Default)]
pub struct Rated(RefCell<HashMap<String, u8>>);

fn profile_of(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| artist_id(profile.0) == id)
}

fn release_types(index: usize) -> Vec<String> {
    let kinds: &[&str] = if COMPILATIONS.contains(&index) {
        &["album", "compilation"]
    } else if SINGLES.contains(&index) {
        &["single"]
    } else if EPS.contains(&index) {
        &["ep"]
    } else {
        &["album"]
    };
    kinds.iter().map(|kind| (*kind).to_owned()).collect()
}

fn artist_of(name: &str, albums: usize) -> ArtistID3 {
    let first = sample_albums()
        .iter()
        .position(|album| album.artist == name)
        .unwrap_or_default();
    from_value(json!({
        "id": artist_id(name), "name": name, "albumCount": albums,
        "coverArt": cover_of(first).display().to_string(),
        "bannerArt": format!("{COVER_DIRECTORY}/banner-{}.svg", first % BANNER_COUNT + 1),
    }))
    .expect("a sample artist has what an artist needs")
}

pub(super) fn album_of(album: &Album, index: usize) -> AlbumID3 {
    let kinds = release_types(index);
    from_value(json!({
        "id": album.id, "name": album.title, "artist": album.artist,
        "artistId": artist_id(&album.artist),
        "artists": [{ "id": artist_id(&album.artist), "name": album.artist }],
        "coverArt": cover_of(index).display().to_string(),
        "songCount": 8, "duration": 1800, "created": format!("2026-01-{:02}T09:00:00Z", index % 28 + 1),
        "year": album.year, "genre": album.genre, "playCount": album.plays,
        "isCompilation": kinds.iter().any(|kind| kind == "compilation"),
        "releaseTypes": kinds,
    }))
    .expect("a sample album has what an album needs")
}

pub(super) fn artists() -> Vec<ArtistID3> {
    let mut names: Vec<&str> = ALBUMS.iter().map(|album| album.1).collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let albums = ALBUMS.iter().filter(|album| album.1 == name).count();
            artist_of(name, albums)
        })
        .collect()
}

fn artist_named(id: &str) -> Result<ArtistID3, SourceError> {
    artists()
        .into_iter()
        .find(|artist| artist.id == id)
        .ok_or_else(|| SourceError(format!("No artist {id}.")))
}

impl ArtistSource for Sample {
    fn artist_plays(&self) -> Reply<'_, HashMap<String, i64>> {
        Box::pin(async {
            let mut plays = HashMap::new();
            for album in sample_albums() {
                *plays.entry(artist_id(&album.artist)).or_default() += i64::from(album.plays);
            }
            Ok(plays)
        })
    }

    fn artists(&self) -> Reply<'_, Vec<ArtistID3>> {
        Box::pin(async { Ok(artists()) })
    }

    fn artist<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistWithAlbumsID3> {
        Box::pin(async move {
            let artist = artist_named(id)?;
            let album = sample_albums()
                .iter()
                .enumerate()
                .filter(|(_, album)| artist_id(&album.artist) == id)
                .map(|(index, album)| album_of(album, index))
                .collect();
            Ok(ArtistWithAlbumsID3 { artist, album })
        })
    }

    /// Invented: each sample artist is a band of two, and the first album of the library covers
    /// their songs.
    fn artist_relations<'a>(&'a self, id: &'a str) -> Reply<'a, Relations> {
        Box::pin(async move {
            artist_named(id)?;
            let member = |name: &str, detail: &str| Tile {
                id: String::new(),
                title: name.into(),
                detail: detail.into(),
                cover: PathBuf::new(),
            };
            Ok(Relations {
                members: vec![
                    member("Mara Lindqvist", "since 1992 \u{b7} voice"),
                    member("Teo Brandt", "1992-98 \u{b7} drums"),
                ],
                ..Relations::default()
            })
        })
    }

    fn artist_notes<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistNotes> {
        Box::pin(async move {
            let artist = artist_named(id)?;
            let profile = profile_of(id);
            let genre_of = |name: &str| {
                ALBUMS
                    .iter()
                    .find(|album| album.1 == name)
                    .map(|album| album.3)
            };
            let own_genre = genre_of(&artist.name);
            let similar = artists()
                .into_iter()
                .filter(|other| other.id != id && genre_of(&other.name) == own_genre)
                .take(SIMILAR_ARTISTS)
                .collect();
            let biography = profile.map_or(String::new(), |profile| profile.3.join("\n"));
            Ok(ArtistNotes {
                source: if biography.is_empty() {
                    String::new()
                } else {
                    BIOGRAPHY_SOURCE.into()
                },
                biography,
                source_url: String::new(),
                born: profile
                    .map(|profile| profile.1.to_owned())
                    .unwrap_or_default(),
                country: profile
                    .map(|profile| profile.2.to_owned())
                    .unwrap_or_default(),
                similar,
                rating: self.artist.0.borrow().get(id).copied().unwrap_or(0),
            })
        })
    }

    fn top_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let mut songs: Vec<Child> = sample_albums()
                .iter()
                .enumerate()
                .filter(|(_, album)| artist_id(&album.artist) == id)
                .flat_map(|(index, album)| songs_of(album, index))
                .collect();
            songs.sort_by_key(|song| std::cmp::Reverse(song.play_count));
            songs.truncate(TOP_SONGS);
            self.tracks.mark(&mut songs);
            Ok(songs)
        })
    }

    fn rate_artist<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()> {
        Box::pin(async move {
            let mut rated = self.artist.0.borrow_mut();
            match stars {
                0 => rated.remove(id),
                stars => rated.insert(id.to_owned(), stars),
            };
            Ok(())
        })
    }
}
