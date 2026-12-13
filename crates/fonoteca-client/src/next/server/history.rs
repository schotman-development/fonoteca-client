//! What the person has played: the plays this device logged, and with a ListenBrainz token the
//! listens it has from elsewhere, as many as its newest page holds.

use listenbrainz as lb;
use opensubsonic::Child;

use crate::browse::created_for::missing_song;
use crate::browse::listens::{Heard, Run, kept_under, listens, merge};
use crate::browse::matching::{Found, lookup};
use crate::next::server::ServerSource;
use crate::next::server::listenbrainz::Listener;
use crate::next::server::session::Session;
use crate::next::source::history::{HistorySource, Listen};
use crate::next::source::{Reply, SourceError};
use crate::{answers, plays};

impl HistorySource for ServerSource {
    fn history(&self) -> Reply<'_, Vec<Listen>> {
        Box::pin(async move {
            let session = self.session()?;
            history_of(&session).await
        })
    }
}

async fn history_of(session: &Session) -> Result<Vec<Listen>, SourceError> {
    let played_here = plays::read(&session.account).await;
    let elsewhere = match Listener::of(session).await {
        Some(listener) => newest_listens(&listener).await?,
        None => lb::ListensPage::default(),
    };
    let timeline = merge(&played_here, elsewhere, lb::Around::Newest, usize::MAX);
    let found = Found::default();
    let mut songs = Vec::with_capacity(timeline.heard.len());
    let mut in_library = Vec::with_capacity(timeline.heard.len());
    for heard in &timeline.heard {
        let (song, is_held) = song_of(session, &found, heard).await?;
        songs.push(song);
        in_library.push(is_held);
    }
    session.covers.keep_songs(&mut songs).await;
    Ok(timeline
        .heard
        .iter()
        .zip(songs)
        .zip(in_library)
        .map(|((heard, song), in_library)| Listen {
            song,
            listened_at: heard.at(),
            in_library,
        })
        .collect())
}

/// The newest page of listens, from what was kept where ListenBrainz cannot be asked.
async fn newest_listens(listener: &Listener) -> Result<lb::ListensPage, SourceError> {
    let kept = answers::find::<Run>(&listener.answers, &kept_under(&listener.user));
    let kept_page = kept
        .as_ref()
        .and_then(|(run, _)| run.page(lb::Around::Newest));
    let asked = listens(
        &listener.answers,
        &listener.client,
        &listener.user,
        lb::Around::Newest,
        kept,
    )
    .await;
    listener.keep();
    match (asked, kept_page) {
        (Ok(page), _) => Ok(page),
        (Err(problem), Some(kept)) => {
            eprintln!("{problem}; the listens kept stay");
            Ok(kept)
        }
        (Err(problem), None) => Err(SourceError(problem)),
    }
}

/// The song a play or listen is of, and whether the library holds it. A play on this device is of
/// a song the library had; a listen from elsewhere is looked for in it.
async fn song_of(
    session: &Session,
    found: &Found,
    heard: &Heard,
) -> Result<(Child, bool), SourceError> {
    let listen = match heard {
        Heard::Here(play) => return Ok((play.song(), true)),
        Heard::Elsewhere(listen) => listen,
    };
    let reader = session.client.reader(true);
    match lookup(found, &reader, &listen.track).await {
        Ok(Some(song)) => Ok((song, true)),
        Ok(None) => Ok((missing_song(&listen.track), false)),
        Err(problem) => Err(crate::next::server::session::failed(problem)),
    }
}
