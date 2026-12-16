//! The artists of the library and one artist's page.

use std::collections::HashMap;

use opensubsonic::{
    ArtistID3, ArtistRelation, ArtistWithAlbumsID3, Child, FONOTECA_ARTIST_RELATIONS,
};

use crate::browse::artist_page::BIOGRAPHY_SOURCE;
use crate::browse::artist_relations::detail_line;
use crate::browse::{TOP_SONGS, TOP_SONGS_BY_ID};
use crate::next::server::ServerSource;
use crate::next::server::albums;
use crate::next::server::pictures::Pictures;
use crate::next::server::session::{Session, failed};
use crate::next::source::artist::{ArtistNotes, ArtistSource, Relations};
use crate::next::source::{Album, Reply, Source, SourceError};
use crate::next::view::artist::Tile;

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
        source_url: info.last_fm_url.take().unwrap_or_default(),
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

/// Reads the answers as the old artist page does: an error or nothing shows nothing.
async fn relations_of(
    session: &Session,
    id: &str,
    library: Vec<Album>,
) -> Result<Relations, SourceError> {
    if !session.client.supports(FONOTECA_ARTIST_RELATIONS) {
        return Ok(Relations::default());
    }
    let asked = id.to_owned();
    let found = session
        .read(async move |client| client.get_artist_relations(&asked).await)
        .await?;
    let asked = id.to_owned();
    let mut covers = session
        .read(async move |client| client.get_artist_covers(&asked, None).await)
        .await?;
    let pictures_of: HashMap<String, String> = every_artist(session)
        .await?
        .into_iter()
        .filter_map(|artist| Some((artist.id, artist.cover_art?)))
        .collect();
    let mut pictures = Pictures::new(&session.covers);
    covers
        .album
        .iter_mut()
        .for_each(|covered| pictures.album(&mut covered.album));
    pictures.keep().await;
    let person = |relation: &ArtistRelation| {
        let id = relation.id.clone().unwrap_or_default();
        Tile {
            cover: pictures_of.get(&id).cloned().unwrap_or_default().into(),
            title: relation.name.clone(),
            detail: detail_line(relation),
            id,
        }
    };
    let group_releases = found
        .groups
        .iter()
        .map(|group| {
            let mut albums: Vec<&Album> = group
                .album_ids
                .iter()
                .filter_map(|id| library.iter().find(|album| album.id == *id))
                .collect();
            albums.sort_by_key(|album| std::cmp::Reverse(album.year));
            let tiles = albums
                .into_iter()
                .map(|album| Tile {
                    id: album.id.clone(),
                    title: album.title.clone(),
                    detail: album.year.to_string(),
                    cover: album.cover.clone(),
                })
                .collect();
            (group.name.clone(), tiles)
        })
        .collect();
    Ok(Relations {
        members: found.members.iter().map(person).collect(),
        groups: found.groups.iter().map(person).collect(),
        group_releases,
        covers: covers
            .album
            .into_iter()
            .map(|covered| Tile {
                id: covered.album.id,
                title: covered.album.name,
                detail: covered.album.artist.unwrap_or_default(),
                cover: covered.album.cover_art.unwrap_or_default().into(),
            })
            .collect(),
    })
}

impl ArtistSource for ServerSource {
    fn artist_relations<'a>(&'a self, id: &'a str) -> Reply<'a, Relations> {
        Box::pin(async move {
            let session = self.session()?;
            let library = self.albums().await?;
            relations_of(&session, id, library).await
        })
    }

    fn artist_plays(&self) -> Reply<'_, HashMap<String, i64>> {
        Box::pin(async move {
            let session = self.session()?;
            let mut plays = HashMap::new();
            for album in albums::entries(&session).await? {
                for credit in crate::browse::album_credits(&album) {
                    if let Some(id) = credit.link.strip_prefix("artist:") {
                        *plays.entry(id.to_owned()).or_default() += album.play_count.unwrap_or(0);
                    }
                }
            }
            Ok(plays)
        })
    }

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
