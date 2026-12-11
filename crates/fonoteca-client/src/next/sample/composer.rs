//! Invented composers and the classical works they wrote, each recorded on some albums of the
//! sample library.

use std::cell::RefCell;
use std::collections::HashSet;

use opensubsonic::{ArtistID3, Child, Composer, Composition, Movement, Recorded};
use serde_json::{from_value, json};

use crate::next::sample::tracks::artist_id;
use crate::next::sample::{ALBUMS, Sample, cover_of};
use crate::next::source::composer::ComposerSource;
use crate::next::source::{Reply, SourceError};

/// Where the albums that hold the symphonies and the overture start in the sample: the last one.
const CLASSICAL_ALBUM: usize = ALBUMS.len() - 1;
/// An album of recordings has no more songs of a work than this, however many movements it has.
const MOST_SONGS_ON_AN_ALBUM: i64 = 4;
const LOVED_ON: &str = "2026-11-20T18:00:00Z";
/// Every fifth composition is loved at first.
const LOVED_EVERY: usize = 5;

// Name, sort name.
const COMPOSERS: [(&str, &str); 6] = [
    ("Johann Sebastian Bach", "Bach, Johann Sebastian"),
    ("Ludwig van Beethoven", "Beethoven, Ludwig van"),
    ("Fanny Hensel", "Hensel, Fanny"),
    ("Maurice Ravel", "Ravel, Maurice"),
    ("Clara Schumann", "Schumann, Clara"),
    ("Jean Sibelius", "Sibelius, Jean"),
];

struct Work {
    name: &'static str,
    /// Its place in `COMPOSERS`.
    composer: usize,
    from: i64,
    to: i64,
    form: &'static str,
    key: &'static str,
    period: &'static str,
    movements: i64,
    seconds: i64,
    /// The language of its words, where it has any, and who wrote them.
    words: Option<(&'static str, &'static str)>,
}

const fn work(
    name: &'static str,
    composer: usize,
    (from, to): (i64, i64),
    (form, key, period): (&'static str, &'static str, &'static str),
    (movements, seconds): (i64, i64),
) -> Work {
    Work {
        name,
        composer,
        from,
        to,
        form,
        key,
        period,
        movements,
        seconds,
        words: None,
    }
}

const WORKS: [Work; 15] = [
    work(
        "Brandenburg Concerto No. 3",
        0,
        (1721, 1721),
        ("Concerto", "G major", "Baroque"),
        (3, 660),
    ),
    work(
        "Goldberg Variations",
        0,
        (1741, 1741),
        ("Variations", "G major", "Baroque"),
        (30, 3000),
    ),
    Work {
        words: Some(("lat", "The Ordinary of the Mass")),
        ..work(
            "Mass in B minor",
            0,
            (1749, 1749),
            ("Mass", "B minor", "Baroque"),
            (27, 6300),
        )
    },
    work(
        "Symphony No. 5 in C minor, Op. 67",
        1,
        (1804, 1808),
        ("Symphony", "C minor", "Classical"),
        (4, 1880),
    ),
    work(
        "Symphony No. 7 in A major, Op. 92",
        1,
        (1811, 1812),
        ("Symphony", "A major", "Classical"),
        (4, 2240),
    ),
    work(
        "Egmont, Op. 84: Overture",
        1,
        (1810, 1810),
        ("Overture", "F minor", "Classical"),
        (1, 505),
    ),
    work(
        "Piano Sonata No. 14 in C-sharp minor, Op. 27 No. 2",
        1,
        (1801, 1801),
        ("Sonata", "C-sharp minor", "Classical"),
        (3, 900),
    ),
    work(
        "Piano Trio in D minor, Op. 11",
        2,
        (1846, 1846),
        ("Trio", "D minor", "Romantic"),
        (4, 1920),
    ),
    work(
        "Easter Sonata",
        2,
        (1828, 1828),
        ("Sonata", "A major", "Romantic"),
        (4, 1500),
    ),
    work(
        "Boléro",
        3,
        (1928, 1928),
        ("Ballet", "C major", "Modern"),
        (1, 900),
    ),
    work(
        "Piano Concerto in G major",
        3,
        (1929, 1931),
        ("Concerto", "G major", "Modern"),
        (3, 1380),
    ),
    work(
        "Piano Concerto in A minor, Op. 7",
        4,
        (1833, 1835),
        ("Concerto", "A minor", "Romantic"),
        (3, 1260),
    ),
    work(
        "Three Romances, Op. 22",
        4,
        (1853, 1853),
        ("Romance", "B-flat minor", "Romantic"),
        (3, 840),
    ),
    work(
        "Symphony No. 2 in D major, Op. 43",
        5,
        (1901, 1902),
        ("Symphony", "D major", "Romantic"),
        (4, 2640),
    ),
    Work {
        words: Some(("fin", "Elias Lönnrot")),
        ..work(
            "Kullervo, Op. 7",
            5,
            (1891, 1892),
            ("Symphony", "E minor", "Romantic"),
            (5, 4200),
        )
    },
];

// Who plays on a recording, the first being who it is credited to on the album.
const PERFORMERS: [&[&str]; 4] = [
    &["Northern Chamber Orchestra", "Elena Marchetti"],
    &["Tomas Reyes Quartet"],
    &["Ines Valcourt"],
    &["The Harbour Lights", "Mara Eklund"],
];
const RECORDING_PLACES: [&str; 3] = [
    "Teldex Studio Berlin",
    "Abbey Road Studio Two",
    "Konzerthaus Wien",
];

/// The compositions the sample listener loves, which the compositions pages change.
pub struct Loved(RefCell<HashSet<String>>);

impl Default for Loved {
    fn default() -> Self {
        Self(RefCell::new(
            (0..WORKS.len())
                .step_by(LOVED_EVERY)
                .map(composition_id)
                .collect(),
        ))
    }
}

fn composition_id(index: usize) -> String {
    format!("sample-composition-{index}")
}

fn composition_index(id: &str) -> Result<usize, SourceError> {
    id.strip_prefix("sample-composition-")
        .and_then(|index| index.parse().ok())
        .filter(|&index| index < WORKS.len())
        .ok_or_else(|| SourceError(format!("No composition {id}.")))
}

fn plays_of(index: usize) -> i64 {
    (7 * index as i64 + 3) % 40 * 3
}

fn composer_of(index: usize) -> Composer {
    let (name, sort_name) = COMPOSERS[index];
    let works = || WORKS.iter().filter(move |work| work.composer == index);
    from_value(json!({
        "id": artist_id(name), "name": name, "sortName": sort_name,
        "coverArt": cover_of(index).display().to_string(),
        "compositionCount": works().count(),
        "playCount": WORKS.iter().enumerate()
            .filter(|(_, work)| work.composer == index)
            .map(|(at, _)| plays_of(at))
            .sum::<i64>(),
    }))
    .expect("a sample composer has what a composer needs")
}

/// The albums that hold a recording of the work, as places in the sample library.
fn recorded_on(index: usize) -> Vec<usize> {
    let albums = 1 + index % 3;
    let first = if WORKS[index].form == "Symphony" || WORKS[index].form == "Overture" {
        Some(CLASSICAL_ALBUM)
    } else {
        None
    };
    first
        .into_iter()
        .chain((0..).map(|step| (index * 3 + step * 7) % CLASSICAL_ALBUM))
        .take(albums)
        .collect()
}

fn composition_of(sample: &Sample, index: usize) -> Composition {
    let work = &WORKS[index];
    let id = composition_id(index);
    let albums = recorded_on(index);
    let loved = sample.composer.0.borrow().contains(&id);
    let lyricists: Vec<_> = work
        .words
        .iter()
        .map(|(_, name)| json!({ "id": "", "name": name }))
        .collect();
    from_value(json!({
        "id": id, "name": work.name,
        "composers": [composer_of(work.composer)],
        "composed": { "from": { "year": work.from }, "to": { "year": work.to } },
        "albumCount": albums.len(),
        "coverArt": cover_of(albums[0]).display().to_string(),
        "starred": loved.then_some(LOVED_ON),
        "form": work.form, "key": work.key, "period": work.period,
        "movementCount": work.movements, "duration": work.seconds,
        "playCount": plays_of(index),
        "lyricists": lyricists,
        "languages": work.words.iter().map(|(language, _)| language).collect::<Vec<_>>(),
    }))
    .expect("a sample composition has what a composition needs")
}

fn person(name: &str) -> ArtistID3 {
    from_value(json!({ "id": artist_id(name), "name": name }))
        .expect("a sample person has what an artist needs")
}

/// What one album holds of the work: a song for each of its first movements.
fn songs_on(index: usize, performance: usize, album: usize) -> Vec<Child> {
    let work = &WORKS[index];
    let album_id = format!("sample-{album}");
    let songs = work.movements.min(MOST_SONGS_ON_AN_ALBUM);
    let performers = PERFORMERS[(index + performance) % PERFORMERS.len()];
    let year = 1985 + ((index * 7 + performance * 11) % 35) as i64;
    // An album has no place and day of recording on every second performance.
    let recorded = performance.is_multiple_of(2).then(|| Recorded {
        from: from_value(json!({ "year": year, "month": 3, "day": 30 })).ok(),
        to: from_value(json!({ "year": year, "month": 10, "day": 31 })).ok(),
        places: vec![RECORDING_PLACES[(index + performance) % RECORDING_PLACES.len()].into()],
    });
    (1..=songs)
        .map(|number| Child {
            id: format!("{}-{album_id}-{number}", composition_id(index)),
            title: format!("{}: {number}. Movement", work.name),
            album: Some(ALBUMS[album].0.to_owned()),
            album_id: Some(album_id.clone()),
            year: Some(year),
            track: Some(number),
            duration: Some(work.seconds / songs + (performance as i64) * 13),
            cover_art: Some(cover_of(album).display().to_string()),
            artists: performers.iter().map(|name| person(name)).collect(),
            movements: vec![Movement {
                name: format!("Movement {number}"),
                number: Some(number),
                count: Some(work.movements),
            }],
            recorded: recorded.clone(),
            ..Child::default()
        })
        .collect()
}

impl ComposerSource for Sample {
    fn composers(&self) -> Reply<'_, Vec<Composer>> {
        Box::pin(async { Ok((0..COMPOSERS.len()).map(composer_of).collect()) })
    }

    fn compositions<'a>(&'a self, composer: Option<&'a str>) -> Reply<'a, Vec<Composition>> {
        Box::pin(async move {
            let mut pieces: Vec<Composition> = (0..WORKS.len())
                .map(|index| composition_of(self, index))
                .filter(|piece| {
                    composer.is_none_or(|id| piece.composers.iter().any(|other| other.id == id))
                })
                .collect();
            pieces.sort_by_cached_key(|piece| piece.name.to_lowercase());
            Ok(pieces)
        })
    }

    fn composition<'a>(&'a self, id: &'a str) -> Reply<'a, Composition> {
        Box::pin(async move {
            let index = composition_index(id)?;
            let mut piece = composition_of(self, index);
            piece.movement = (1..=WORKS[index].movements)
                .map(|number| Movement {
                    name: format!("Movement {number}"),
                    number: Some(number),
                    count: Some(WORKS[index].movements),
                })
                .collect();
            piece.song = recorded_on(index)
                .into_iter()
                .enumerate()
                .flat_map(|(performance, album)| songs_on(index, performance, album))
                .collect();
            Ok(piece)
        })
    }

    fn set_composition_loved<'a>(&'a self, id: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            composition_index(id)?;
            let mut all = self.composer.0.borrow_mut();
            if loved {
                all.insert(id.to_owned());
            } else {
                all.remove(id);
            }
            Ok(())
        })
    }
}
