//! Invented songs for the albums of the sample library, so the tracks table has something to sort.

use std::cell::RefCell;
use std::collections::HashSet;

use opensubsonic::Child;

use crate::next::sample::{Sample, cover_of, sample_albums, sample_songs};
use crate::next::source::tracks::TracksSource;
use crate::next::source::{Album, Reply};

const SONGS_PER_ALBUM: usize = 8;
const TITLES: [&str; 24] = [
    "Slow Hands",
    "Northbound",
    "Harbour Lights",
    "Second Wind",
    "Paper Moon",
    "Undertow",
    "Glass House",
    "Evening Rain",
    "Borrowed Time",
    "Open Window",
    "Salt Air",
    "Long Shadows",
    "Quiet Fire",
    "Midnight Bus",
    "Copper Wire",
    "Winter Garden",
    "Half Light",
    "Red Thread",
    "Lowlands",
    "Morning Static",
    "Blue Door",
    "Distant Bells",
    "Last Train",
    "Soft Landing",
];
const FORMATS: [(&str, i64, i64, i64); 3] = [
    // Suffix, kilobits per second, bit depth, samples per second.
    ("flac", 1011, 16, 44_100),
    ("flac", 2822, 24, 96_000),
    ("mp3", 320, 0, 44_100),
];
/// When the sample listener last played something, as a server writes it.
/// When the sample listener loved what they love.
const LOVED_ON: &str = "2026-11-20T18:00:00Z";
const PLAYED_ON: &str = "2026-12-01T20:15:00Z";
const ADDED_IN: &str = "2026-01-";

/// The songs the sample listener loves, which the tracks page changes.
pub struct Loved(RefCell<HashSet<String>>);

impl Default for Loved {
    fn default() -> Self {
        let first_songs = sample_albums()
            .into_iter()
            .filter(|album| album.favorite)
            .map(|album| song_id(&album, 1));
        Self(RefCell::new(first_songs.collect()))
    }
}

impl Loved {
    pub(super) fn mark(&self, songs: &mut [Child]) {
        let loved = self.0.borrow();
        for song in songs {
            song.starred = loved.contains(&song.id).then(|| LOVED_ON.to_owned());
        }
    }
}

fn song_id(album: &Album, number: usize) -> String {
    format!("{}-{number}", album.id)
}

pub(super) fn artist_id(name: &str) -> String {
    format!(
        "sample-artist-{}",
        name.to_lowercase().replace([' ', '&'], "-")
    )
}

pub(super) fn songs_of(album: &Album, index: usize) -> Vec<Child> {
    let (suffix, bit_rate, bit_depth, sampling_rate) = FORMATS[index % FORMATS.len()];
    (1..=SONGS_PER_ALBUM)
        .map(|number| {
            let duration = 150 + ((index * 37 + number * 53) % 200) as i64;
            Child {
                id: song_id(album, number),
                title: TITLES[(index * 5 + number * 7) % TITLES.len()].to_owned(),
                album: Some(album.title.clone()),
                album_id: Some(album.id.clone()),
                artist: Some(album.artist.clone()),
                artist_id: Some(artist_id(&album.artist)),
                year: Some(i64::from(album.year)),
                genre: Some(album.genre.clone()),
                track: Some(number as i64),
                disc_number: Some(1),
                duration: Some(duration),
                play_count: Some(i64::from(album.plays) / number as i64),
                cover_art: Some(cover_of(index).display().to_string()),
                suffix: Some(suffix.to_owned()),
                bit_rate: Some(bit_rate),
                bit_depth: (bit_depth > 0).then_some(bit_depth),
                sampling_rate: Some(sampling_rate),
                size: Some(duration * bit_rate * 125),
                path: Some(format!(
                    "{}/{}/{number:02} {}.{suffix}",
                    album.artist,
                    album.title,
                    TITLES[(index * 5 + number * 7) % TITLES.len()]
                )),
                created: Some(format!("{ADDED_IN}{:02}T09:00:00Z", index % 28 + 1)),
                played: (album.plays > 20).then(|| PLAYED_ON.to_owned()),
                ..Child::default()
            }
        })
        .collect()
}

impl TracksSource for Sample {
    fn tracks(&self) -> Reply<'_, Vec<Child>> {
        Box::pin(async {
            let mut songs = sample_songs();
            self.tracks.mark(&mut songs);
            self.album.mark(&mut songs);
            Ok(songs)
        })
    }

    fn set_track_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let mut songs = self.tracks.0.borrow_mut();
            if loved {
                songs.insert(song.to_owned());
            } else {
                songs.remove(song);
            }
            Ok(())
        })
    }
}
