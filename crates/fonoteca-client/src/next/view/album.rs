//! What an album's page says: its header, its songs and works in rows, who is credited and what
//! is like it. The classical album is the same page with works in its rows.

use std::path::PathBuf;

use opensubsonic::{AlbumID3WithSongs, Child};

use crate::browse::{album_credits, album_facts, same_work, start_of, work_rows};
use crate::next::source::Album;
use crate::next::source::album::AlbumNotes;
use crate::queue::Queue;
use crate::rows::{Credit, TrackRow, labels};

const DEFAULT_KIND: &str = "Album";
const ALBUM_ARTIST_ROLE: &str = "Album artist";
const CREDIT_SEPARATOR: &str = " \u{b7} ";

/// What a line of the list is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    /// A work over its movements.
    Heading,
    /// A work of one track, which is its own line.
    Single,
    /// A song that is no part of a work shown whole.
    Loose,
    /// A movement under a heading.
    Movement,
}

impl Line {
    pub fn is_work(self) -> bool {
        matches!(self, Line::Heading | Line::Single)
    }
}

#[derive(Debug, PartialEq)]
pub struct Entry {
    pub line: Line,
    /// The place in the album's songs that pressing the line plays from.
    pub song: usize,
    pub is_striped: bool,
    pub position: String,
    pub title: String,
    pub length: String,
    pub is_loved: bool,
    pub work: String,
    pub years: String,
    pub credits: String,
    pub performed: String,
}

#[derive(Debug, PartialEq)]
pub struct CreditTile {
    pub name: String,
    pub role: String,
    pub initials: String,
    /// The page of the person, as a link of a row.
    pub link: String,
}

#[derive(Debug, PartialEq)]
pub struct SimilarTile {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub cover: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub is_classical: bool,
    pub kind: String,
    pub title: String,
    pub names: String,
    pub facts: String,
    pub cover: PathBuf,
    pub about: String,
    pub source: String,
    pub booklets: Vec<String>,
    pub rating: i32,
    pub is_kept: bool,
    pub entries: Vec<Entry>,
    pub credits: Vec<CreditTile>,
    pub similar: Vec<SimilarTile>,
}

pub fn build(
    album: &AlbumID3WithSongs,
    notes: &AlbumNotes,
    similar: &[Album],
    is_kept: bool,
    is_about_expanded: bool,
) -> Shown {
    let page = &album.album;
    Shown {
        is_classical: is_classical(&album.song),
        // Fonoteca writes the types in lower case.
        kind: page
            .release_types
            .first()
            .map_or_else(|| DEFAULT_KIND.to_owned(), |kind| capitalized(kind)),
        title: page.name.clone(),
        names: labels(&album_credits(page)),
        facts: album_facts(page),
        cover: page.cover_art.clone().unwrap_or_default().into(),
        about: if is_about_expanded {
            notes.about.clone()
        } else {
            start_of(&notes.about)
        },
        source: notes.source.clone(),
        booklets: notes.booklets.clone(),
        rating: page.user_rating.unwrap_or(0) as i32,
        is_kept,
        entries: entries(&album.song),
        credits: credit_tiles(album),
        similar: similar
            .iter()
            .map(|similar| SimilarTile {
                id: similar.id.clone(),
                title: similar.title.clone(),
                detail: similar.artist.clone(),
                cover: similar.cover.clone(),
            })
            .collect(),
    }
}

/// Whether the songs are of works, which an album of them draws as the classical album.
pub fn is_classical(songs: &[Child]) -> bool {
    songs.iter().any(|song| !song.works.is_empty())
}

/// The stars after pressing `pressed` on an album rated `current`: pressing the rating again takes
/// it away.
pub fn rating_after(current: i32, pressed: i32) -> u8 {
    if current == pressed {
        0
    } else {
        pressed.clamp(0, 5) as u8
    }
}

/// The songs in a random order, a work's movements staying together and in order.
pub fn shuffled(songs: Vec<Child>, seed: u64) -> Vec<Child> {
    let mut queue = Queue::new(Vec::new());
    queue.insert(0, songs, Some(seed));
    queue.songs().cloned().collect()
}

fn entries(songs: &[Child]) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut first_of_run = 0;
    for run in songs.chunk_by(same_work) {
        for (at, row) in work_rows(run).into_iter().enumerate() {
            let song = first_of_run + at;
            let position = songs[song]
                .track
                .map_or_else(|| (song + 1).to_string(), |track| track.to_string());
            if !row.work.is_empty() {
                entries.push(heading(song, &row));
            }
            entries.push(if row.alone {
                single(song, &row)
            } else {
                line_of(song, position, &row)
            });
        }
        first_of_run += run.len();
    }
    stripe(&mut entries);
    entries
}

fn blank(line: Line, song: usize) -> Entry {
    Entry {
        line,
        song,
        is_striped: false,
        position: String::new(),
        title: String::new(),
        length: String::new(),
        is_loved: false,
        work: String::new(),
        years: String::new(),
        credits: String::new(),
        performed: String::new(),
    }
}

fn heading(song: usize, row: &TrackRow) -> Entry {
    Entry {
        work: row.work.clone(),
        years: row.work_years.clone(),
        credits: credit_line(&row.work_names, row.work_split),
        performed: row.work_performed.clone(),
        length: row.work_duration.clone(),
        ..blank(Line::Heading, song)
    }
}

fn single(song: usize, row: &TrackRow) -> Entry {
    Entry {
        work: row.title.clone(),
        years: row.years.clone(),
        credits: credit_line(&row.names, row.split),
        performed: row.performed.clone(),
        length: row.duration.clone(),
        ..blank(Line::Single, song)
    }
}

fn line_of(song: usize, position: String, row: &TrackRow) -> Entry {
    Entry {
        position,
        title: row.title.clone(),
        length: row.duration.clone(),
        is_loved: row.loved,
        ..blank(
            if row.part {
                Line::Movement
            } else {
                Line::Loose
            },
            song,
        )
    }
}

/// "Composers \u{b7} performers", the composers being the first `split` of `names`.
pub fn credit_line(names: &[Credit], split: usize) -> String {
    let (composers, performers) = names.split_at(split.min(names.len()));
    [labels(composers), labels(performers)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(CREDIT_SEPARATOR)
}

/// Tints every second line of a group, counted from its first: a heading with its movements is
/// one group, a run of loose songs another.
fn stripe(entries: &mut [Entry]) {
    let mut place = 0;
    let mut before = None;
    for entry in entries {
        let continues = matches!(
            (before, entry.line),
            (Some(Line::Loose), Line::Loose)
                | (Some(Line::Heading | Line::Movement), Line::Movement)
        );
        place = if continues { place + 1 } else { 0 };
        entry.is_striped = place % 2 == 1;
        before = Some(entry.line);
    }
}

fn credit_tiles(album: &AlbumID3WithSongs) -> Vec<CreditTile> {
    let mut people: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut add = |id: &str, name: &str, role: String| match people
        .iter_mut()
        .find(|(known, ..)| known == id)
    {
        Some((.., roles)) => {
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
        None => people.push((id.to_owned(), name.to_owned(), vec![role])),
    };
    for artist in &album.album.artists {
        add(&artist.id, &artist.name, ALBUM_ARTIST_ROLE.to_owned());
    }
    for contributor in album.song.iter().flat_map(|song| &song.contributors) {
        let role = match &contributor.sub_role {
            Some(sub) => format!("{} ({sub})", contributor.role),
            None => contributor.role.clone(),
        };
        add(
            &contributor.artist.id,
            &contributor.artist.name,
            capitalized(&role),
        );
    }
    people
        .into_iter()
        .map(|(id, name, roles)| CreditTile {
            initials: initials(&name),
            link: format!("artist:{id}"),
            role: roles.join(", "),
            name,
        })
        .collect()
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The first letters of a name's first and last words.
fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let letter = |word: Option<&&str>| word.and_then(|word| word.chars().next());
    [
        letter(words.first()),
        letter(words.last().filter(|_| words.len() > 1)),
    ]
    .into_iter()
    .flatten()
    .flat_map(char::to_uppercase)
    .collect()
}

#[cfg(test)]
mod tests {
    use opensubsonic::{ArtistID3, Contributor, Movement, Work};
    use serde_json::{from_value, json};

    use super::*;

    fn song(id: &str, title: &str) -> Child {
        Child {
            id: id.into(),
            title: title.into(),
            duration: Some(185),
            ..Child::default()
        }
    }

    fn movement(id: &str, work: &str, number: i64) -> Child {
        Child {
            works: vec![Work {
                name: work.into(),
                music_brainz_id: None,
                composed: None,
            }],
            movements: vec![Movement {
                name: format!("Part {number}"),
                number: Some(number),
                count: Some(2),
            }],
            track: Some(number),
            ..song(id, &format!("{work}: Part {number}"))
        }
    }

    fn album(songs: Vec<Child>) -> AlbumID3WithSongs {
        let mut album: AlbumID3WithSongs = from_value(json!({
            "id": "a", "name": "Harbour", "artist": "Mara", "songCount": 0, "duration": 0,
            "created": "", "year": 2021,
        }))
        .unwrap();
        album.song = songs;
        album
    }

    fn person(id: &str, name: &str) -> ArtistID3 {
        from_value(json!({ "id": id, "name": name })).unwrap()
    }

    #[test]
    fn songs_without_works_are_loose_lines_numbered_by_their_track() {
        let mut second = song("2", "Second");
        second.track = Some(7);
        let lines = entries(&[song("1", "First"), second]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].position, "1");
        assert_eq!(lines[1].position, "7");
        assert!(lines.iter().all(|line| line.line == Line::Loose));
        assert_eq!(lines[1].length, "3:05");
    }

    #[test]
    fn a_work_of_two_movements_is_a_heading_over_its_movements() {
        let lines = entries(&[movement("1", "Sonata", 1), movement("2", "Sonata", 2)]);
        let kinds: Vec<Line> = lines.iter().map(|line| line.line).collect();
        assert_eq!(kinds, [Line::Heading, Line::Movement, Line::Movement]);
        assert_eq!(lines[0].work, "Sonata");
        assert_eq!(lines[0].length, "6:10");
        assert_eq!(lines[1].song, 0);
        assert_eq!(lines[2].song, 1);
        assert_eq!(lines[2].title, "Part 2");
    }

    #[test]
    fn a_work_of_one_track_is_one_line_that_plays_it() {
        let mut overture = song("1", "Overture");
        overture.works = vec![Work {
            name: "Overture".into(),
            music_brainz_id: None,
            composed: None,
        }];
        let lines = entries(&[song("0", "Intro"), overture]);
        assert_eq!(lines[1].line, Line::Single);
        assert_eq!(lines[1].song, 1);
        assert_eq!(lines[1].work, "Overture");
    }

    #[test]
    fn every_second_line_of_a_group_is_striped_from_its_first() {
        let lines = entries(&[
            song("0", "Intro"),
            song("1", "Next"),
            song("2", "Again"),
            movement("3", "Sonata", 1),
            movement("4", "Sonata", 2),
            song("5", "After"),
            song("6", "Last"),
        ]);
        let striped: Vec<bool> = lines.iter().map(|line| line.is_striped).collect();
        assert_eq!(
            striped,
            [false, true, false, false, true, false, false, true]
        );
    }

    #[test]
    fn credits_gather_each_person_with_everything_they_did() {
        let mut one = song("1", "One");
        one.contributors = vec![
            Contributor {
                role: "producer".into(),
                sub_role: None,
                artist: person("p", "Pia Lund"),
            },
            Contributor {
                role: "performer".into(),
                sub_role: Some("piano".into()),
                artist: person("m", "Mara Eklund"),
            },
        ];
        let mut page = album(vec![one]);
        page.album.artists = vec![person("m", "Mara Eklund")];
        let tiles = credit_tiles(&page);
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].name, "Mara Eklund");
        assert_eq!(tiles[0].role, "Album artist, Performer (piano)");
        assert_eq!(tiles[0].initials, "ME");
        assert_eq!(tiles[1].link, "artist:p");
    }

    #[test]
    fn a_name_of_one_word_has_one_initial() {
        assert_eq!(initials("Prince"), "P");
        assert_eq!(initials("anna maria von trapp"), "AT");
    }

    #[test]
    fn the_header_says_what_the_server_says_and_the_about_is_cut_until_asked_for() {
        let notes = AlbumNotes {
            about: format!("{}\n\nSecond paragraph.", "word ".repeat(120)),
            source: "Last.fm".into(),
            booklets: vec!["Booklet".into()],
        };
        let page = album(vec![song("1", "One")]);
        let short = build(&page, &notes, &[], false, false);
        let full = build(&page, &notes, &[], true, true);
        assert_eq!(short.kind, "Album");
        assert_eq!(short.title, "Harbour");
        assert_eq!(short.names, "Mara");
        assert!(short.about.ends_with('\u{2026}'));
        assert!(full.about.ends_with("Second paragraph."));
        assert!(full.is_kept && !short.is_kept);
        assert!(!short.is_classical);
    }

    #[test]
    fn pressing_the_rating_again_takes_it_away() {
        assert_eq!(rating_after(0, 4), 4);
        assert_eq!(rating_after(2, 5), 5);
        assert_eq!(rating_after(3, 3), 0);
    }

    #[test]
    fn shuffling_keeps_every_song_and_a_works_movements_together() {
        let songs = vec![
            song("a", "A"),
            movement("1", "Sonata", 1),
            movement("2", "Sonata", 2),
            song("b", "B"),
            song("c", "C"),
        ];
        for seed in 0..20 {
            let mixed = shuffled(songs.clone(), seed);
            let mut ids: Vec<&str> = mixed.iter().map(|song| song.id.as_str()).collect();
            let at = ids.iter().position(|id| *id == "1").unwrap();
            assert_eq!(ids[at + 1], "2");
            ids.sort();
            assert_eq!(ids, ["1", "2", "a", "b", "c"]);
        }
    }
}
