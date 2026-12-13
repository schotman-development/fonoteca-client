//! The playlists ListenBrainz makes for the person, and the songs of them the library holds.

use listenbrainz as lb;
use opensubsonic::Child;

use crate::browse::created_for::{
    Shelf, change_shelf, kept_shelf, kind_name, list, look_up, with_last_week,
};
use crate::browse::matching::{Found, lookup};
use crate::next::server::listenbrainz::Listener;
use crate::next::server::session::{Session, failed};
use crate::next::source::SourceError;
use crate::next::source::home::{CreatedPlaylist, Kind};

/// How a playlist is named by the kind of it, which is also how a page asks for its songs.
fn kind_of(name: &str) -> Option<Kind> {
    match name {
        "Weekly Jams" | "Last Week's Jams" => Some(Kind::WeeklyJams),
        "Daily Jams" => Some(Kind::DailyJams),
        _ => None,
    }
}

/// The playlists with a kind of their own, the newest of each name, as the list gives them.
fn offered(playlists: &[lb::Playlist]) -> Vec<(&lb::Playlist, String, Kind)> {
    let mut found: Vec<(&lb::Playlist, String, Kind)> = Vec::new();
    for (playlist, is_last_week) in with_last_week(playlists) {
        let (name, _) = kind_name(playlist, is_last_week);
        let is_new_name = !found.iter().any(|(_, seen, _)| *seen == name);
        if let (Some(kind), true) = (kind_of(&name), is_new_name) {
            found.push((playlist, name, kind));
        }
    }
    found
}

/// The list, asked for again; where ListenBrainz does not answer, the one kept.
async fn shelf_of(listener: &Listener) -> Result<Shelf, SourceError> {
    let asked = list(&listener.answers, &listener.client, &listener.user).await;
    listener.keep();
    match asked {
        Ok(shelf) => Ok(shelf),
        Err(problem) => match kept_shelf(&listener.answers, &listener.user) {
            Some(kept) => {
                eprintln!("{problem}; the list kept stays");
                Ok(kept.value)
            }
            None => Err(SourceError(format!(
                "Created for you couldn't be fetched: {problem}"
            ))),
        },
    }
}

/// The day a playlist was made for, which tells it from the others of its kind.
fn made_on(playlist: &lb::Playlist) -> String {
    playlist
        .date
        .as_deref()
        .and_then(|date| date.get(..10))
        .unwrap_or(&playlist.title)
        .to_owned()
}

pub async fn created_for_you(session: &Session) -> Result<Vec<CreatedPlaylist>, SourceError> {
    let Some(listener) = Listener::of(session).await else {
        return Ok(Vec::new());
    };
    let shelf = shelf_of(&listener).await?;
    Ok(offered(&shelf.playlists)
        .into_iter()
        .map(|(playlist, title, kind)| CreatedPlaylist {
            kind,
            title,
            detail: made_on(playlist),
            cover: Default::default(),
        })
        .collect())
}

/// The songs the library holds of the playlist named `title`, in its order. What was looked up is
/// kept, so the next visit has it at once.
pub async fn songs_of(session: &Session, title: &str) -> Result<Vec<Child>, SourceError> {
    let Some(listener) = Listener::of(session).await else {
        return Err(SourceError("ListenBrainz isn't connected.".into()));
    };
    let shelf = shelf_of(&listener).await?;
    let mbid = offered(&shelf.playlists)
        .into_iter()
        .find(|(_, name, _)| name == title)
        .map(|(playlist, ..)| playlist.mbid.clone())
        .ok_or_else(|| SourceError(format!("There is no playlist {title} made for you.")))?;
    let playlist = match shelf.current(&mbid) {
        Some(kept) => kept.clone(),
        None => {
            let fetched = listener
                .client
                .playlist(&mbid)
                .await
                .map_err(listenbrainz_failed)?;
            change_shelf(&listener.answers, &listener.user, |shelf| {
                shelf.keep(fetched.clone())
            });
            fetched
        }
    };
    let found = match shelf.kept_songs(&mbid) {
        Some(kept) => kept.clone(),
        None => {
            let songs = find_songs(session, &playlist).await?;
            change_shelf(&listener.answers, &listener.user, |shelf| {
                shelf.keep_songs(&playlist, songs.clone())
            });
            songs
        }
    };
    listener.keep();
    let mut songs: Vec<Child> = found.into_iter().flatten().collect();
    session.covers.keep_songs(&mut songs).await;
    Ok(songs)
}

fn listenbrainz_failed(problem: lb::Error) -> SourceError {
    SourceError(format!("ListenBrainz didn't answer: {problem}"))
}

async fn find_songs(
    session: &Session,
    playlist: &lb::Playlist,
) -> Result<Vec<Option<Child>>, SourceError> {
    let found = Found::default();
    let reader = session.client.reader(true);
    look_up(&playlist.tracks, async |track| {
        lookup(&found, &reader, track).await
    })
    .await
    .map_err(failed)
}
