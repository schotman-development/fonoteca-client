//! What Home shows beyond the library's lists: what was played and rated, the listening rankings
//! and the playlists made for the person.

use opensubsonic::{AlbumID3, AlbumListType, ListOptions};

use crate::browse::RECENT;
use crate::next::server::albums::album_of;
use crate::next::server::session::Session;
use crate::next::server::{ServerSource, listening, made_for_you};
use crate::next::source::home::{CreatedPlaylist, HomeSource, Listening, Period};
use crate::next::source::{Album, Reply, SourceError};

/// The first of the albums the server lists by `kind`, as the shelf shows them.
async fn shelf(
    session: &Session,
    kind: AlbumListType,
    wanted: impl Fn(&AlbumID3) -> bool,
) -> Result<Vec<Album>, SourceError> {
    let list = session
        .read(async move |client| {
            let options = ListOptions {
                size: Some(RECENT as u32),
                ..ListOptions::default()
            };
            Ok(client.get_album_list2(&kind, &options).await?.album)
        })
        .await?;
    let albums: Vec<AlbumID3> = list.into_iter().filter(wanted).collect();
    session
        .covers
        .keep(albums.iter().filter_map(|album| album.cover_art.clone()))
        .await;
    Ok(albums
        .iter()
        .map(|album| album_of(album, 0, &session.covers))
        .collect())
}

impl HomeSource for ServerSource {
    fn played_albums(&self) -> Reply<'_, Vec<Album>> {
        Box::pin(async move {
            let session = self.session()?;
            shelf(&session, AlbumListType::Recent, |_| true).await
        })
    }

    fn top_rated_albums(&self) -> Reply<'_, Vec<Album>> {
        // A server may list the albums it has no rating of after the rated.
        Box::pin(async move {
            let is_rated = |album: &AlbumID3| album.user_rating.is_some();
            let session = self.session()?;
            shelf(&session, AlbumListType::Highest, is_rated).await
        })
    }

    fn listening(&self, period: Period) -> Reply<'_, Listening> {
        Box::pin(async move {
            let session = self.session()?;
            listening::of(&session, period).await
        })
    }

    fn created_for_you(&self) -> Reply<'_, Vec<CreatedPlaylist>> {
        Box::pin(async move {
            let session = self.session()?;
            made_for_you::created_for_you(&session).await
        })
    }
}
