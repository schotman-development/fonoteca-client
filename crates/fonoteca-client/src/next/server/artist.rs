//! The artists of the library and one artist's page.

use opensubsonic::{ArtistID3, ArtistWithAlbumsID3, Child};

use crate::browse::artist_page::BIOGRAPHY_SOURCE;
use crate::browse::{TOP_SONGS, TOP_SONGS_BY_ID};
use crate::next::server::ServerSource;
use crate::next::server::pictures::Pictures;
use crate::next::server::session::{Session, failed};
use crate::next::source::artist::{ArtistNotes, ArtistSource};
use crate::next::source::{Reply, SourceError};

async fn every_artist(session: &Session) -> Result<Vec<ArtistID3>, SourceError> {
    let index = session
        .read(async |client| client.get_artists(None).await)
        .await?;
    let mut artists: Vec<ArtistID3> = index
        .index
        .into_iter()
        .flat_map(|letter| letter.artist)
        .collect();
    let mut pictures = Pictures::new(&session.covers);
    artists
        .iter_mut()
        .for_each(|artist| pictures.artist(artist));
    pictures.keep().await;
    Ok(artists)
}

async fn artist_with_albums(
    session: &Session,
    id: &str,
) -> Result<ArtistWithAlbumsID3, SourceError> {
    let id = id.to_owned();
    let mut artist = session
        .read(async move |client| client.get_artist(&id).await)
        .await?;
    let mut pictures = Pictures::new(&session.covers);
    pictures.artist(&mut artist.artist);
    artist
        .album
        .iter_mut()
        .for_each(|album| pictures.album(album));
    pictures.keep().await;
    Ok(artist)
}

async fn notes_of(session: &Session, id: &str) -> Result<ArtistNotes, SourceError> {
    let asked = id.to_owned();
    let mut info = session
        .read(async move |client| client.get_artist_info2(&asked, None, None).await)
        .await?;
    let mut pictures = Pictures::new(&session.covers);
    info.similar_artist
        .iter_mut()
        .for_each(|artist| pictures.artist(artist));
    pictures.keep().await;
    let biography = crate::browse::plain(info.biography.as_deref().unwrap_or_default());
    let rating = artist_with_albums(session, id).await?.artist.user_rating;
    Ok(ArtistNotes {
        source: if biography.is_empty() {
            ""
        } else {
            BIOGRAPHY_SOURCE
        }
        .into(),
        biography,
        // The standard has neither; Fonoteca's artist relations are not asked for here.
        born: String::new(),
        country: String::new(),
        similar: info.similar_artist,
        rating: rating
            .and_then(|stars| u8::try_from(stars).ok())
            .unwrap_or(0),
    })
}

async fn top_songs_of(session: &Session, id: &str) -> Result<Vec<Child>, SourceError> {
    let mut top = if session.client.supports(TOP_SONGS_BY_ID) {
        let id = id.to_owned();
        session
            .read(async move |client| {
                client
                    .get_top_songs_by_artist_id(&id, Some(TOP_SONGS))
                    .await
            })
            .await?
    } else {
        let name = artist_with_albums(session, id).await?.artist.name;
        session
            .read(async move |client| client.get_top_songs(&name, Some(TOP_SONGS)).await)
            .await?
    };
    let mut pictures = Pictures::new(&session.covers);
    top.song.iter_mut().for_each(|song| pictures.song(song));
    pictures.keep().await;
    Ok(top.song)
}

impl ArtistSource for ServerSource {
    fn artists(&self) -> Reply<'_, Vec<ArtistID3>> {
        Box::pin(async move {
            let session = self.session()?;
            every_artist(&session).await
        })
    }

    fn artist<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistWithAlbumsID3> {
        Box::pin(async move {
            let session = self.session()?;
            artist_with_albums(&session, id).await
        })
    }

    fn artist_notes<'a>(&'a self, id: &'a str) -> Reply<'a, ArtistNotes> {
        Box::pin(async move {
            let session = self.session()?;
            notes_of(&session, id).await
        })
    }

    fn top_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            top_songs_of(&session, id).await
        })
    }

    fn rate_artist<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            session.client.set_rating(id, stars).await.map_err(failed)
        })
    }
}
