//! One album: its songs, what is said about it, and rating it. Booklets and albums like it have
//! files of their own.

use std::path::PathBuf;

use opensubsonic::AlbumID3WithSongs;

use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, booklets, pictures::Pictures, similar_albums};
use crate::next::source::album::{AlbumNotes, AlbumSource};
use crate::next::source::{Album, Reply, SourceError};
use crate::offline::Downloads;

/// Whose words the notes of an album are: the server takes them from Last.fm.
const NOTES_SOURCE: &str = "Last.fm";

/// The songs of an album with their covers as files, as the pages draw them.
async fn album_with_covers(
    session: &Session,
    downloads: &Downloads,
    id: String,
) -> Result<AlbumID3WithSongs, SourceError> {
    // Without the server, an album never looked at is still there when it was downloaded.
    let kept = session.problem.as_ref().and_then(|_| downloads.album(&id));
    let asked = session
        .read(async move |client| client.get_album(&id).await)
        .await;
    let mut album = match asked {
        Ok(album) => album,
        Err(error) => kept.ok_or(error)?,
    };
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
        booklets: booklets::entries(session, id)
            .await?
            .iter()
            .map(booklets::label)
            .collect(),
    })
}

impl AlbumSource for ServerSource {
    fn album<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumID3WithSongs> {
        Box::pin(async move {
            let session = self.session()?;
            album_with_covers(&session, self.kept_music.of(&session), id.to_owned()).await
        })
    }

    fn album_motion<'a>(&'a self, id: &'a str, pixels: u32) -> Reply<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            let session = self.session()?;
            if !session.client.supports(crate::browse::MOTION) {
                return Ok(None);
            }
            // As in the old app, an album without one answers with an error, which shows nothing.
            Ok(session.client.get_album_motion(id, Some(pixels)).await.ok())
        })
    }

    fn album_notes<'a>(&'a self, id: &'a str) -> Reply<'a, AlbumNotes> {
        Box::pin(async move {
            let session = self.session()?;
            notes_of(&session, id).await
        })
    }

    fn booklet_pages<'a>(&'a self, id: &'a str, entry: usize) -> Reply<'a, usize> {
        Box::pin(async move {
            let session = self.session()?;
            booklets::page_count(&session, id, entry).await
        })
    }

    fn booklet_page<'a>(&'a self, id: &'a str, entry: usize, number: usize) -> Reply<'a, PathBuf> {
        Box::pin(async move {
            let session = self.session()?;
            booklets::page(&session, id, entry, number).await
        })
    }

    fn similar_albums<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Album>> {
        Box::pin(async move {
            let session = self.session()?;
            similar_albums::of(&session, id).await
        })
    }

    fn set_rating<'a>(&'a self, id: &'a str, stars: u8) -> Reply<'a, ()> {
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
