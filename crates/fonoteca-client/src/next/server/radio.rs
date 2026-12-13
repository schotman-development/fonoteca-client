//! The server's own and curated radio stations, and the open radio directory.

mod logos;

use std::collections::HashSet;
use std::sync::Arc;

use opensubsonic::{CatalogueStation, Genre, InternetRadioStation, RadioStation};
use radiobrowser::{Country, Station};

use crate::browse::{RADIO_CATALOGUE, USER_AGENT, in_languages, merge, worldwide};
use crate::next::server::ServerSource;
use crate::next::server::covers::Covers;
use crate::next::server::session::failed;
use crate::next::source::radio::RadioSource;
use crate::next::source::{Reply, SourceError};

fn directory() -> Result<Arc<radiobrowser::Client>, SourceError> {
    let client = radiobrowser::Client::new(USER_AGENT);
    client
        .map(Arc::new)
        .map_err(|error| SourceError(format!("The radio directory didn't answer: {error}")))
}

fn directory_failed(error: radiobrowser::Error) -> SourceError {
    SourceError(format!("The radio directory didn't answer: {error}"))
}

/// A catalogue station draws its logo from the cover it names, or else from its own id.
fn localize_catalogue(covers: &Covers, stations: &mut [CatalogueStation]) -> Vec<String> {
    stations
        .iter_mut()
        .map(|station| {
            let id = crate::browse::catalogue_cover(station);
            station.cover_art = Some(covers.path_of(&id).display().to_string());
            id
        })
        .collect()
}

/// A genre's stations in the languages asked for come first, then the most voted ones, each once.
async fn stations_of_shelf(
    directory: &radiobrowser::Client,
    id: &str,
    languages: &[String],
    limit: u32,
) -> radiobrowser::Result<Vec<Station>> {
    let lists = in_languages(directory, id, languages, limit).await?;
    let mut seen = HashSet::new();
    let mut stations = merge(&lists, &[], &mut seen);
    if stations.len() < limit as usize {
        let rest = worldwide(directory, id, 0, limit).await?;
        stations.extend(merge(&[], &rest, &mut seen));
    }
    stations.truncate(limit as usize);
    Ok(stations)
}

/// The names of the languages stations speak, in order; those without an ISO code are no language.
fn language_names(languages: Vec<radiobrowser::Language>) -> Vec<String> {
    let mut names: Vec<String> = languages
        .into_iter()
        .filter(|language| language.iso_639.is_some())
        .map(|language| language.name)
        .collect();
    names.sort();
    names.dedup();
    names
}

impl RadioSource for ServerSource {
    fn saved_stations(&self) -> Reply<'_, Vec<InternetRadioStation>> {
        Box::pin(async move {
            let session = self.session()?;
            let mut list = session
                .read(async |client| client.get_internet_radio_stations().await)
                .await?
                .internet_radio_station;
            let ids: Vec<String> = list
                .iter_mut()
                .filter_map(|station| session.covers.localize(&mut station.cover_art))
                .collect();
            session.covers.keep(ids).await;
            Ok(list)
        })
    }

    fn create_station<'a>(&'a self, station: RadioStation<'a>) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            let created = session.client.create_internet_radio_station(&station).await;
            created.map_err(failed)
        })
    }

    fn update_station<'a>(&'a self, id: &'a str, station: RadioStation<'a>) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            let updated = session
                .client
                .update_internet_radio_station(id, &station)
                .await;
            updated.map_err(failed)
        })
    }

    fn delete_station<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            session
                .client
                .delete_internet_radio_station(id)
                .await
                .map_err(failed)
        })
    }

    /// Only Fonoteca has a curated catalogue; another server has none, which is no failure.
    fn station_catalogue(&self) -> Reply<'_, Vec<CatalogueStation>> {
        Box::pin(async move {
            let session = self.session()?;
            if !session.client.supports(RADIO_CATALOGUE) {
                return Ok(Vec::new());
            }
            let mut list = session
                .read(async |client| client.get_radio_catalogue().await)
                .await?
                .internet_radio_station;
            let ids = localize_catalogue(&session.covers, &mut list);
            session.covers.keep(ids).await;
            Ok(list)
        })
    }

    fn library_genres(&self) -> Reply<'_, Vec<Genre>> {
        Box::pin(async move {
            let session = self.session()?;
            let genres = session
                .read(async |client| client.get_genres().await)
                .await?;
            Ok(genres.genre)
        })
    }

    fn directory_countries(&self) -> Reply<'_, Vec<Country>> {
        Box::pin(async move { directory()?.countries().await.map_err(directory_failed) })
    }

    fn directory_languages(&self) -> Reply<'_, Vec<String>> {
        Box::pin(async move {
            let languages = directory()?.languages().await;
            languages.map(language_names).map_err(directory_failed)
        })
    }

    fn directory_stations<'a>(
        &'a self,
        id: &'a str,
        languages: &'a [String],
        limit: u32,
    ) -> Reply<'a, Vec<Station>> {
        Box::pin(async move {
            let session = self.session()?;
            let directory = directory()?;
            let mut stations = stations_of_shelf(&directory, id, languages, limit)
                .await
                .map_err(directory_failed)?;
            let missing = logos::localize(&session.covers, &mut stations);
            logos::keep(&directory, missing).await;
            Ok(stations)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::covers;

    fn catalogue_station(id: &str, cover_art: Option<&str>) -> CatalogueStation {
        CatalogueStation {
            id: id.into(),
            name: id.into(),
            stream_url: "https://stream.example/".into(),
            home_page_url: None,
            cover_art: cover_art.map(str::to_owned),
            country_code: None,
            language_codes: Vec::new(),
            genres: Vec::new(),
        }
    }

    #[test]
    fn a_catalogue_station_without_a_cover_shows_the_one_the_server_keeps_under_its_id() {
        let covers = covers();
        let mut stations = [
            catalogue_station("c1", Some("art-9")),
            catalogue_station("c2", None),
        ];
        let ids = localize_catalogue(&covers, &mut stations);
        assert_eq!(ids, ["art-9", "c2"]);
        assert_eq!(
            stations[1].cover_art,
            Some(covers.path_of("c2").display().to_string())
        );
    }

    #[test]
    fn languages_are_those_with_a_code_once_each_in_order() {
        let language = |name: &str, code: Option<&str>| radiobrowser::Language {
            name: name.into(),
            iso_639: code.map(str::to_owned),
            stationcount: 1,
        };
        let names = language_names(vec![
            language("french", Some("fr")),
            language("dutch", Some("nl")),
            language("klingon", None),
            language("dutch", Some("nl")),
        ]);
        assert_eq!(names, ["dutch", "french"]);
    }

    #[test]
    fn a_saved_station_from_navidrome_has_no_cover_to_fetch() {
        let covers = covers();
        let mut stations: opensubsonic::InternetRadioStations = crate::next::server::tests::fixture(
            "getInternetRadioStations.json",
            "internetRadioStations",
        );
        let ids: Vec<String> = stations
            .internet_radio_station
            .iter_mut()
            .filter_map(|station| covers.localize(&mut station.cover_art))
            .collect();
        assert!(ids.is_empty());
        assert_eq!(stations.internet_radio_station[0].name, "Test FM");
        assert_eq!(stations.internet_radio_station[0].cover_art, None);
    }
}
