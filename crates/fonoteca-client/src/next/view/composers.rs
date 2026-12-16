//! The Composers page without a window: every composer as a tile, narrowed by what was typed.

use std::path::PathBuf;

use opensubsonic::Composer;

use crate::browse::{count, filtered};
use crate::next::view::people_sort::PeopleSort;

#[derive(Debug, PartialEq)]
pub struct ComposerTile {
    pub id: String,
    pub name: String,
    /// How many compositions they have, where the server says.
    pub detail: String,
    pub cover: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub count: String,
    pub tiles: Vec<ComposerTile>,
}

/// The composers whose name has a word that starts with each word of `filter`, in `sort`'s
/// order. By name is the server's, which goes by their sort name: "Bach, Johann Sebastian" comes
/// before "Beethoven".
pub fn build(
    composers: &[Composer],
    filter: &str,
    sort: PeopleSort,
    allowed: Option<&[bool]>,
) -> Shown {
    let mut view = filtered(composers, filter, |composer| composer.name.clone());
    view.retain(|&at| allowed.is_none_or(|allowed| allowed.get(at).copied().unwrap_or(true)));
    let view = sort.arrange(view, |at| composers[at].play_count.unwrap_or(0));
    let tiles: Vec<ComposerTile> = view.into_iter().map(|at| tile_of(&composers[at])).collect();
    Shown {
        count: tiles.len().to_string(),
        tiles,
    }
}

fn tile_of(composer: &Composer) -> ComposerTile {
    ComposerTile {
        id: composer.id.clone(),
        name: composer.name.clone(),
        detail: composer
            .composition_count
            .and_then(|pieces| usize::try_from(pieces).ok())
            .map(|pieces| count(pieces, "composition", "compositions"))
            .unwrap_or_default(),
        cover: composer.cover_art.as_deref().unwrap_or_default().into(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn composer(id: &str, name: &str, pieces: Option<i64>) -> Composer {
        from_value(json!({ "id": id, "name": name, "compositionCount": pieces })).unwrap()
    }

    fn library() -> Vec<Composer> {
        vec![
            composer("1", "Johann Sebastian Bach", Some(3)),
            composer("2", "Ludwig van Beethoven", Some(1)),
            composer("3", "Maurice Ravel", None),
        ]
    }

    #[test]
    fn the_filters_leave_out_the_composers_they_do_not_allow() {
        let allowed = [false; 3];
        let shown = build(&library(), "", PeopleSort::default(), Some(&allowed));
        assert_eq!(shown.count, "0");
    }

    #[test]
    fn composers_keep_the_order_the_server_gives() {
        let shown = build(&library(), "", PeopleSort::default(), None);
        let names: Vec<_> = shown.tiles.iter().map(|tile| tile.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Johann Sebastian Bach",
                "Ludwig van Beethoven",
                "Maurice Ravel"
            ]
        );
        assert_eq!(shown.count, "3");
    }

    #[test]
    fn the_filter_matches_the_start_of_each_word() {
        let shown = build(&library(), "van beet", PeopleSort::default(), None);
        assert_eq!(shown.tiles.len(), 1);
        assert_eq!(shown.tiles[0].id, "2");
        assert_eq!(
            build(&library(), "zzz", PeopleSort::default(), None).count,
            "0"
        );
    }

    #[test]
    fn the_detail_counts_compositions_where_the_server_says() {
        let shown = build(&library(), "", PeopleSort::default(), None);
        let details: Vec<_> = shown
            .tiles
            .iter()
            .map(|tile| tile.detail.as_str())
            .collect();
        assert_eq!(details, ["3 compositions", "1 composition", ""]);
    }
}
