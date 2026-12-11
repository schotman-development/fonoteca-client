//! The Artists page without a window: every artist as a tile, narrowed by what was typed.

use std::path::PathBuf;

use opensubsonic::ArtistID3;

use crate::browse::{count, filtered};

#[derive(Debug, PartialEq)]
pub struct ArtistTile {
    pub id: String,
    pub name: String,
    /// How many albums they have, where the server says.
    pub detail: String,
    pub cover: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub count: String,
    pub tiles: Vec<ArtistTile>,
}

/// The artists whose name has a word that starts with each word of `filter`, by name.
pub fn build(artists: &[ArtistID3], filter: &str) -> Shown {
    let mut tiles: Vec<ArtistTile> = filtered(artists, filter, |artist| artist.name.clone())
        .into_iter()
        .map(|at| tile_of(&artists[at]))
        .collect();
    tiles.sort_by_cached_key(|tile| tile.name.to_lowercase());
    Shown {
        count: tiles.len().to_string(),
        tiles,
    }
}

fn tile_of(artist: &ArtistID3) -> ArtistTile {
    ArtistTile {
        id: artist.id.clone(),
        name: artist.name.clone(),
        detail: artist
            .album_count
            .and_then(|albums| usize::try_from(albums).ok())
            .map(|albums| count(albums, "album", "albums"))
            .unwrap_or_default(),
        cover: artist.cover_art.as_deref().unwrap_or_default().into(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn artist(id: &str, name: &str, albums: Option<i64>) -> ArtistID3 {
        from_value(json!({ "id": id, "name": name, "albumCount": albums })).unwrap()
    }

    fn library() -> Vec<ArtistID3> {
        vec![
            artist("2", "Wren Callaway", Some(1)),
            artist("1", "mara Eklund", Some(3)),
            artist("3", "Oskar Brandt", None),
        ]
    }

    #[test]
    fn artists_come_by_name_whatever_the_case() {
        let shown = build(&library(), "");
        let names: Vec<_> = shown.tiles.iter().map(|tile| tile.name.as_str()).collect();
        assert_eq!(names, ["mara Eklund", "Oskar Brandt", "Wren Callaway"]);
        assert_eq!(shown.count, "3");
    }

    #[test]
    fn the_filter_matches_the_start_of_each_word() {
        let shown = build(&library(), "ek ma");
        assert_eq!(shown.tiles.len(), 1);
        assert_eq!(shown.tiles[0].id, "1");
        assert_eq!(build(&library(), "zzz").count, "0");
    }

    #[test]
    fn the_detail_counts_albums_where_the_server_says() {
        let shown = build(&library(), "");
        let details: Vec<_> = shown
            .tiles
            .iter()
            .map(|tile| tile.detail.as_str())
            .collect();
        assert_eq!(details, ["3 albums", "", "1 album"]);
    }
}
