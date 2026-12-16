//! The genre pages without a window: the genres at the top, and what one genre's page says.

use opensubsonic::ArtistID3;

use crate::browse::{by_albums, count, description_of};
use crate::next::source::Album;
use crate::next::source::genres::GenreEntry;
use crate::next::view::tile::Tile;

#[derive(Debug, PartialEq)]
pub struct GenrePage {
    /// The genres it sits under, nearest last.
    pub parents: Vec<String>,
    pub totals: String,
    /// Empty for a genre with others under it, which has no about text.
    pub description: String,
    pub source: String,
    /// Where the description is from, only ever a web page; empty when there is none.
    pub source_url: String,
    pub subgenres: Vec<Tile>,
}

/// The genres under `parent`, or under none, those most albums carry first.
fn under(entries: &[GenreEntry], parent: Option<&str>) -> Vec<Tile> {
    let children = entries
        .iter()
        .filter(|entry| match parent {
            Some(parent) => entry.genre.parents.iter().any(|name| name == parent),
            None => entry.genre.parents.is_empty(),
        })
        .map(|entry| &entry.genre);
    by_albums(children)
        .into_iter()
        .filter_map(|genre| {
            let entry = entries.iter().find(|e| e.genre.value == genre.value)?;
            let albums = usize::try_from(genre.album_count).unwrap_or_default();
            Some(Tile {
                id: genre.value.clone(),
                detail: count(albums, "album", "albums"),
                title: genre.value,
                cover: entry.cover.clone(),
                ..Tile::default()
            })
        })
        .collect()
}

pub fn top(entries: &[GenreEntry]) -> Vec<Tile> {
    under(entries, None)
}

pub fn page(
    entries: &[GenreEntry],
    name: &str,
    albums: usize,
    artists: usize,
) -> Option<GenrePage> {
    let genre = &entries.iter().find(|e| e.genre.value == name)?.genre;
    let subgenres = under(entries, Some(name));
    let about = description_of(genre, subgenres.is_empty());
    Some(GenrePage {
        parents: genre.parents.clone(),
        totals: format!(
            "{} · {}",
            count(albums, "album", "albums"),
            count(artists, "artist", "artists")
        ),
        source: about
            .as_ref()
            .map(|about| about.source.clone())
            .unwrap_or_default(),
        source_url: about
            .as_ref()
            .map(|about| about.url.clone())
            .unwrap_or_default(),
        description: about.map(|about| about.text).unwrap_or_default(),
        subgenres,
    })
}

/// The artists of `albums`, with how many of them are theirs.
pub fn artists_of(albums: &[Album], artists: &[ArtistID3]) -> Vec<Tile> {
    artists
        .iter()
        .filter_map(|artist| {
            let theirs = albums.iter().filter(|a| a.artist == artist.name).count();
            (theirs > 0).then(|| Tile {
                id: artist.id.clone(),
                title: artist.name.clone(),
                detail: count(theirs, "album", "albums"),
                cover: artist.cover_art.clone().unwrap_or_default().into(),
                ..Tile::default()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn entry(name: &str, albums: i64, parents: &[&str]) -> GenreEntry {
        GenreEntry {
            genre: from_value(json!({
                "value": name, "songCount": 0, "albumCount": albums, "parents": parents,
                "description": "About.",
            }))
            .unwrap(),
            cover: name.into(),
        }
    }

    fn genres() -> Vec<GenreEntry> {
        vec![
            entry("Folk", 1, &[]),
            entry("Jazz", 3, &[]),
            entry("Cool Jazz", 1, &["Jazz"]),
        ]
    }

    #[test]
    fn only_genres_under_none_are_at_the_top_the_largest_first() {
        let names: Vec<_> = top(&genres()).into_iter().map(|tile| tile.title).collect();
        assert_eq!(names, ["Jazz", "Folk"]);
    }

    #[test]
    fn a_genre_with_others_under_it_says_nothing_about_itself() {
        let jazz = page(&genres(), "Jazz", 3, 1).unwrap();
        assert_eq!(jazz.description, "");
        assert_eq!(jazz.subgenres.len(), 1);
        assert_eq!(jazz.totals, "3 albums · 1 artist");
        let cool = page(&genres(), "Cool Jazz", 1, 1).unwrap();
        assert_eq!(cool.description, "About.");
        assert_eq!(cool.parents, ["Jazz"]);
        assert_eq!(page(&genres(), "Polka", 0, 0), None);
    }
}
