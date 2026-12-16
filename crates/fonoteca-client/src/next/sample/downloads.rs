//! Invented downloads, so the downloads page works without a server or any files.

use std::cell::RefCell;

use opensubsonic::{AlbumID3WithSongs, Child, PlaylistWithSongs};
use serde_json::{from_value, json};

use crate::next::sample::playlists::playlist_id;
use crate::next::sample::{PLAYLISTS, Sample, sample_albums};
use crate::next::source::downloads::DownloadsSource;
use crate::next::source::{Album, Reply};
use crate::offline::Item;

const KEPT_ALBUMS: [usize; 3] = [0, 5, 10];
const KEPT_PLAYLIST: usize = 1;
const KEPT_SONGS: [usize; 3] = [2, 7, 13];
const SONGS_PER_ITEM: usize = 8;
/// When the sample listener loved what they love.
const LOVED_ON: &str = "2026-12-08T00:00:00Z";

/// What the sample device holds, which the downloads page changes.
pub struct Kept(RefCell<Vec<Item>>);

impl Kept {
    pub fn items(&self) -> Vec<Item> {
        self.0.borrow().clone()
    }
}

impl Default for Kept {
    fn default() -> Self {
        let albums = sample_albums();
        let mut items: Vec<Item> = KEPT_ALBUMS
            .iter()
            .map(|&index| kept_album(&albums[index]))
            .collect();
        items.push(kept_playlist(&albums[KEPT_PLAYLIST]));
        items.extend(
            KEPT_SONGS.iter().map(|&index| {
                Item::Song(Box::new(songs_of(&albums[index]).swap_remove(index % 5)))
            }),
        );
        Self(RefCell::new(items))
    }
}

fn kept_album(album: &Album) -> Item {
    let mut kept: AlbumID3WithSongs = from_value(json!({
        "id": album.id, "name": album.title, "artist": album.artist,
        "coverArt": album.cover, "songCount": SONGS_PER_ITEM, "duration": 0, "created": "",
    }))
    .expect("a sample album has what an album needs");
    kept.song = songs_of(album);
    Item::Album(kept)
}

fn kept_playlist(album: &Album) -> Item {
    let mut kept: PlaylistWithSongs = from_value(json!({
        "id": playlist_id(KEPT_PLAYLIST), "name": PLAYLISTS[KEPT_PLAYLIST], "coverArt": album.cover,
        "songCount": SONGS_PER_ITEM, "duration": 0, "created": "", "changed": "",
    }))
    .expect("a sample playlist has what a playlist needs");
    kept.entry = songs_of(album);
    Item::Playlist(kept)
}

/// Songs named after the album, whose cover is a file as the sample player expects.
fn songs_of(album: &Album) -> Vec<Child> {
    (1..=SONGS_PER_ITEM)
        .map(|number| Child {
            id: format!("{}-{number}", album.id),
            title: format!("{}, part {number}", album.title),
            artist: Some(album.artist.clone()),
            duration: Some(140 + 23 * number as i64),
            track: Some(number as i64),
            cover_art: Some(album.cover.display().to_string()),
            ..Child::default()
        })
        .collect()
}

impl DownloadsSource for Sample {
    fn downloads(&self) -> Reply<'_, Vec<Item>> {
        Box::pin(async { Ok(self.downloads.items()) })
    }

    fn add_download(&self, item: Item) -> Reply<'_, ()> {
        Box::pin(async move {
            self.downloads.0.borrow_mut().push(item);
            Ok(())
        })
    }

    fn remove_download<'a>(&'a self, link: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.downloads
                .0
                .borrow_mut()
                .retain(|item| item.link() != link);
            Ok(())
        })
    }

    fn set_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            for item in self.downloads.0.borrow_mut().iter_mut() {
                if let Item::Song(kept) = item
                    && kept.id == song
                {
                    kept.starred = loved.then(|| LOVED_ON.to_owned());
                }
            }
            Ok(())
        })
    }
}
