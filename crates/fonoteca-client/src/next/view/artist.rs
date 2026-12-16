//! An artist's page without a window: the header, what is said about them, their top songs, and
//! their albums as shelves and as the sections of the Releases tab.

use std::borrow::Cow;
use std::path::PathBuf;

use opensubsonic::{AlbumID3, ArtistWithAlbumsID3, Child};

use crate::browse::{count, duration, own_albums_of, plain};
use crate::next::source::artist::{ArtistNotes, Relations};

/// More tiles than this do not fit a row of a shelf, so the shelf slides.
const SHELF_ROOM: usize = 6;
const FACT_SEPARATOR: &str = ", ";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Artwork {
    Cover,
    Person,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub cover: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Section {
    pub title: Cow<'static, str>,
    pub artwork: Artwork,
    /// The way to the Releases, which hold every album of the artist.
    pub has_see_all: bool,
    pub has_arrows: bool,
    pub tiles: Vec<Tile>,
}

#[derive(Debug, PartialEq)]
pub struct TopSong {
    pub title: String,
    pub album: String,
    pub length: String,
    pub is_loved: bool,
    pub cover: PathBuf,
}

#[derive(Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub album_count: String,
    pub picture: PathBuf,
    pub rating: i32,
    pub biography: Vec<String>,
    pub source: String,
    pub facts: Vec<(&'static str, String)>,
    pub top_songs: Vec<TopSong>,
    pub overview: Vec<Section>,
    pub about: Vec<Section>,
    pub releases: Vec<Section>,
}

/// The kinds of release, in the order the Releases tab lists them.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Album,
    Ep,
    Single,
    Compilation,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Album, Kind::Ep, Kind::Single, Kind::Compilation];

    fn title(self) -> &'static str {
        match self {
            Kind::Album => "Albums",
            Kind::Ep => "EPs",
            Kind::Single => "Singles",
            Kind::Compilation => "Compilations",
        }
    }

    /// A compilation is a compilation whatever else it is; what says nothing is an album.
    fn of(album: &AlbumID3) -> Kind {
        let has = |kind: &str| {
            album
                .release_types
                .iter()
                .any(|release| release.eq_ignore_ascii_case(kind))
        };
        if album.is_compilation == Some(true) || has("compilation") {
            Kind::Compilation
        } else if has("ep") {
            Kind::Ep
        } else if has("single") {
            Kind::Single
        } else {
            Kind::Album
        }
    }
}

pub fn build(page: &ArtistWithAlbumsID3, notes: &ArtistNotes, top_songs: &[Child]) -> Shown {
    let artist = &page.artist;
    let releases = releases(&page.album);
    let albums = releases
        .iter()
        .find(|section| section.title == Kind::Album.title());
    let overview = albums
        .map(|albums| {
            vec![Section {
                title: albums.title.clone(),
                artwork: Artwork::Cover,
                has_see_all: true,
                has_arrows: albums.has_arrows,
                tiles: albums.tiles.clone(),
            }]
        })
        .unwrap_or_default();
    Shown {
        name: artist.name.clone(),
        album_count: count(page.album.len(), "album", "albums"),
        picture: artist.cover_art.as_deref().unwrap_or_default().into(),
        rating: i32::from(notes.rating),
        biography: paragraphs(&notes.biography),
        source: notes.source.clone(),
        facts: facts(page, notes),
        top_songs: top_songs.iter().map(top_song).collect(),
        overview,
        about: similar(notes),
        releases,
    }
}

/// Members and groups go on the About tab; what the groups released with them, and who covers
/// them, on the Releases tab.
pub fn add_relations(shown: &mut Shown, relations: &Relations) {
    let section = |title: Cow<'static, str>, artwork, tiles: &[Tile]| {
        (!tiles.is_empty()).then(|| Section {
            title,
            artwork,
            has_see_all: false,
            has_arrows: tiles.len() > SHELF_ROOM,
            tiles: tiles.to_vec(),
        })
    };
    let people = [
        section("Members".into(), Artwork::Person, &relations.members),
        section("Groups".into(), Artwork::Person, &relations.groups),
    ];
    shown.about.splice(0..0, people.into_iter().flatten());
    let groups = relations
        .group_releases
        .iter()
        .filter_map(|(group, tiles)| {
            section(format!("With {group}").into(), Artwork::Cover, tiles)
        });
    shown.releases.extend(groups);
    let covers = format!("Covers of {}\u{2019}s songs", shown.name);
    shown
        .releases
        .extend(section(covers.into(), Artwork::Cover, &relations.covers));
}

/// The albums that are the artist's own and not compilations, oldest first, as a player starts
/// them.
pub fn own_albums(page: &ArtistWithAlbumsID3) -> Vec<&AlbumID3> {
    let mut own: Vec<&AlbumID3> = own_albums_of(&page.artist, &page.album).collect();
    own.sort_by_key(|album| album.year);
    own
}

fn paragraphs(biography: &str) -> Vec<String> {
    plain(biography)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

fn facts(page: &ArtistWithAlbumsID3, notes: &ArtistNotes) -> Vec<(&'static str, String)> {
    let plays: i64 = page.album.iter().filter_map(|album| album.play_count).sum();
    let mut genres: Vec<&str> = page
        .album
        .iter()
        .filter_map(|album| album.genre.as_deref())
        .collect();
    genres.sort_unstable();
    genres.dedup();
    let facts = [
        ("Born", notes.born.clone()),
        ("Country", notes.country.clone()),
        (
            "Plays",
            if plays > 0 {
                plays.to_string()
            } else {
                String::new()
            },
        ),
        ("Genres", genres.join(FACT_SEPARATOR)),
    ];
    facts
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect()
}

fn top_song(song: &Child) -> TopSong {
    TopSong {
        title: song.title.clone(),
        album: song.album.clone().unwrap_or_default(),
        length: song.duration.map(duration).unwrap_or_default(),
        is_loved: song.starred.is_some(),
        cover: song.cover_art.as_deref().unwrap_or_default().into(),
    }
}

fn similar(notes: &ArtistNotes) -> Vec<Section> {
    if notes.similar.is_empty() {
        return Vec::new();
    }
    vec![Section {
        title: "Similar artists".into(),
        artwork: Artwork::Person,
        has_see_all: false,
        has_arrows: notes.similar.len() > SHELF_ROOM,
        tiles: notes
            .similar
            .iter()
            .map(|artist| Tile {
                id: artist.id.clone(),
                title: artist.name.clone(),
                detail: String::new(),
                cover: artist.cover_art.as_deref().unwrap_or_default().into(),
            })
            .collect(),
    }]
}

/// Every album under its kind, the newest of each first; a kind with none is left out.
fn releases(albums: &[AlbumID3]) -> Vec<Section> {
    Kind::ALL
        .into_iter()
        .filter_map(|kind| {
            let mut of_kind: Vec<&AlbumID3> = albums
                .iter()
                .filter(|album| Kind::of(album) == kind)
                .collect();
            if of_kind.is_empty() {
                return None;
            }
            of_kind.sort_by_cached_key(|album| {
                (std::cmp::Reverse(album.year), album.name.to_lowercase())
            });
            Some(Section {
                title: kind.title().into(),
                artwork: Artwork::Cover,
                has_see_all: false,
                has_arrows: of_kind.len() > SHELF_ROOM,
                tiles: of_kind.into_iter().map(album_tile).collect(),
            })
        })
        .collect()
}

fn album_tile(album: &AlbumID3) -> Tile {
    Tile {
        id: album.id.clone(),
        title: album.name.clone(),
        detail: album.year.map(|year| year.to_string()).unwrap_or_default(),
        cover: album.cover_art.as_deref().unwrap_or_default().into(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn album(id: &str, year: i64, kinds: &[&str]) -> serde_json::Value {
        json!({
            "id": id, "name": format!("Album {id}"), "songCount": 1, "duration": 1,
            "created": "", "year": year, "releaseTypes": kinds, "genre": "Jazz", "playCount": 10,
            "artists": [{ "id": "a", "name": "Ana" }],
        })
    }

    fn page(albums: Vec<serde_json::Value>) -> ArtistWithAlbumsID3 {
        from_value(json!({ "id": "a", "name": "Ana", "album": albums })).unwrap()
    }

    #[test]
    fn releases_come_under_their_kind_newest_first() {
        let page = page(vec![
            album("1", 2010, &["album"]),
            album("2", 2020, &["ep"]),
            album("3", 2015, &[]),
            album("4", 2012, &["album", "compilation"]),
            album("5", 2018, &["Single"]),
        ]);
        let shown = build(&page, &ArtistNotes::default(), &[]);
        let titles: Vec<_> = shown
            .releases
            .iter()
            .map(|section| section.title.clone())
            .collect();
        assert_eq!(titles, ["Albums", "EPs", "Singles", "Compilations"]);
        let albums: Vec<_> = shown.releases[0]
            .tiles
            .iter()
            .map(|tile| tile.id.as_str())
            .collect();
        assert_eq!(albums, ["3", "1"]);
        assert_eq!(shown.album_count, "5 albums");
    }

    #[test]
    fn the_overview_shows_the_albums_with_the_way_to_the_rest() {
        let page = page(vec![album("1", 2010, &["ep"])]);
        assert!(
            build(&page, &ArtistNotes::default(), &[])
                .overview
                .is_empty()
        );
        let page = self::page(vec![album("1", 2010, &[])]);
        let overview = build(&page, &ArtistNotes::default(), &[]).overview;
        assert_eq!(overview.len(), 1);
        assert!(overview[0].has_see_all);
    }

    #[test]
    fn a_long_shelf_slides() {
        let many = (0..=SHELF_ROOM)
            .map(|at| album(&at.to_string(), 2000, &[]))
            .collect();
        let shown = build(&page(many), &ArtistNotes::default(), &[]);
        assert!(shown.releases[0].has_arrows);
        assert!(
            !build(
                &page(vec![album("1", 2000, &[])]),
                &ArtistNotes::default(),
                &[]
            )
            .releases[0]
                .has_arrows
        );
    }

    #[test]
    fn the_biography_is_plain_paragraphs() {
        let notes = ArtistNotes {
            biography: "<p>First &amp; best.</p>\n\n<p>Second.</p>".into(),
            ..ArtistNotes::default()
        };
        let shown = build(&page(vec![]), &notes, &[]);
        assert_eq!(shown.biography, ["First & best.", "Second."]);
        assert!(
            build(&page(vec![]), &ArtistNotes::default(), &[])
                .biography
                .is_empty()
        );
    }

    #[test]
    fn facts_say_only_what_is_known() {
        let page = page(vec![album("1", 2010, &[]), album("2", 2011, &[])]);
        let notes = ArtistNotes {
            born: "1980".into(),
            ..ArtistNotes::default()
        };
        let shown = build(&page, &notes, &[]);
        assert_eq!(
            shown.facts,
            [
                ("Born", "1980".to_owned()),
                ("Plays", "20".to_owned()),
                ("Genres", "Jazz".to_owned()),
            ]
        );
    }

    #[test]
    fn own_albums_leave_out_compilations_and_start_with_the_oldest() {
        let page = page(vec![
            album("1", 2020, &[]),
            album("2", 2010, &["compilation"]),
            album("3", 2005, &[]),
        ]);
        let ids: Vec<_> = own_albums(&page)
            .iter()
            .map(|album| album.id.as_str())
            .collect();
        assert_eq!(ids, ["3", "1"]);
    }

    #[test]
    fn a_top_song_shows_its_album_length_and_heart() {
        let song: Child = from_value(json!({
            "id": "s", "title": "Slow Hands", "album": "Salt", "duration": 245,
            "starred": "2026-01-01T00:00:00Z", "isDir": false,
        }))
        .unwrap();
        let shown = build(&page(vec![]), &ArtistNotes::default(), &[song]);
        assert_eq!(shown.top_songs[0].length, "4:05");
        assert!(shown.top_songs[0].is_loved);
        assert_eq!(shown.top_songs[0].album, "Salt");
    }
}
