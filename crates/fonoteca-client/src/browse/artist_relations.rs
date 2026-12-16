//! The artist page's band members, the groups an artist was in, a grid of each
//! group's releases they took part in, and the releases that cover their
//! songs. They come from Fonoteca's `fonotecaArtistRelations` extension and
//! are asked for in the background: the server may take seconds the first
//! time, so the page never waits, and an error or an empty answer shows
//! nothing.

use opensubsonic::{ArtistCovers, ArtistRelation, ArtistRelations, FONOTECA_ARTIST_RELATIONS};

use super::artist_page::{self, Tab};
use super::*;
use crate::GroupGrid;

const CENTURY: i64 = 100;
const DETAIL_SEPARATOR: &str = " \u{b7} ";

/// The years of a membership: "1963-65" within a century, "1998-2003"
/// across two, "1966" for one year, "since 1992" while it goes on, and
/// nothing where the server gives no years.
pub(super) fn years(begin: Option<i64>, end: Option<i64>) -> String {
    match (begin, end) {
        (Some(begin), Some(end)) if begin == end => begin.to_string(),
        (Some(begin), Some(end)) if end > begin && end / CENTURY == begin / CENTURY => {
            format!("{begin}-{:02}", end % CENTURY)
        }
        (Some(begin), Some(end)) => format!("{begin}-{end}"),
        (Some(begin), None) => format!("since {begin}"),
        (None, Some(end)) => format!("until {end}"),
        (None, None) => String::new(),
    }
}

/// The one line under a tile's name: the years, then the roles, either
/// alone where the other is missing. One line, so a long list of roles is
/// cut at its end and the years stay.
pub(crate) fn detail_line(relation: &ArtistRelation) -> String {
    let years = years(relation.begin, relation.end);
    let roles = relation.roles.join(", ");
    [years, roles]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(DETAIL_SEPARATOR)
}

/// The albums of `group` the artist is credited on that the library has,
/// newest first.
pub(super) fn group_albums<'a>(
    group: &ArtistRelation,
    library: &'a [AlbumID3],
) -> Vec<&'a AlbumID3> {
    let mut albums: Vec<&AlbumID3> = (group.album_ids.iter())
        .filter_map(|id| library.iter().find(|album| album.id == *id))
        .collect();
    albums.sort_by_key(|album| std::cmp::Reverse(album.year));
    albums
}

fn group_title(group: &ArtistRelation) -> String {
    format!("With {}", group.name)
}

fn covers_title(artist: &ArtistID3) -> String {
    format!("Covers of {}\u{2019}s songs", artist.name)
}

/// A round tile for a member or group: the name, then the years and the
/// roles, linking where the library has the artist and doing nothing where
/// it lacks them.
fn relation_tile(
    relation: &ArtistRelation,
    pictures: &HashMap<&str, &String>,
) -> (AlbumTile, Option<String>) {
    let id = relation.id.as_deref().filter(|id| !id.is_empty());
    let detail = Some(detail_line(relation)).filter(|line| !line.is_empty());
    let tile = AlbumTile {
        title: relation.name.as_str().into(),
        names: names(from_credits(
            detail.map(Credit::unlinked).into_iter().collect(),
        )),
        link: id
            .map(|id| format!("artist:{id}"))
            .unwrap_or_default()
            .into(),
        ..AlbumTile::default()
    };
    let picture = id
        .and_then(|id| pictures.get(id))
        .map(|cover| (*cover).clone());
    (tile, picture)
}

/// Asks for what the artist page's `tab` shows of the artist's relations,
/// where the server has them: the members and groups on the About tab, the
/// group grids and the covers on the Releases tab.
pub(super) fn ask(ui: &AppWindow, browser: &Shared, artist: &ArtistID3, tab: Tab) {
    if tab == Tab::Overview || !offers(&browser.borrow(), FONOTECA_ARTIST_RELATIONS) {
        return;
    }
    let id = artist.id.clone();
    aside(
        ui,
        browser,
        {
            let id = id.clone();
            move |client| {
                let id = id.clone();
                async move { client.get_artist_relations(&id).await }
            }
        },
        move |ui, browser, relations| match tab {
            Tab::About => show_people(ui, browser, &relations),
            _ => show_group_grids(ui, browser, &relations),
        },
    );
    if tab == Tab::Releases {
        let title = covers_title(artist);
        aside(
            ui,
            browser,
            move |client| {
                let id = id.clone();
                async move { client.get_artist_covers(&id, None).await }
            },
            move |ui, browser, covers| show_covers(ui, browser, &title, &covers),
        );
    }
}

/// The Members and Groups shelves.
fn show_people(ui: &AppWindow, browser: &Shared, relations: &ArtistRelations) {
    let tiles_of = |people: &[ArtistRelation]| {
        let b = browser.borrow();
        let pictures = artist_pictures(&b);
        (people.iter())
            .map(|person| relation_tile(person, &pictures))
            .collect()
    };
    artist_page::fill::<{ artist_page::MEMBERS }>(ui, browser, tiles_of(&relations.members));
    artist_page::fill::<{ artist_page::GROUPS }>(ui, browser, tiles_of(&relations.groups));
}

/// A grid for each group in the library that has albums the artist took part
/// in, the empty ones left out.
// ponytail: reads the albums from the library the app already holds; one that has
// not arrived yet leaves its grid out until the page is opened again.
fn show_group_grids(ui: &AppWindow, browser: &Shared, relations: &ArtistRelations) {
    let size = tile_pixels(ui);
    let (grids, wanted) = {
        let mut b = browser.borrow_mut();
        let mut grids = Vec::new();
        let (mut models, mut wanted) = (Vec::new(), Vec::new());
        for group in &relations.groups {
            let albums = group_albums(group, &b.library);
            if albums.is_empty() {
                continue;
            }
            let (model, missing) =
                artist_page::seen_tiles(&b, artist_page::year_tiles(&albums), size);
            grids.push(GroupGrid {
                title: group_title(group).into(),
                tiles: ModelRc::from(model.clone()),
            });
            models.push(model);
            wanted.push(missing);
        }
        b.artist_page.group_grids = models;
        (grids, wanted)
    };
    ui.set_artist_group_grids(ModelRc::new(VecModel::from(grids)));
    for (index, wanted) in wanted.into_iter().enumerate() {
        group_covers(browser, index, wanted, size);
    }
}

/// Fetches the covers `wanted` of the group grid at `index`, in order, while
/// it is still on the page.
fn group_covers(browser: &Shared, index: usize, wanted: Vec<(usize, String)>, size: u32) {
    let Some(tiles) = browser.borrow().artist_page.group_grids.get(index).cloned() else {
        return;
    };
    let (browser, visit) = (browser.clone(), browser.borrow().visit);
    slint::spawn_local(async move {
        for (row, cover) in wanted {
            let current = (browser.borrow().artist_page.group_grids.get(index))
                .is_some_and(|shown| Rc::ptr_eq(shown, &tiles));
            if !current {
                return;
            }
            let Some(image) = cover_art(&browser, Some(visit), cover, size).await else {
                return;
            };
            if let (Some(image), Some(mut tile)) = (image, tiles.row_data(row)) {
                tile.cover = image;
                tiles.set_row_data(row, tile);
            }
        }
    })
    .expect("the event loop is running");
}

/// The grid of albums that cover the artist's songs; none gives no grid.
fn show_covers(ui: &AppWindow, browser: &Shared, title: &str, covers: &ArtistCovers) {
    if covers.album.is_empty() {
        return;
    }
    let albums: Vec<&AlbumID3> = covers.album.iter().map(|covered| &covered.album).collect();
    ui.set_artist_covers_title(title.into());
    artist_page::fill::<{ artist_page::COVERS }>(
        ui,
        browser,
        artist_page::artist_named_tiles(&albums),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relation(json: &str) -> ArtistRelation {
        serde_json::from_str(&format!(r#"{{"name":"Cream","musicBrainzId":"m",{json}}}"#)).unwrap()
    }

    fn album(id: &str, year: Option<i64>) -> AlbumID3 {
        let year = year
            .map(|year| format!(r#","year":{year}"#))
            .unwrap_or_default();
        serde_json::from_str(&format!(
            r#"{{"id":"{id}","name":"{id}","songCount":1,"duration":1,"created":"2020-01-01"{year}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn years_are_short_within_a_century() {
        assert_eq!(years(Some(1963), Some(1965)), "1963-65");
        assert_eq!(years(Some(1966), Some(1968)), "1966-68");
        assert_eq!(years(Some(1999), Some(2003)), "1999-2003");
        assert_eq!(years(Some(1900), Some(1999)), "1900-99");
        assert_eq!(years(Some(2001), Some(2005)), "2001-05");
        assert_eq!(years(Some(1908), Some(1909)), "1908-09");
        assert_eq!(years(Some(1966), Some(1966)), "1966");
        assert_eq!(years(Some(1992), None), "since 1992");
        assert_eq!(years(None, Some(1968)), "until 1968");
        assert_eq!(years(None, None), "");
        assert_eq!(years(Some(1970), Some(1965)), "1970-1965");
    }

    #[test]
    fn a_tile_names_years_and_roles_and_links_only_a_library_artist() {
        let pictures = HashMap::new();
        let (tile, picture) = relation_tile(
            &relation(r#""id":"ar-2","begin":1966,"end":1968,"roles":["guitar","vocals"]"#),
            &pictures,
        );
        let lines: Vec<String> = tile.names.iter().map(|name| name.label.into()).collect();
        assert_eq!(lines, ["1966-68 \u{b7} guitar, vocals"]);
        assert_eq!(tile.link, "artist:ar-2");
        assert_eq!(picture, None);
        let covers = "pic".to_owned();
        let pictures = HashMap::from([("ar-2", &covers)]);
        let (tile, picture) = relation_tile(&relation(r#""id":"ar-2""#), &pictures);
        assert_eq!(picture.as_deref(), Some("pic"));
        assert_eq!(tile.names.row_count(), 0);
        for json in [r#""begin":1992"#, r#""id":"""#] {
            let (tile, _) = relation_tile(&relation(json), &pictures);
            assert_eq!(tile.link, "");
        }
        let (tile, _) = relation_tile(&relation(r#""begin":1992"#), &pictures);
        assert_eq!(tile.names.row_data(0).unwrap().label, "since 1992");
    }

    #[test]
    fn a_group_grid_has_the_albums_the_library_has_newest_first() {
        let library = [
            album("old", Some(1966)),
            album("new", Some(1968)),
            album("other", Some(2000)),
            album("undated", None),
        ];
        let ids = |json: &str| -> Vec<String> {
            let group = relation(json);
            (group_albums(&group, &library).iter())
                .map(|album| album.id.clone())
                .collect()
        };
        assert_eq!(
            ids(r#""albumIds":["old","gone","undated","new"]"#),
            ["new", "old", "undated"]
        );
        assert!(ids(r#""albumIds":["gone"]"#).is_empty());
        assert!(ids(r#""albumIds":[]"#).is_empty());
        assert!(ids(r#""begin":1966"#).is_empty());
    }

    #[test]
    fn headings_name_the_group_and_the_artist() {
        assert_eq!(group_title(&relation(r#""begin":1966"#)), "With Cream");
        let artist: ArtistID3 = serde_json::from_str(r#"{"id":"r1","name":"Mara"}"#).unwrap();
        assert_eq!(covers_title(&artist), "Covers of Mara\u{2019}s songs");
    }
}
