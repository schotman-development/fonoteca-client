//! What the person listened to most, as ListenBrainz ranks it, with what the library holds of it.

use std::path::PathBuf;

use opensubsonic::ArtistID3;

use crate::answers;
use crate::browse::stats::{self, Answer, ArtistIndex, Entry, LibraryIndex, Source};
use crate::next::server::albums;
use crate::next::server::covers::Covers;
use crate::next::server::listenbrainz::Listener;
use crate::next::server::session::Session;
use crate::next::source::SourceError;
use crate::next::source::home::{Listening, Period, Ranked};

const ALBUM_LINK: &str = "album:";
const ARTIST_LINK: &str = "artist:";

fn range_of(period: Period) -> listenbrainz::Range {
    match period {
        Period::Week => listenbrainz::Range::ThisWeek,
        Period::Month => listenbrainz::Range::ThisMonth,
        Period::Year => listenbrainz::Range::ThisYear,
        Period::AllTime => listenbrainz::Range::AllTime,
    }
}

/// Without a ListenBrainz token nothing is ranked.
pub async fn of(session: &Session, period: Period) -> Result<Listening, SourceError> {
    let Some(listener) = Listener::of(session).await else {
        return Ok(Listening::default());
    };
    let answer = answer_for(&listener, range_of(period)).await?;
    let library = albums::entries(session).await?;
    let artists = every_artist(session).await?;
    let (album_index, artist_index) = (LibraryIndex::new(&library), ArtistIndex::new(&artists));
    let albums = stats::album_entries(answer.albums.places(), Some((&library, &album_index)));
    let artists = stats::artist_entries(answer.artists.places(), Some((&artists, &artist_index)));
    let genres = stats::genre_entries(answer.genres.places(), Some(&album_index));
    let covers = &session.covers;
    covers
        .keep(library_covers(albums.iter().chain(&artists)))
        .await;
    Ok(Listening {
        albums: ranked(&albums, |entry| id_of(entry, ALBUM_LINK), covers),
        artists: ranked(&artists, |entry| id_of(entry, ARTIST_LINK), covers),
        genres: ranked(&genres, |entry| entry.title.clone(), covers),
    })
}

/// The ids of the covers the library keeps of these places.
fn library_covers<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<String> {
    entries
        .filter_map(|entry| match &entry.source {
            Some(Source::Library(cover)) => Some(cover.clone()),
            _ => None,
        })
        .collect()
}

/// The lists kept while they are fresh, else asked for again and kept, where all three came.
async fn answer_for(
    listener: &Listener,
    range: listenbrainz::Range,
) -> Result<Answer, SourceError> {
    let kept = match stats::kept(&listener.answers, &listener.user, range) {
        Some((answer, false, _)) => return Ok(answer),
        other => other,
    };
    let writes = listener.answers.writes();
    let asked = stats::answer(&listener.client, &listener.user, range).await;
    if let Some(whole) = asked.kept() {
        let key = stats::kept_under(&listener.user, range);
        answers::keep(&listener.answers, key, &whole, writes);
        listener.keep();
        return Ok(asked);
    }
    let problem = asked.failure().unwrap_or_default();
    match kept {
        Some((old, _, _)) => {
            eprintln!("{problem}; the lists kept stay");
            Ok(asked.or(old))
        }
        None => Err(SourceError(problem)),
    }
}

async fn every_artist(session: &Session) -> Result<Vec<ArtistID3>, SourceError> {
    let index = session
        .read(async |client| client.get_artists(None).await)
        .await?;
    Ok(index
        .index
        .into_iter()
        .flat_map(|letter| letter.artist)
        .collect())
}

/// What a link of a ranked place names, empty for a place the library lacks.
fn id_of(entry: &Entry, link_kind: &str) -> String {
    entry
        .link
        .strip_prefix(link_kind)
        .unwrap_or_default()
        .to_owned()
}

fn ranked(entries: &[Entry], id_of: impl Fn(&Entry) -> String, covers: &Covers) -> Vec<Ranked> {
    entries
        .iter()
        .map(|entry| Ranked {
            id: id_of(entry),
            title: entry.title.clone(),
            detail: entry.detail.clone(),
            plays: u32::try_from(entry.plays).unwrap_or(u32::MAX),
            // A cover only ListenBrainz's archive has is not fetched.
            cover: match &entry.source {
                Some(Source::Library(cover)) => covers.path_of(cover),
                _ => PathBuf::new(),
            },
        })
        .collect()
}
