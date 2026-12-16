//! Albums that sound like one, on servers that compare songs by sound. The server has no call for
//! albums, so the songs like a few of the album's own are asked for and the albums they are on
//! are ranked, as the old app does.

use std::path::PathBuf;

use opensubsonic::{Child, SONIC_SIMILARITY};

use crate::browse::similar_albums::{MATCHES_PER_SONG, rank, songs_to_ask_about};
use crate::next::server::session::Session;
use crate::next::source::{Album, SourceError};

pub async fn of(session: &Session, id: &str) -> Result<Vec<Album>, SourceError> {
    if !session.client.supports(SONIC_SIMILARITY) {
        return Ok(Vec::new());
    }
    let own = id.to_owned();
    let songs = session
        .read(async move |client| client.get_album(&own).await)
        .await?
        .song;
    let seeds = songs_to_ask_about(&songs);
    let answers = session
        .read(async move |client| {
            let mut answers = Vec::new();
            for seed in &seeds {
                answers.push(
                    client
                        .get_sonic_similar_tracks(seed, Some(MATCHES_PER_SONG))
                        .await?,
                );
            }
            Ok(answers)
        })
        .await?;
    let mut found: Vec<Child> = rank(id, &answers)
        .into_iter()
        .map(|alike| alike.song)
        .collect();
    let covers = found.iter().filter_map(|song| song.cover_art.clone());
    session.covers.keep(covers.collect::<Vec<_>>()).await;
    found.iter_mut().for_each(|song| {
        session.covers.localize(&mut song.cover_art);
    });
    Ok(found.iter().map(album_of).collect())
}

/// The album a song is on, as far as the song says: what the library holds of it is not asked for.
fn album_of(song: &Child) -> Album {
    Album {
        id: song.album_id.clone().unwrap_or_default(),
        title: song.album.clone().unwrap_or_default(),
        artist: song
            .display_artist
            .clone()
            .or_else(|| song.artist.clone())
            .unwrap_or_default(),
        year: song
            .year
            .and_then(|year| u16::try_from(year).ok())
            .unwrap_or_default(),
        genre: song.genre.clone().unwrap_or_default(),
        plays: 0,
        added: 0,
        favorite: false,
        cover: song
            .cover_art
            .as_deref()
            .map_or_else(PathBuf::new, PathBuf::from),
        facts: None,
    }
}
