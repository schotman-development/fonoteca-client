//! The Artists page without a window: every artist as a tile, narrowed by what was typed.

use std::collections::HashMap;
use std::path::PathBuf;

use opensubsonic::ArtistID3;

use crate::browse::{count, filtered};
use crate::next::view::people_sort::PeopleSort;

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

/// The artists whose name has a word that starts with each word of `filter`, in `sort`'s order.
/// `plays` counts each artist's by id.
pub fn build(
    artists: &[ArtistID3],
    filter: &str,
    sort: PeopleSort,
    plays: &HashMap<String, i64>,
    allowed: Option<&[bool]>,
) -> Shown {
    let mut view = filtered(artists, filter, |artist| artist.name.clone());
    view.retain(|&at| allowed.is_none_or(|allowed| allowed.get(at).copied().unwrap_or(true)));
    view.sort_by_cached_key(|&at| artists[at].name.to_lowercase());
    let view = sort.arrange(view, |at| plays.get(&artists[at].id).copied().unwrap_or(0));
    let tiles: Vec<ArtistTile> = view.into_iter().map(|at| tile_of(&artists[at])).collect();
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
        let shown = build(&library(), "", PeopleSort::default(), &HashMap::new(), None);
        let names: Vec<_> = shown.tiles.iter().map(|tile| tile.name.as_str()).collect();
        assert_eq!(names, ["mara Eklund", "Oskar Brandt", "Wren Callaway"]);
        assert_eq!(shown.count, "3");
    }

    #[test]
    fn the_most_played_come_first_and_ties_keep_the_name_order() {
        let plays = HashMap::from([("2".to_owned(), 5)]);
        let shown = build(&library(), "", PeopleSort::saved(1, true), &plays, None);
        let ids: Vec<_> = shown.tiles.iter().map(|tile| tile.id.as_str()).collect();
        assert_eq!(ids, ["2", "1", "3"]);
    }

    #[test]
    fn the_filters_leave_out_the_artists_they_do_not_allow() {
        let allowed = [true, false, true];
        let shown = build(
            &library(),
            "",
            PeopleSort::default(),
            &HashMap::new(),
            Some(&allowed),
        );
        let names: Vec<_> = shown.tiles.iter().map(|tile| tile.name.as_str()).collect();
        assert_eq!(names, ["Oskar Brandt", "Wren Callaway"]);
    }

    #[test]
    fn the_filter_matches_the_start_of_each_word() {
        let shown = build(
            &library(),
            "ek ma",
            PeopleSort::default(),
            &HashMap::new(),
            None,
        );
        assert_eq!(shown.tiles.len(), 1);
        assert_eq!(shown.tiles[0].id, "1");
        assert_eq!(
            build(
                &library(),
                "zzz",
                PeopleSort::default(),
                &HashMap::new(),
                None
            )
            .count,
            "0"
        );
    }

    #[test]
    fn the_detail_counts_albums_where_the_server_says() {
        let shown = build(&library(), "", PeopleSort::default(), &HashMap::new(), None);
        let details: Vec<_> = shown
            .tiles
            .iter()
            .map(|tile| tile.detail.as_str())
            .collect();
        assert_eq!(details, ["3 albums", "", "1 album"]);
    }
}
