//! Invented genres over the sample albums, some of them under another.

use crate::next::sample::{Sample, cover_of, sample_albums};
use crate::next::source::genres::{GenreEntry, GenreSource};
use crate::next::source::{Album, Reply};
use crate::radio::Station;

/// Name, the genre it is under, the artist whose albums of that genre are in it, and what it is.
/// A genre with others under it says nothing about itself, as the design draws it.
const GENRES: [(&str, &str, &str, &str); 12] = [
    ("Jazz", "", "", ""),
    ("Indie", "", "", ""),
    ("Folk", "", "", ""),
    ("Rock", "", "", ""),
    ("Electronic", "", "", ""),
    (
        "Fado",
        "",
        "",
        "Fado is a song of Lisbon, sung to the Portuguese guitar. It dwells on longing, the sea and the life of the city's old quarters.",
    ),
    (
        "Classical",
        "",
        "",
        "The written music of the European tradition and what grew from it, performed from a score.",
    ),
    (
        "Cool Jazz",
        "Jazz",
        "Ines Valcourt",
        "A restrained, lightly swinging jazz that came up around 1950, played with a soft attack, \
         little vibrato and arrangements closer to chamber music than to the dance band, by \
         players who came out of the big bands and wanted the room to be heard one at a time, \
         with a liking for counterpoint, odd instruments and long, even lines.",
    ),
    (
        "Modal Jazz",
        "Jazz",
        "Tomas Reyes Quartet",
        "Jazz that improvises over modes instead of chord changes.",
    ),
    (
        "Indie Folk",
        "Folk",
        "Wren Callaway",
        "Folk songs recorded with the means and the manner of independent rock.",
    ),
    (
        "Dream Pop",
        "Indie",
        "The Harbour Lights",
        "Hazy, reverberant pop where the voice sits among the guitars.",
    ),
    (
        "Ambient",
        "Electronic",
        "Oskar Brandt",
        "Slow electronic music made for texture more than for rhythm.",
    ),
];

const STATIONS_PER_GENRE: [&str; 6] = ["FM", "Radio", "24/7", "Lounge", "Late", "Classics"];

fn albums_of(genre: &str) -> Vec<Album> {
    let Some(&(name, parent, artist, _)) = GENRES.iter().find(|(name, ..)| *name == genre) else {
        return Vec::new();
    };
    let mut albums = sample_albums();
    albums.retain(|album| {
        if parent.is_empty() {
            album.genre == name
        } else {
            album.genre == parent && album.artist == artist
        }
    });
    albums
}

impl GenreSource for Sample {
    fn genres(&self) -> Reply<'_, Vec<GenreEntry>> {
        Box::pin(async {
            Ok(GENRES
                .iter()
                .enumerate()
                .map(|(index, &(name, parent, _, description))| {
                    let albums = albums_of(name).len() as i64;
                    GenreEntry {
                        genre: opensubsonic::Genre {
                            value: name.into(),
                            song_count: albums * 8,
                            album_count: albums,
                            parents: [parent]
                                .into_iter()
                                .filter(|p| !p.is_empty())
                                .map(String::from)
                                .collect(),
                            description: (!description.is_empty()).then(|| description.into()),
                            description_source: (!description.is_empty())
                                .then(|| "Wikipedia".into()),
                            description_url: (!description.is_empty())
                                .then(|| format!("https://en.wikipedia.org/wiki/{name}")),
                        },
                        cover: cover_of(index),
                    }
                })
                .collect())
        })
    }

    fn genre_albums<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Album>> {
        Box::pin(async move { Ok(albums_of(genre)) })
    }

    fn genre_stations<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Station>> {
        Box::pin(async move {
            Ok(STATIONS_PER_GENRE
                .iter()
                .enumerate()
                .map(|(index, suffix)| Station {
                    name: format!("{genre} {suffix}"),
                    stream: format!("https://radio.example/{index}"),
                })
                .collect())
        })
    }
}
