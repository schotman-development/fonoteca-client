//! One album: its songs, what is said about it, and rating it. Booklets and albums like it have
//! files of their own.

use std::path::PathBuf;

use opensubsonic::AlbumID3WithSongs;

use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, booklets, pictures::Pictures, similar_albums};
use crate::next::source::album::{AlbumNotes, AlbumSource};
use crate::next::source::{Album, Reply, SourceError};

/// Whose words the notes of an album are: the server takes them from Last.fm.
const NOTES_SOURCE: &str = "Last.fm";

/// The songs of an album with their covers as files, as the pages draw them.
async fn album_with_covers(
    session: &Session,
    id: String,
) -> Result<AlbumID3WithSongs, SourceError> {
    let mut album = session
        .read(async move |client| client.get_album(&id).await)
        .await?;
    let mut pictures = Pictures::new(&session.covers);
    pictures.album(&mut album.album);
    for song in &mut album.song {
        pictures.song(song);
    }
    pictures.keep().await;
    Ok(album)
}

async fn notes_of(session: &Session, id: &str) -> Result<AlbumNotes, SourceError> {
    let asked = id.to_owned();
    let info = session
        .read(async move |client| client.get_album_info2(&asked).await)
        .await?;
    let about = crate::browse::plain(info.notes.as_deref().unwrap_or_default());
    let source = if about.is_empty() { "" } else { NOTES_SOURCE };
    Ok(AlbumNotes {
        about,
        source: source.into(),
        has_booklet: booklets::first_of(session, id).await?.is_some(),
    })
}

impl AlbumSource for ServerSource {
    fn album<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumID3WithSongs> {
        Box::pin(async move {
            let session = self.session()?;
            album_with_covers(&session, id.to_owned()).await
        })
    }

    fn album_notes<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumNotes> {
        Box::pin(async move {
            let session = self.session()?;
            notes_of(&session, id).await
        })
    }

    fn booklet_pages<'a>(&'a self, id: &'a str) -> Reply<'a, usize> {
        Box::pin(async move {
            let session = self.session()?;
            booklets::page_count(&session, id).await
        })
    }

    fn booklet_page<'a>(&'a self, id: &'a str, number: usize) -> Reply<'a, PathBuf> {
        Box::pin(async move {
            let session = self.session()?;
            booklets::page(&session, id, number).await
        })
    }

    fn similar_albums<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Album>> {
        Box::pin(async move {
            let session = self.session()?;
            similar_albums::of(&session, id).await
        })
    }

    fn rate_album<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()> {
        Box::pin(async move {
            let session = self.session()?;
            session.client.set_rating(id, stars).await.map_err(failed)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::{covers, fixture};

    #[test]
    fn the_covers_of_an_album_and_its_songs_become_files() {
        let mut album: AlbumID3WithSongs = fixture("getAlbum.json", "album");
        let covers = covers();
        let mut pictures = Pictures::new(&covers);
        pictures.album(&mut album.album);
        for song in &mut album.song {
            pictures.song(song);
        }
        assert_eq!(album.album.name, "Granite");
        assert_eq!(album.song.len(), 2);
        let shown = album.album.cover_art.unwrap();
        assert!(shown.starts_with(&covers.path_of("").parent().unwrap().display().to_string()));
        assert!(shown.ends_with(".png"));
        assert!(album.song.iter().all(|song| song.cover_art.is_some()));
    }
}
