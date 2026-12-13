//! Searching the library, the playlists and the radio directory.

use std::path::PathBuf;

use opensubsonic::{SearchOptions, SearchResult3};
use radiobrowser::Station;

use crate::browse::{SHELF_STATIONS, USER_AGENT};
use crate::next::server::ServerSource;
use crate::next::server::pictures::Pictures;
use crate::next::server::session::Session;
use crate::next::source::search::{PlaylistSummary, SearchSource};
use crate::next::source::{Reply, SourceError};

/// The radio directory's client, also for the genres' stations.
pub fn directory() -> Result<radiobrowser::Client, SourceError> {
    radiobrowser::Client::with_root(radiobrowser::API_ROOT, USER_AGENT)
        .map_err(|error| SourceError(format!("The radio directory couldn't be reached: {error}")))
}

async fn found_in_library(session: &Session, query: &str) -> Result<SearchResult3, SourceError> {
    let query = query.to_owned();
    let mut found = session
        .read(async move |client| client.search3(&query, &SearchOptions::default()).await)
        .await?;
    let mut pictures = Pictures::new(&session.covers);
    found
        .artist
        .iter_mut()
        .for_each(|artist| pictures.artist(artist));
    found
        .album
        .iter_mut()
        .for_each(|album| pictures.album(album));
    found.song.iter_mut().for_each(|song| pictures.song(song));
    pictures.keep().await;
    Ok(found)
}

async fn summaries(session: &Session) -> Result<Vec<PlaylistSummary>, SourceError> {
    let playlists = session
        .read(async |client| client.get_playlists(None).await)
        .await?
        .playlist;
    let ids = playlists
        .iter()
        .filter_map(|playlist| playlist.cover_art.clone())
        .collect::<Vec<_>>();
    session.covers.keep(ids).await;
    Ok(playlists
        .into_iter()
        .map(|playlist| PlaylistSummary {
            covers: playlist
                .cover_art
                .iter()
                .map(|id| session.covers.path_of(id))
                .collect::<Vec<PathBuf>>(),
            id: playlist.id,
            name: playlist.name,
            song_count: usize::try_from(playlist.song_count).unwrap_or_default(),
        })
        .collect())
}

impl SearchSource for ServerSource {
    fn search<'a>(&'a self, query: &'a str) -> Reply<'a, SearchResult3> {
        Box::pin(async move {
            let session = self.session()?;
            found_in_library(&session, query).await
        })
    }

    fn playlist_summaries(&self) -> Reply<'_, Vec<PlaylistSummary>> {
        Box::pin(async move {
            let session = self.session()?;
            summaries(&session).await
        })
    }

    fn stations_named<'a>(&'a self, query: &'a str) -> Reply<'a, Vec<Station>> {
        Box::pin(async move {
            directory()?
                .named_like(query, SHELF_STATIONS)
                .await
                .map_err(|error| SourceError(format!("The radio directory didn't answer: {error}")))
        })
    }
}
