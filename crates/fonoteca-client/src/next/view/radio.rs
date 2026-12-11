//! The radio screens without a window: which shelves and stations they show, and which popup or
//! dialog is open.

use std::collections::HashMap;

use opensubsonic::{CatalogueStation, Genre, InternetRadioStation};
use radiobrowser::Station;

use crate::browse::{
    GENRES, albums_per_genre, catalogue_cover, catalogue_summary, directory_title, genre_key,
    genre_ranks, genre_title, language_title, saved_station_summary, shelf_place,
    short_country_name, station_summary, stream_address, streams_one,
};
use crate::catalogue;
use crate::rows::Tile;

const OWN_TITLE: &str = "Your stations";
/// A shelf with more stations than this gets the arrows that slide it.
const FITS_WITHOUT_ARROWS: usize = 4;

/// What the source has answered so far.
#[derive(Default)]
pub struct Stations {
    pub saved: Vec<InternetRadioStation>,
    pub catalogue: Vec<CatalogueStation>,
    /// The directory's shelves that came, each by its number among `shelf_ids`.
    pub directory: Vec<(usize, Vec<Station>)>,
    pub genres: Vec<Genre>,
    /// The countries' names by code.
    pub countries: HashMap<String, String>,
    pub language_names: Vec<String>,
}

/// A station as a tile shows it, with what playing, saving and editing it need.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownStation {
    pub name: String,
    pub detail: String,
    pub cover: String,
    pub is_saved: bool,
    pub stream: String,
    /// Every address it may be saved under.
    pub streams: Vec<String>,
    pub home_page: String,
    /// Set on the listener's own stations only.
    pub saved_id: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Shelf {
    pub title: String,
    /// The page that lists more of the shelf, for the directory's shelves.
    pub see_all: Option<String>,
    pub has_arrows: bool,
    pub stations: Vec<ShownStation>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Overlay {
    #[default]
    Nothing,
    Languages,
    /// The menu of the station at `index` of `shelf`, at `x` and `y` in the window.
    StationMenu {
        shelf: usize,
        index: usize,
        x: f32,
        y: f32,
    },
    NewStation,
    EditStation {
        id: String,
    },
}

/// The directory's shelves there are to ask for: a number and the id the directory knows.
pub fn shelf_ids(local: Option<&str>) -> Vec<(usize, String)> {
    let genres = GENRES.iter().map(|(_, tag)| (*tag).to_owned());
    let local = local.map(|code| format!("@{code}"));
    genres.chain(local).enumerate().collect()
}

/// Ticks a language, or unticks it, keeping the order they were picked in.
pub fn toggle_language(picked: &mut Vec<String>, name: &str, chosen: bool) {
    picked.retain(|language| language != name);
    if chosen {
        picked.push(name.to_owned());
    }
}

/// Each language the list offers, as written there, and whether it is ticked.
pub fn language_choices(names: &[String], picked: &[String]) -> Vec<(String, bool)> {
    names
        .iter()
        .map(|name| (language_title(name), picked.contains(name)))
        .collect()
}

/// The radio page: the listener's own stations, the curated ones, then the directory's.
pub fn shelves(stations: &Stations, picked: &[String], local: Option<&str>) -> Vec<Shelf> {
    let own = (!stations.saved.is_empty())
        .then(|| shelf(OWN_TITLE.to_owned(), None, own_stations(&stations.saved)));
    own.into_iter()
        .chain(curated_shelves(stations, picked, local))
        .chain(directory_shelves(stations, local))
        .collect()
}

/// The listener's own stations.
pub fn own_stations(saved: &[InternetRadioStation]) -> Vec<ShownStation> {
    saved
        .iter()
        .enumerate()
        .map(|(row, station)| own_station(station, row))
        .collect()
}

/// The stations of a genre's or country's page.
pub fn page_stations(stations: &Stations, found: &[Station]) -> Vec<ShownStation> {
    found
        .iter()
        .map(|station| directory_station(stations, station))
        .collect()
}

pub fn page_title(stations: &Stations, id: &str) -> String {
    directory_title(&stations.countries, id)
}

fn shelf(title: String, see_all: Option<String>, stations: Vec<ShownStation>) -> Shelf {
    Shelf {
        title,
        see_all,
        has_arrows: stations.len() > FITS_WITHOUT_ARROWS,
        stations,
    }
}

fn curated_shelves(stations: &Stations, picked: &[String], local: Option<&str>) -> Vec<Shelf> {
    let albums = albums_per_genre(&stations.genres);
    let albums_in = |genre: &str| albums.get(&genre_key(genre)).copied().unwrap_or(0);
    catalogue::shelves(&stations.catalogue, picked, local, albums_in, genre_title)
        .into_iter()
        .map(|found| {
            let curated = found
                .stations
                .iter()
                .map(|&place| curated_station(stations, &stations.catalogue[place]))
                .collect();
            shelf(found.title, None, curated)
        })
        .collect()
}

fn directory_shelves(stations: &Stations, local: Option<&str>) -> Vec<Shelf> {
    let ranks = genre_ranks(&stations.genres);
    let ids = shelf_ids(local);
    let mut found: Vec<_> = stations
        .directory
        .iter()
        .filter(|(_, found)| !found.is_empty())
        .collect();
    found.sort_by_key(|(number, _)| shelf_place(&ranks, *number));
    found
        .into_iter()
        .filter_map(|(number, found)| {
            let (_, id) = ids.get(*number)?;
            Some(shelf(
                page_title(stations, id),
                Some(id.clone()),
                page_stations(stations, found),
            ))
        })
        .collect()
}

fn detail_of(tile: &Tile) -> String {
    tile.names
        .first()
        .map(|name| name.label.clone())
        .unwrap_or_default()
}

fn own_station(station: &InternetRadioStation, row: usize) -> ShownStation {
    let tile = saved_station_summary(station, row);
    ShownStation {
        detail: detail_of(&tile),
        name: tile.title,
        cover: station.cover_art.clone().unwrap_or_default(),
        is_saved: false,
        stream: station.stream_url.clone(),
        streams: vec![station.stream_url.clone()],
        home_page: station.home_page_url.clone().unwrap_or_default(),
        saved_id: Some(station.id.clone()),
    }
}

fn curated_station(stations: &Stations, station: &CatalogueStation) -> ShownStation {
    let tile = catalogue_summary(station);
    let streams = vec![station.stream_url.clone()];
    ShownStation {
        detail: detail_of(&tile),
        name: tile.title,
        cover: catalogue_cover(station),
        is_saved: streams_one(&stations.saved, &streams),
        stream: station.stream_url.clone(),
        streams,
        home_page: station.home_page_url.clone().unwrap_or_default(),
        saved_id: None,
    }
}

fn directory_station(stations: &Stations, station: &Station) -> ShownStation {
    let country = short_country_name(&stations.countries, &station.countrycode);
    let tile = station_summary(station, country);
    let streams = vec![stream_address(station).to_owned(), station.url.clone()];
    ShownStation {
        detail: detail_of(&tile),
        name: tile.title,
        cover: station.favicon.clone(),
        is_saved: streams_one(&stations.saved, &streams),
        stream: stream_address(station).to_owned(),
        streams,
        home_page: station.homepage.trim().to_owned(),
        saved_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(stream: &str) -> InternetRadioStation {
        InternetRadioStation {
            id: "r1".into(),
            name: "Mine".into(),
            stream_url: stream.into(),
            home_page_url: Some("https://mine.example/".into()),
            cover_art: None,
            country_code: None,
            language_codes: Vec::new(),
            genres: Vec::new(),
        }
    }

    fn found(name: &str, url: &str) -> Station {
        Station {
            name: format!(" {name} "),
            url: url.into(),
            countrycode: "NL".into(),
            ..Station::default()
        }
    }

    fn jazz() -> usize {
        GENRES.iter().position(|(_, tag)| *tag == "jazz").unwrap()
    }

    fn stations() -> Stations {
        let mut stations = Stations {
            saved: vec![saved("https://a.example/live")],
            countries: HashMap::from([("NL".into(), "The Netherlands".into())]),
            ..Stations::default()
        };
        let local = GENRES.len();
        stations.directory = vec![
            (jazz(), vec![found("Jazz", "https://a.example/live")]),
            (1, Vec::new()),
            (local, vec![found("Near", "https://b.example/live")]),
            (0, vec![found("Top", "https://c.example/live")]),
        ];
        stations
    }

    #[test]
    fn own_stations_lead_then_the_top_the_local_and_the_genres() {
        let shelves = shelves(&stations(), &[], Some("NL"));
        let titles: Vec<_> = shelves.iter().map(|shelf| shelf.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Your stations",
                "Top worldwide",
                "Top in the Netherlands",
                "Jazz"
            ]
        );
        assert_eq!(shelves[0].see_all, None);
        assert_eq!(shelves[0].stations[0].saved_id.as_deref(), Some("r1"));
        assert_eq!(shelves[0].stations[0].detail, "mine.example");
        assert_eq!(shelves[2].see_all.as_deref(), Some("@NL"));
        assert_eq!(shelves[3].see_all.as_deref(), Some("jazz"));
    }

    #[test]
    fn a_directory_station_says_its_country_and_whether_it_is_kept() {
        let shelves = shelves(&stations(), &[], Some("NL"));
        let kept = &shelves[3].stations[0];
        assert_eq!(
            (kept.name.as_str(), kept.detail.as_str()),
            ("Jazz", "Netherlands")
        );
        assert!(kept.is_saved);
        assert!(!shelves[1].stations[0].is_saved);
    }

    #[test]
    fn without_own_stations_there_is_no_shelf_for_them() {
        let nothing = Stations::default();
        assert!(shelves(&nothing, &[], None).is_empty());
    }

    #[test]
    fn the_local_shelf_is_asked_for_only_where_the_country_is_known() {
        assert_eq!(shelf_ids(None).len(), GENRES.len());
        assert_eq!(
            shelf_ids(Some("NL")).last(),
            Some(&(GENRES.len(), "@NL".to_owned()))
        );
    }

    #[test]
    fn languages_keep_the_order_they_were_picked_in() {
        let mut picked = Vec::new();
        toggle_language(&mut picked, "dutch", true);
        toggle_language(&mut picked, "english", true);
        toggle_language(&mut picked, "dutch", true);
        assert_eq!(picked, ["english", "dutch"]);
        toggle_language(&mut picked, "english", false);
        assert_eq!(
            language_choices(&["dutch".into(), "swiss german".into()], &picked),
            [
                ("Dutch".to_owned(), true),
                ("Swiss German".to_owned(), false)
            ]
        );
    }
}
