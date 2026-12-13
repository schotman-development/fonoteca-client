//! The genres of the library, and what one genre's page holds.

use std::path::PathBuf;

use opensubsonic::{AlbumID3, Genre};

use crate::browse::{carries, directory_tag, shelf_stations, stream_address};
use crate::next::server::session::Session;
use crate::next::server::{ServerSource, albums, search};
use crate::next::source::genres::{GenreEntry, GenreSource};
use crate::next::source::{Album, Reply, SourceError};
use crate::prefs;
use crate::radio::Station;

/// `genre` and the genres under it, where the server says which sit under which.
fn family<'a>(genre: &'a str, genres: &'a [Genre]) -> Vec<&'a str> {
    let under = genres
        .iter()
        .filter(|other| other.parents.iter().any(|parent| parent == genre))
        .map(|other| other.value.as_str());
    std::iter::once(genre).chain(under).collect()
}

/// The cover id of the first album that carries the genre or one under it: the genre's picture.
fn cover_id_of<'a>(family: &[&str], albums: &'a [AlbumID3]) -> Option<&'a str> {
    albums
        .iter()
        .filter(|album| family.iter().any(|name| carries(album, name)))
        .find_map(|album| album.cover_art.as_deref())
}

/// For each genre, the cover id of its picture, where an album has one.
fn cover_ids(genres: &[Genre], albums: &[AlbumID3]) -> Vec<Option<String>> {
    genres
        .iter()
        .map(|genre| cover_id_of(&family(&genre.value, genres), albums).map(str::to_owned))
        .collect()
}

async fn every_genre(session: &Session) -> Result<Vec<Genre>, SourceError> {
    let genres = session
        .read(async |client| client.get_genres().await)
        .await?;
    Ok(genres.genre)
}

async fn genre_entries(session: &Session) -> Result<Vec<GenreEntry>, SourceError> {
    let genres = every_genre(session).await?;
    let library = albums::entries(session).await?;
    let ids = cover_ids(&genres, &library);
    session
        .covers
        .keep(ids.iter().flatten().cloned().collect::<Vec<_>>())
        .await;
    Ok(genres
        .into_iter()
        .zip(ids)
        .map(|(genre, id)| GenreEntry {
            genre,
            cover: id.map_or_else(PathBuf::new, |id| session.covers.path_of(&id)),
        })
        .collect())
}

async fn albums_of(session: &Session, genre: &str) -> Result<Vec<Album>, SourceError> {
    let genres = every_genre(session).await?;
    let family = family(genre, &genres);
    albums::all_where(session, |album| {
        family.iter().any(|name| carries(album, name))
    })
    .await
}

async fn stations_of(genre: &str) -> Result<Vec<Station>, SourceError> {
    let directory = search::directory()?;
    let languages = prefs::load().radio_languages;
    let stations = shelf_stations(&directory, &directory_tag(genre), &languages)
        .await
        .map_err(|error| SourceError(format!("The radio directory didn't answer: {error}")))?;
    Ok(stations
        .iter()
        .map(|station| Station {
            name: station.name.clone(),
            stream: stream_address(station).to_owned(),
        })
        .collect())
}

impl GenreSource for ServerSource {
    fn genres(&self) -> Reply<'_, Vec<GenreEntry>> {
        Box::pin(async move {
            let session = self.session()?;
            genre_entries(&session).await
        })
    }

    fn genre_albums<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Album>> {
        Box::pin(async move {
            let session = self.session()?;
            albums_of(&session, genre).await
        })
    }

    fn genre_stations<'a>(&'a self, genre: &'a str) -> Reply<'a, Vec<Station>> {
        Box::pin(stations_of(genre))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::fixture;
    use opensubsonic::{AlbumList2, Genres};

    fn recorded() -> (Vec<Genre>, Vec<AlbumID3>) {
        let genres: Genres = fixture("getGenres.json", "genres");
        let albums: AlbumList2 = fixture("getAlbumList2.json", "albumList2");
        (genres.genre, albums.album)
    }

    #[test]
    fn a_genre_has_those_under_it_in_its_family() {
        let (mut genres, _) = recorded();
        genres[1].parents = vec![genres[0].value.clone()];
        let top = genres[0].value.clone();
        assert_eq!(
            family(&top, &genres),
            [top.as_str(), genres[1].value.as_str()]
        );
        assert_eq!(
            family(&genres[1].value, &genres),
            [genres[1].value.as_str()]
        );
    }

    #[test]
    fn a_genre_is_pictured_by_an_album_that_carries_it() {
        let (genres, albums) = recorded();
        let ids = cover_ids(&genres, &albums);
        let jazz = genres
            .iter()
            .position(|genre| genre.value == "Jazz")
            .unwrap();
        let carrying = albums.iter().find(|album| carries(album, "Jazz")).unwrap();
        assert_eq!(ids[jazz], carrying.cover_art);
    }
}
