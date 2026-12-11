//! The sample library as folders: an artist's folder holds one for each of their albums.

use opensubsonic::Child;

use crate::next::sample::tracks::songs_of;
use crate::next::sample::{Sample, sample_albums};
use crate::next::source::folders::{FolderSource, Listing, MusicFolder};
use crate::next::source::{Album, Reply, SourceError};

const ARTIST_PREFIX: &str = "artist:";

fn artist_folder(name: &str) -> MusicFolder {
    MusicFolder {
        id: format!("{ARTIST_PREFIX}{name}"),
        name: name.into(),
    }
}

fn album_folder(album: &Album) -> MusicFolder {
    MusicFolder {
        id: album.id.clone(),
        name: album.title.clone(),
    }
}

fn artist_names() -> Vec<String> {
    let mut names: Vec<String> = sample_albums().into_iter().map(|a| a.artist).collect();
    names.sort();
    names.dedup();
    names
}

fn listing(id: &str) -> Result<Listing, SourceError> {
    if id.is_empty() {
        return Ok(Listing {
            folders: artist_names().iter().map(|n| artist_folder(n)).collect(),
            ..Listing::default()
        });
    }
    let albums = sample_albums();
    if let Some(artist) = id.strip_prefix(ARTIST_PREFIX) {
        return Ok(Listing {
            path: vec![artist_folder(artist)],
            folders: albums
                .iter()
                .filter(|album| album.artist == artist)
                .map(album_folder)
                .collect(),
            ..Listing::default()
        });
    }
    let (index, album) = albums
        .iter()
        .enumerate()
        .find(|(_, album)| album.id == id)
        .ok_or_else(|| SourceError(format!("There is no folder {id}.")))?;
    Ok(Listing {
        path: vec![artist_folder(&album.artist), album_folder(album)],
        songs: songs_of(album, index),
        ..Listing::default()
    })
}

impl FolderSource for Sample {
    fn folder<'a>(&'a self, id: &'a str) -> Reply<'a, Listing> {
        Box::pin(async move {
            let mut listing = listing(id)?;
            self.tracks.mark(&mut listing.songs);
            Ok(listing)
        })
    }

    fn folder_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let artist = id.strip_prefix(ARTIST_PREFIX);
            let mut songs: Vec<Child> = sample_albums()
                .iter()
                .enumerate()
                .filter(|(_, album)| match artist {
                    Some(artist) => album.artist == artist,
                    None => id.is_empty() || album.id == id,
                })
                .flat_map(|(index, album)| songs_of(album, index))
                .collect();
            self.tracks.mark(&mut songs);
            Ok(songs)
        })
    }
}
