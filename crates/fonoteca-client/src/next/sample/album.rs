//! Invented album pages: the songs of an album, what is said about it, and its rating. The last
//! album of the sample holds classical works.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use opensubsonic::{AlbumID3WithSongs, ArtistID3, Child, Contributor, Movement, Recorded, Work};
use serde_json::{from_value, json};

use crate::next::sample::tracks::{artist_id, songs_of};
use crate::next::sample::{ALBUMS, Sample, cover_of, sample_albums};
use crate::next::source::album::{AlbumNotes, AlbumSource};
use crate::next::source::{Album, Reply, SourceError};

const SIMILAR_ALBUMS: usize = 6;
const NOTES: &str = "A record made in a few days at the end of a long tour, when the band had \
stopped arguing about the songs and started playing them.\n\nThe first side is the quiet one: \
brushes, a borrowed piano and one microphone in the middle of the room. The second side lets the \
rest of the band in.";
const NOTES_SOURCE: &str = "Last.fm";
/// Every album with an even number has a booklet.
const BOOKLET_EVERY: usize = 2;
const BOOKLET_PAGES: usize = 6;
/// One page of every booklet cannot be drawn, so that the app shows what it says then.
const UNDRAWN_PAGE: usize = 3;
const COMPOSER: &str = "Ludwig van Beethoven";
const CONDUCTOR: &str = "Elena Marchetti";
const RECORDING_PLACE: &str = "Teldex Studio Berlin";
const SYMPHONIES: [(&str, &[(&str, i64)]); 2] = [
    (
        "Symphony No. 5 in C minor, Op. 67",
        &[
            ("Allegro con brio", 453),
            ("Andante con moto", 592),
            ("Scherzo: Allegro", 304),
            ("Allegro", 531),
        ],
    ),
    (
        "Symphony No. 7 in A major, Op. 92",
        &[
            ("Poco sostenuto - Vivace", 828),
            ("Allegretto", 535),
            ("Presto", 466),
            ("Allegro con brio", 411),
        ],
    ),
];
const OVERTURE: &str = "Egmont, Op. 84: Overture";
const OVERTURE_SECONDS: i64 = 505;

/// The stars the sample listener gave, which the album page changes.
#[derive(Default)]
pub struct Rated(RefCell<HashMap<String, u8>>);

impl Rated {
    /// Gives each song the stars it was rated here.
    pub fn mark(&self, songs: &mut [Child]) {
        let rated = self.0.borrow();
        for song in songs {
            if let Some(&stars) = rated.get(&song.id) {
                song.user_rating = Some(stars.into());
            }
        }
    }
}

fn album_index(id: &str) -> Option<usize> {
    id.strip_prefix("sample-")?
        .parse()
        .ok()
        .filter(|&index| index < ALBUMS.len())
}

fn is_classical(index: usize) -> bool {
    index == ALBUMS.len() - 1
}

fn person(name: &str) -> ArtistID3 {
    from_value(json!({ "id": artist_id(name), "name": name }))
        .expect("a sample person has what an artist needs")
}

fn contributor(role: &str, name: &str) -> Contributor {
    Contributor {
        role: role.into(),
        sub_role: None,
        artist: person(name),
    }
}

/// The overture, then each symphony with its movements, as one orchestra recorded them.
fn classical_songs(album: &Album, index: usize) -> Vec<Child> {
    let recorded = Recorded {
        from: from_value(json!({ "year": 2021, "month": 3, "day": 30 })).ok(),
        to: from_value(json!({ "year": 2021, "month": 10, "day": 31 })).ok(),
        places: vec![RECORDING_PLACE.into()],
    };
    let song = |number: usize, title: String, seconds: i64, work: &str| Child {
        id: format!("{}-{number}", album.id),
        title,
        album: Some(album.title.clone()),
        album_id: Some(album.id.clone()),
        artist: Some(album.artist.clone()),
        artist_id: Some(artist_id(&album.artist)),
        track: Some(number as i64),
        duration: Some(seconds),
        cover_art: Some(cover_of(index).display().to_string()),
        artists: vec![person(&album.artist), person(CONDUCTOR)],
        contributors: vec![contributor("composer", COMPOSER)],
        works: vec![Work {
            name: work.into(),
            music_brainz_id: None,
            composed: from_value(json!({ "from": { "year": 1804 }, "to": { "year": 1808 } })).ok(),
        }],
        recorded: Some(recorded.clone()),
        ..Child::default()
    };
    let mut songs = vec![song(1, OVERTURE.into(), OVERTURE_SECONDS, OVERTURE)];
    for (work, movements) in SYMPHONIES {
        let count = movements.len() as i64;
        for (number, (name, seconds)) in (1..).zip(movements.iter().copied()) {
            let mut movement = song(
                songs.len() + 1,
                format!("{work}: {number}. {name}"),
                seconds,
                work,
            );
            movement.movements = vec![Movement {
                name: name.into(),
                number: Some(number),
                count: Some(count),
            }];
            songs.push(movement);
        }
    }
    songs
}

fn album_with_songs(sample: &Sample, album: &Album, index: usize) -> AlbumID3WithSongs {
    let mut songs = if is_classical(index) {
        classical_songs(album, index)
    } else {
        songs_of(album, index)
    };
    sample.tracks.mark(&mut songs);
    let mut page: AlbumID3WithSongs = from_value(json!({
        "id": album.id, "name": album.title, "artist": album.artist,
        "artistId": artist_id(&album.artist), "coverArt": album.cover,
        "songCount": songs.len(), "duration": songs.iter().filter_map(|song| song.duration).sum::<i64>(),
        "created": "", "year": album.year, "genre": album.genre,
        "userRating": sample.album.0.borrow().get(&album.id),
        "starred": album.favorite.then_some("2026-11-20T18:00:00Z"),
    }))
    .expect("a sample album has what an album needs");
    page.album.artists = vec![person(&album.artist)];
    page.song = songs;
    page
}

fn has_booklet(index: usize) -> bool {
    index.is_multiple_of(BOOKLET_EVERY) && !is_classical(index)
}

/// Every other album with a booklet also has scans.
fn booklet_labels(index: usize) -> Vec<String> {
    let booklet = format!("Booklet · {BOOKLET_PAGES} pages");
    let has_scans = index % (2 * BOOKLET_EVERY) == BOOKLET_EVERY;
    match (has_booklet(index), has_scans) {
        (false, _) => Vec::new(),
        (true, false) => vec![booklet],
        (true, true) => vec![booklet, format!("Scans · {BOOKLET_PAGES} pages")],
    }
}

/// The place in the sample of the album with `id`, which has a booklet.
fn booklet_of(id: &str) -> Result<usize, SourceError> {
    album_index(id)
        .filter(|&index| has_booklet(index))
        .ok_or_else(|| SourceError(format!("No booklet of {id}.")))
}

impl AlbumSource for Sample {
    fn album<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumID3WithSongs> {
        Box::pin(async move {
            let index = album_index(id).ok_or_else(|| SourceError(format!("No album {id}.")))?;
            Ok(album_with_songs(self, &sample_albums()[index], index))
        })
    }

    fn album_motion<'a>(&'a self, _id: &'a str, _pixels: u32) -> Reply<'a, Option<Vec<u8>>> {
        Box::pin(async move { Ok(self.motion.clone()) })
    }

    fn album_notes<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumNotes> {
        Box::pin(async move {
            let index = album_index(id).ok_or_else(|| SourceError(format!("No album {id}.")))?;
            let has_notes = index % 3 == 0;
            Ok(AlbumNotes {
                about: if has_notes {
                    NOTES.into()
                } else {
                    String::new()
                },
                source: if has_notes {
                    NOTES_SOURCE.into()
                } else {
                    String::new()
                },
                booklets: booklet_labels(index),
            })
        })
    }

    fn booklet_pages<'a>(&'a self, id: &'a str, _entry: usize) -> Reply<'a, usize> {
        Box::pin(async move {
            booklet_of(id)?;
            Ok(BOOKLET_PAGES)
        })
    }

    fn booklet_page<'a>(&'a self, id: &'a str, _entry: usize, number: usize) -> Reply<'a, PathBuf> {
        Box::pin(async move {
            let index = booklet_of(id)?;
            if number >= BOOKLET_PAGES || number == UNDRAWN_PAGE {
                return Err(SourceError(format!(
                    "Page {number} of {id} cannot be drawn."
                )));
            }
            // The covers stand in for pages: the booklet opens on its own album's.
            Ok(cover_of(index + number))
        })
    }

    fn similar_albums<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Album>> {
        Box::pin(async move {
            let albums = sample_albums();
            let this = albums.iter().find(|album| album.id == id);
            Ok(albums
                .iter()
                .filter(|album| {
                    this.is_some_and(|this| album.genre == this.genre && album.id != id)
                })
                .take(SIMILAR_ALBUMS)
                .cloned()
                .collect())
        })
    }

    fn set_rating<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()> {
        Box::pin(async move {
            let mut rated = self.album.0.borrow_mut();
            match stars {
                0 => rated.remove(id),
                stars => rated.insert(id.to_owned(), stars),
            };
            Ok(())
        })
    }
}
