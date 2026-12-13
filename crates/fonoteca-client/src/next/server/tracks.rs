//! Every song of the library, and loving one.

use opensubsonic::{Child, SearchOptions};

use crate::browse::{LIBRARY_AT_ONCE, SONGS_AT_MOST};
use crate::next::server::ServerSource;
use crate::next::server::pictures::Pictures;
use crate::next::server::session::{Session, failed};
use crate::next::source::tracks::TracksSource;
use crate::next::source::{Reply, SourceError};

/// A part at a time of the empty search, which OpenSubsonic servers answer with every song. Only
/// an empty part is the end: the spec puts no limit on `songCount`, so a server may send fewer
/// than asked for.
async fn every_song(client: &opensubsonic::Client) -> opensubsonic::Result<Vec<Child>> {
    let mut all = Vec::new();
    loop {
        let options = SearchOptions {
            artist_count: Some(0),
            album_count: Some(0),
            song_count: Some(LIBRARY_AT_ONCE),
            song_offset: Some(all.len() as u32),
            ..SearchOptions::default()
        };
        let part = client.search3("", &options).await?.song;
        let is_last = part.is_empty();
        all.extend(part);
        if is_last || all.len() >= SONGS_AT_MOST {
            return Ok(all);
        }
    }
}

async fn all_songs(session: &Session) -> Result<Vec<Child>, SourceError> {
    let mut songs = session.read(every_song).await?;
    let mut pictures = Pictures::new(&session.covers);
    songs.iter_mut().for_each(|song| pictures.song(song));
    pictures.keep().await;
    Ok(songs)
}

impl TracksSource for ServerSource {
    fn tracks(&self) -> Reply<'_, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            all_songs(&session).await
        })
    }

    fn set_track_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            let client = &session.client;
            if loved {
                client.star(&[song], &[], &[]).await
            } else {
                client.unstar(&[song], &[], &[]).await
            }
            .map_err(failed)
        })
    }
}
