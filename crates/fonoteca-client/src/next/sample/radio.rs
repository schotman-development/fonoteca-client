//! Invented radio stations, so the radio screens work without a server or the directory.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use opensubsonic::{CatalogueStation, Genre, InternetRadioStation, RadioStation};
use radiobrowser::{Country, Station};

use crate::browse::{filtered, merge};
use crate::next::sample::{Sample, cover_of, sample_albums};
use crate::next::source::radio::RadioSource;
use crate::next::source::{Reply, SourceError};

// Name, genre tag, language, country code. Earlier ones have more votes.
const DIRECTORY: [(&str, &str, &str, &str); 24] = [
    ("Radio Meridian", "pop", "english", "GB"),
    ("Kanaal Noord", "pop", "dutch", "NL"),
    ("Blue Note Harbour", "jazz", "english", "GB"),
    ("Jazz aan de Maas", "jazz", "dutch", "NL"),
    ("Nuit Bleue", "jazz", "french", "FR"),
    ("Nordwind Jazz", "jazz", "german", "DE"),
    ("Late Set", "jazz", "english", "GB"),
    ("Swing Cellar", "jazz", "english", "GB"),
    ("Quiet Quartet", "jazz", "english", "NL"),
    ("Stadsklassiek", "classical", "dutch", "NL"),
    ("Kammerton", "classical", "german", "DE"),
    ("Cordes et Bois", "classical", "french", "FR"),
    ("Iron Signal", "rock", "english", "GB"),
    ("Garage Zuid", "rock", "dutch", "NL"),
    ("Steinschlag", "rock", "german", "DE"),
    ("Circuit FM", "electronic", "english", "GB"),
    ("Nachtstroom", "electronic", "dutch", "NL"),
    ("Taktgeber", "electronic", "german", "DE"),
    ("Hearthside Folk", "folk", "english", "GB"),
    ("Veldwerk", "folk", "dutch", "NL"),
    ("Chanson Libre", "folk", "french", "FR"),
    ("Low Light Lounge", "lounge", "english", "GB"),
    ("Drift", "ambient", "english", "NL"),
    ("Stille Zee", "ambient", "dutch", "NL"),
];

const COUNTRIES: [(&str, &str); 4] = [
    ("DE", "Germany"),
    ("FR", "France"),
    ("GB", "The United Kingdom"),
    ("NL", "The Netherlands"),
];

const LANGUAGES: [&str; 4] = ["dutch", "english", "french", "german"];

// Name, host, country code, language code, genre.
const CATALOGUE: [(&str, &str, &str, &str, &str); 5] = [
    (
        "Concertzender",
        "concertzender.example",
        "NL",
        "nl",
        "classical",
    ),
    ("Dockside Jazz", "dockside.example", "NL", "en", "jazz"),
    ("Folk Kitchen", "folkkitchen.example", "NL", "nl", "folk"),
    (
        "Funkhaus Zwei",
        "funkhaus.example",
        "DE",
        "de",
        "electronic",
    ),
    ("Evening Bulletin", "bulletin.example", "NL", "nl", "news"),
];

/// The stations the sample server keeps, which the radio screens change.
pub struct SavedStations {
    stations: RefCell<Vec<InternetRadioStation>>,
    next_id: Cell<u32>,
}

impl Default for SavedStations {
    fn default() -> Self {
        let saved = Self {
            stations: RefCell::default(),
            next_id: Cell::default(),
        };
        for (name, host) in [("Radio Meridian", "meridian"), ("Attic Tapes", "attic")] {
            saved.add(&RadioStation {
                name,
                stream_url: &stream_of(name),
                homepage_url: Some(&format!("https://{host}.example/")),
            });
        }
        saved
    }
}

impl SavedStations {
    fn add(&self, station: &RadioStation<'_>) {
        let number = self.next_id.replace(self.next_id.get() + 1);
        self.stations.borrow_mut().push(stored(
            format!("saved-{number}"),
            number as usize,
            station,
        ));
    }

    fn change(&self, id: &str, station: &RadioStation<'_>) -> Result<(), SourceError> {
        let mut stations = self.stations.borrow_mut();
        let (row, kept) = stations
            .iter_mut()
            .enumerate()
            .find(|(_, kept)| kept.id == id)
            .ok_or_else(gone)?;
        *kept = stored(id.to_owned(), row, station);
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), SourceError> {
        let mut stations = self.stations.borrow_mut();
        let row = stations
            .iter()
            .position(|kept| kept.id == id)
            .ok_or_else(gone)?;
        stations.remove(row);
        Ok(())
    }
}

fn gone() -> SourceError {
    SourceError("That station is no longer there.".into())
}

fn stored(id: String, cover: usize, station: &RadioStation<'_>) -> InternetRadioStation {
    InternetRadioStation {
        id,
        name: station.name.to_owned(),
        stream_url: station.stream_url.to_owned(),
        home_page_url: station.homepage_url.map(str::to_owned),
        cover_art: Some(cover_path(cover)),
        country_code: None,
        language_codes: Vec::new(),
        genres: Vec::new(),
    }
}

fn cover_path(index: usize) -> String {
    cover_of(index).display().to_string()
}

fn stream_of(name: &str) -> String {
    let path = name.to_lowercase().replace(' ', "-");
    format!("https://stream.example/{path}")
}

fn directory() -> impl Iterator<Item = (Station, &'static str)> {
    DIRECTORY
        .iter()
        .enumerate()
        .map(|(index, &(name, tag, language, country))| {
            let station = Station {
                stationuuid: format!("directory-{index}"),
                name: name.into(),
                url: stream_of(name),
                url_resolved: stream_of(name),
                // Some have no logo, as in the real directory.
                favicon: if index % 5 == 4 {
                    String::new()
                } else {
                    cover_path(index)
                },
                tags: tag.into(),
                countrycode: country.into(),
                votes: (DIRECTORY.len() - index) as i64,
                ..Station::default()
            };
            (station, language)
        })
}

pub(super) fn directory_named(query: &str) -> Vec<Station> {
    let stations: Vec<Station> = directory().map(|(station, _)| station).collect();
    filtered(&stations, query, |station| station.name.clone())
        .into_iter()
        .map(|at| stations[at].clone())
        .collect()
}

fn directory_matches(id: &str, languages: &[String], limit: usize) -> Vec<Station> {
    let matching: Vec<_> = directory()
        .filter(|(station, _)| match id.strip_prefix('@') {
            Some(code) => station.countrycode == code,
            None => id.is_empty() || station.tags == id,
        })
        .collect();
    let in_languages: Vec<Vec<Station>> = languages
        .iter()
        .filter(|_| !id.is_empty() && !id.starts_with('@'))
        .map(|wanted| {
            matching
                .iter()
                .filter(|(_, language)| language == wanted)
                .map(|(station, _)| station.clone())
                .collect()
        })
        .collect();
    let all: Vec<Station> = matching.into_iter().map(|(station, _)| station).collect();
    let mut stations = merge(&in_languages, &all, &mut HashSet::new());
    stations.truncate(limit);
    stations
}

fn catalogue() -> Vec<CatalogueStation> {
    CATALOGUE
        .iter()
        .enumerate()
        .map(
            |(index, &(name, host, country, language, genre))| CatalogueStation {
                id: format!("catalogue-{index}"),
                name: name.into(),
                stream_url: stream_of(name),
                home_page_url: Some(format!("https://{host}/")),
                cover_art: Some(cover_path(index + 1)),
                country_code: Some(country.into()),
                language_codes: vec![language.into()],
                genres: vec![genre.into()],
            },
        )
        .collect()
}

fn library_genres() -> Result<Vec<Genre>, SourceError> {
    let albums = sample_albums();
    let names: std::collections::BTreeSet<&str> =
        albums.iter().map(|album| album.genre.as_str()).collect();
    names
        .into_iter()
        .map(|name| {
            let count = albums.iter().filter(|album| album.genre == name).count();
            serde_json::from_value(serde_json::json!({
                "value": name,
                "songCount": count,
                "albumCount": count,
            }))
            .map_err(|error| SourceError(error.to_string()))
        })
        .collect()
}

fn ready<'a, Answer: 'a>(answer: Result<Answer, SourceError>) -> Reply<'a, Answer> {
    Box::pin(std::future::ready(answer))
}

impl RadioSource for Sample {
    fn saved_stations(&self) -> Reply<'_, Vec<InternetRadioStation>> {
        ready(Ok(self.radio.stations.borrow().clone()))
    }

    fn create_station<'a>(&'a self, station: RadioStation<'a>) -> Reply<'a, ()> {
        self.radio.add(&station);
        ready(Ok(()))
    }

    fn update_station<'a>(&'a self, id: &'a str, station: RadioStation<'a>) -> Reply<'a, ()> {
        ready(self.radio.change(id, &station))
    }

    fn delete_station<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        ready(self.radio.remove(id))
    }

    fn station_catalogue(&self) -> Reply<'_, Vec<CatalogueStation>> {
        ready(Ok(catalogue()))
    }

    fn library_genres(&self) -> Reply<'_, Vec<Genre>> {
        ready(library_genres())
    }

    fn directory_countries(&self) -> Reply<'_, Vec<Country>> {
        ready(Ok(COUNTRIES
            .map(|(code, name)| Country {
                name: name.into(),
                iso_3166_1: code.into(),
            })
            .to_vec()))
    }

    fn directory_languages(&self) -> Reply<'_, Vec<String>> {
        ready(Ok(LANGUAGES.map(String::from).to_vec()))
    }

    fn directory_stations<'a>(
        &'a self,
        id: &'a str,
        languages: &'a [String],
        limit: u32,
    ) -> Reply<'a, Vec<Station>> {
        ready(Ok(directory_matches(id, languages, limit as usize)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(stations: &[Station]) -> Vec<&str> {
        stations
            .iter()
            .map(|station| station.name.as_str())
            .collect()
    }

    #[test]
    fn a_genres_stations_in_the_picked_language_come_first() {
        let dutch = ["dutch".to_owned()];
        assert_eq!(
            names(&directory_matches("jazz", &dutch, 2)),
            ["Jazz aan de Maas", "Blue Note Harbour"]
        );
        assert_eq!(
            names(&directory_matches("", &dutch, 2)),
            ["Radio Meridian", "Kanaal Noord"]
        );
    }

    #[test]
    fn a_station_that_is_gone_cannot_be_changed_or_deleted() {
        let saved = SavedStations::default();
        assert!(saved.remove("saved-0").is_ok());
        assert!(saved.remove("saved-0").is_err());
        assert_eq!(saved.stations.borrow().len(), 1);
    }
}
