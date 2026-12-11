//! One composition's page without a window: who wrote it, when, and every performance of it the
//! library holds.

use std::path::PathBuf;

use opensubsonic::Composition;

use crate::browse::{count, performances_by_album, years};
use crate::next::view::table::joined;
use crate::rows::labels;

#[derive(Debug, PartialEq)]
pub struct Performance {
    pub album_id: String,
    pub album: String,
    pub performers: String,
    pub performed: String,
    /// No recording date or place is known: the design leaves the line out.
    pub is_recording_known: bool,
    pub year: String,
    pub length: String,
    pub cover: PathBuf,
    /// The design tints every second line.
    pub is_striped: bool,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub title: String,
    pub composers: String,
    /// The first composer with a page, which pressing their name opens.
    pub composer_id: Option<String>,
    pub facts: String,
    pub cover: PathBuf,
    pub performances: Vec<Performance>,
}

pub fn build(piece: &Composition) -> Shown {
    let performances: Vec<Performance> = performances_by_album(&piece.song)
        .into_iter()
        .enumerate()
        .map(|(place, performance)| Performance {
            album_id: performance.album_id,
            album: performance.album,
            performers: labels(&performance.performers),
            is_recording_known: !performance.performed.is_empty(),
            performed: performance.performed,
            year: performance.year,
            length: performance.length,
            cover: performance.cover.unwrap_or_default().into(),
            is_striped: place % 2 == 1,
        })
        .collect();
    let movements = match piece.movement.len() {
        0 => String::new(),
        movements => count(movements, "movement", "movements"),
    };
    let composers: Vec<&str> = piece
        .composers
        .iter()
        .map(|composer| composer.name.as_str())
        .collect();
    Shown {
        title: piece.name.clone(),
        composers: composers.join(", "),
        composer_id: piece
            .composers
            .iter()
            .find(|composer| !composer.id.is_empty())
            .map(|composer| composer.id.clone()),
        facts: joined(&[
            &years(piece.composed.as_ref()),
            &movements,
            &count(performances.len(), "performance", "performances"),
        ]),
        cover: piece.cover_art.as_deref().unwrap_or_default().into(),
        performances,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn song(id: &str, album: &str, seconds: i64, artist: &str) -> serde_json::Value {
        json!({
            "id": id, "isDir": false, "title": id, "albumId": album, "album": album, "duration": seconds,
            "year": 2001, "artists": [{ "id": artist, "name": artist }],
        })
    }

    fn piece(songs: &[serde_json::Value], movements: usize) -> Composition {
        from_value(json!({
            "id": "wk-1", "name": "Symphony No. 5",
            "composers": [{ "id": "", "name": "Nobody" }, { "id": "ar-1", "name": "Ludwig van Beethoven" }],
            "composed": { "from": { "year": 1804 }, "to": { "year": 1808 } },
            "movement": vec![json!({ "name": "Allegro" }); movements],
            "song": songs,
        }))
        .unwrap()
    }

    #[test]
    fn the_facts_say_when_how_long_and_how_often() {
        let songs = [
            song("a1", "al-1", 100, "Orchestra"),
            song("b1", "al-2", 90, "Quartet"),
        ];
        let shown = build(&piece(&songs, 4));
        assert_eq!(shown.facts, "1804 – 1808 · 4 movements · 2 performances");
        assert_eq!(build(&piece(&[], 0)).facts, "1804 – 1808 · 0 performances");
    }

    #[test]
    fn the_first_composer_with_a_page_is_the_one_to_open() {
        let shown = build(&piece(&[], 0));
        assert_eq!(shown.composers, "Nobody, Ludwig van Beethoven");
        assert_eq!(shown.composer_id.as_deref(), Some("ar-1"));
    }

    #[test]
    fn an_album_is_one_performance_with_its_songs_summed() {
        let songs = [
            song("a1", "al-1", 100, "Orchestra"),
            song("b1", "al-2", 90, "Quartet"),
            song("a2", "al-1", 20, "Orchestra"),
        ];
        let shown = build(&piece(&songs, 2));
        assert_eq!(shown.performances.len(), 2);
        assert_eq!(shown.performances[0].album_id, "al-1");
        assert_eq!(shown.performances[0].length, "2:00");
        assert_eq!(shown.performances[0].performers, "Orchestra");
        assert_eq!(shown.performances[0].year, "2001");
        assert!(!shown.performances[0].is_recording_known);
        assert_eq!(
            shown
                .performances
                .iter()
                .map(|one| one.is_striped)
                .collect::<Vec<_>>(),
            [false, true]
        );
    }

    #[test]
    fn a_song_on_no_album_is_no_performance() {
        let loose = json!({ "id": "x", "isDir": false, "title": "x" });
        assert!(build(&piece(&[loose], 1)).performances.is_empty());
    }
}
