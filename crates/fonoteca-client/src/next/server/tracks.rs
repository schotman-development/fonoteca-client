//! Every song of the library, and loving one.

use opensubsonic::{Child, SearchOptions};

use crate::browse::{LIBRARY_AT_ONCE, SONGS_AT_MOST};
use crate::next::server::pictures::Pictures;
use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, loves};
use crate::next::source::tracks::TracksSource;
use crate::next::source::{Reply, SourceError};

/// The part of the empty search that starts at `from`, which OpenSubsonic servers answer with
/// every song. Only an empty part is the end: the spec puts no limit on `songCount`, so a server
/// may send fewer than asked for.
async fn songs_from(session: &Session, from: usize) -> Result<Vec<Child>, SourceError> {
    if from >= SONGS_AT_MOST {
        return Ok(Vec::new());
    }
    let mut songs = session
        .read(async move |client| {
            let options = SearchOptions {
                artist_count: Some(0),
                album_count: Some(0),
                song_count: Some(LIBRARY_AT_ONCE),
                song_offset: Some(from as u32),
                ..SearchOptions::default()
            };
            Ok(client.search3("", &options).await?.song)
        })
        .await?;
    let mut pictures = Pictures::new(&session.covers);
    songs.iter_mut().for_each(|song| pictures.song(song));
    pictures.keep().await;
    Ok(songs)
}

async fn all_songs(session: &Session) -> Result<Vec<Child>, SourceError> {
    let mut all = Vec::new();
    loop {
        let part = songs_from(session, all.len()).await?;
        if part.is_empty() {
            return Ok(all);
        }
        all.extend(part);
    }
}

impl TracksSource for ServerSource {
    fn tracks(&self) -> Reply<'_, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            all_songs(&session).await
        })
    }

    fn tracks_from(&self, from: usize) -> Reply<'_, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            songs_from(&session, from).await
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
            .map_err(failed)?;
            loves::sync(session.clone());
            Ok(())
        })
    }
}
