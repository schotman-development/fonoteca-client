//! One composer's page without a window: their name and picture, and the compositions the library
//! holds of them.

use std::path::PathBuf;

use opensubsonic::{Composer, Composition};

use crate::browse::{count, years};
use crate::next::view::table::joined;

#[derive(Debug, PartialEq)]
pub struct Work {
    pub id: String,
    pub title: String,
    /// The years it was written in.
    pub years: String,
    /// How many albums hold it.
    pub albums: String,
    /// The phone's second line: the same two facts in one.
    pub detail: String,
    pub cover: PathBuf,
    /// The design tints every second line.
    pub is_striped: bool,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub facts: String,
    pub picture: PathBuf,
    pub works: Vec<Work>,
}

/// The page of the composer `id`, or nothing when neither the composers nor the compositions say
/// who that is. Their picture comes with the composers.
pub fn build(id: &str, composers: &[Composer], pieces: &[Composition]) -> Option<Shown> {
    let listed = composers.iter().find(|composer| composer.id == id);
    let named = pieces
        .iter()
        .flat_map(|piece| &piece.composers)
        .find(|composer| composer.id == id);
    let name = listed.or(named)?.name.clone();
    Some(Shown {
        name,
        facts: count(pieces.len(), "composition", "compositions"),
        picture: listed
            .and_then(|composer| composer.cover_art.as_deref())
            .unwrap_or_default()
            .into(),
        works: pieces.iter().enumerate().map(work_of).collect(),
    })
}

fn work_of((place, piece): (usize, &Composition)) -> Work {
    let years = years(piece.composed.as_ref());
    let albums = piece
        .album_count
        .and_then(|albums| usize::try_from(albums).ok())
        .map(|albums| count(albums, "album", "albums"))
        .unwrap_or_default();
    Work {
        id: piece.id.clone(),
        title: piece.name.clone(),
        detail: joined(&[&years, &albums]),
        years,
        albums,
        cover: piece.cover_art.as_deref().unwrap_or_default().into(),
        is_striped: place % 2 == 1,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn composer(id: &str, name: &str, cover: Option<&str>) -> Composer {
        from_value(json!({ "id": id, "name": name, "coverArt": cover })).unwrap()
    }

    fn piece(id: &str, name: &str, from: Option<i64>, albums: Option<i64>) -> Composition {
        from_value(json!({
            "id": id, "name": name, "albumCount": albums,
            "composers": [composer("ar-1", "Ludwig van Beethoven", None)],
            "composed": from.map(|year| json!({ "from": { "year": year }, "to": { "year": year } })),
        }))
        .unwrap()
    }

    #[test]
    fn the_page_names_the_composer_and_counts_their_works() {
        let composers = [composer("ar-1", "Ludwig van Beethoven", Some("pic"))];
        let pieces = [piece("wk-1", "Egmont", Some(1810), Some(2))];
        let shown = build("ar-1", &composers, &pieces).unwrap();
        assert_eq!(shown.name, "Ludwig van Beethoven");
        assert_eq!(shown.facts, "1 composition");
        assert_eq!(shown.picture, PathBuf::from("pic"));
    }

    #[test]
    fn a_composer_the_list_lacks_is_named_by_their_works() {
        let pieces = [piece("wk-1", "Egmont", None, None)];
        let shown = build("ar-1", &[], &pieces).unwrap();
        assert_eq!(shown.name, "Ludwig van Beethoven");
        assert_eq!(shown.picture, PathBuf::new());
        assert_eq!(build("ar-9", &[], &pieces), None);
    }

    #[test]
    fn a_work_says_when_it_was_written_and_how_many_albums_hold_it() {
        let pieces = [
            piece("wk-1", "Egmont", Some(1810), Some(1)),
            piece("wk-2", "Fidelio", None, None),
        ];
        let works = build("ar-1", &[], &pieces).unwrap().works;
        assert_eq!(works[0].years, "1810");
        assert_eq!(works[0].albums, "1 album");
        assert_eq!(works[0].detail, "1810 · 1 album");
        assert_eq!(works[1].detail, "");
        assert_eq!(
            works.iter().map(|work| work.is_striped).collect::<Vec<_>>(),
            [false, true]
        );
    }
}
