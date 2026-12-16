//! Home without a window: the figures, the shelves and what the listening rankings say.

use opensubsonic::ArtistID3;

use crate::browse::SHELF;
use crate::next::source::Album;
use crate::next::source::home::Period;
use crate::next::view::tile::Tile;

/// The periods of the rankings, in the order their buttons stand in.
pub const PERIODS: [(Period, &str); 4] = [
    (Period::Week, "This week"),
    (Period::Month, "This month"),
    (Period::Year, "This year"),
    (Period::AllTime, "All time"),
];

/// A count with its thousands set apart, such as 9,557.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn album_tiles(albums: &[Album]) -> Vec<Tile> {
    albums
        .iter()
        .take(SHELF)
        .map(|album| Tile {
            id: album.id.clone(),
            title: album.title.clone(),
            detail: album.artist.clone(),
            cover: album.cover.clone(),
            ..Tile::default()
        })
        .collect()
}

pub fn recently_added(albums: &[Album]) -> Vec<Tile> {
    let mut newest = albums.to_vec();
    newest.sort_by_key(|album| std::cmp::Reverse(album.added));
    album_tiles(&newest)
}

/// The artists of the albums played last, in that order and each once.
pub fn last_listened_artists(played: &[Album], artists: &[ArtistID3]) -> Vec<Tile> {
    let mut tiles: Vec<Tile> = Vec::new();
    for album in played {
        let Some(artist) = artists.iter().find(|artist| artist.name == album.artist) else {
            continue;
        };
        if tiles.iter().all(|tile| tile.id != artist.id) {
            tiles.push(Tile {
                id: artist.id.clone(),
                title: artist.name.clone(),
                cover: artist.cover_art.as_deref().unwrap_or_default().into(),
                ..Tile::default()
            });
        }
    }
    tiles.truncate(SHELF);
    tiles
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn album(id: &str, artist: &str, added: u32) -> Album {
        Album {
            id: id.into(),
            title: id.into(),
            artist: artist.into(),
            year: 2020,
            genre: String::new(),
            plays: 0,
            added,
            favorite: false,
            cover: Default::default(),
            facts: None,
        }
    }

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(653), "653");
        assert_eq!(grouped(9557), "9,557");
        assert_eq!(grouped(1_000_000), "1,000,000");
    }

    #[test]
    fn the_newest_albums_come_first() {
        let albums = [album("old", "A", 1), album("new", "B", 2)];
        assert_eq!(recently_added(&albums)[0].id, "new");
    }

    #[test]
    fn artists_listened_to_come_in_the_order_of_their_albums_and_each_once() {
        let artists: Vec<ArtistID3> = ["A", "B"]
            .iter()
            .map(|name| from_value(json!({ "id": name, "name": name })).unwrap())
            .collect();
        let played = [
            album("1", "B", 0),
            album("2", "A", 0),
            album("3", "B", 0),
            album("4", "Gone", 0),
        ];
        let ids: Vec<_> = last_listened_artists(&played, &artists)
            .into_iter()
            .map(|tile| tile.id)
            .collect();
        assert_eq!(ids, ["B", "A"]);
    }
}
