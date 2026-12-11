//! What the downloads page says: the albums, playlists and folders kept as tiles, the songs kept
//! on their own as rows, and what is asked before one is let go.

use opensubsonic::Child;

use crate::browse::{
    album_credits, album_summary, duration, music_folder_summary, playlist_summary, song_track,
};
use crate::next::route::Place;
use crate::next::ui::Route;
use crate::offline::Item;
use crate::rows::{Tile, labels};

pub struct KeptTile {
    /// What to let go of when the download is removed.
    pub link: String,
    pub title: String,
    pub detail: String,
    pub cover: String,
    /// Where pressing the tile leads.
    pub place: Place,
}

pub struct KeptSong {
    /// What to let go of when the download is removed.
    pub link: String,
    pub title: String,
    pub artist: String,
    pub length: String,
    pub cover: String,
    pub song: Child,
}

#[derive(Default)]
pub struct Shelves {
    pub tiles: Vec<KeptTile>,
    pub songs: Vec<KeptSong>,
}

#[derive(Debug, PartialEq)]
pub struct Question {
    pub title: String,
    pub note: String,
}

pub fn build(items: &[Item]) -> Shelves {
    let mut shelves = Shelves::default();
    for item in items {
        let (summary, place) = match item {
            Item::Album(album) => (
                album_summary(&album.album, album_credits(&album.album)),
                Place::about(Route::Album, &album.album.id),
            ),
            Item::Playlist(playlist) => (
                playlist_summary(&playlist.playlist),
                // The playlist screen is told the name, as the sidebar does.
                Place::about(Route::Playlist, &playlist.playlist.name),
            ),
            Item::Folder(folder) => (
                music_folder_summary(folder),
                Place::about(Route::Folders, &folder.id),
            ),
            Item::Song(song) => {
                shelves.songs.push(kept_song(item.link(), song));
                continue;
            }
        };
        shelves.tiles.push(kept_tile(item, summary, place));
    }
    shelves
}

pub fn removal_question(item: &Item) -> Question {
    let songs = match item.songs().len() {
        1 => "1 song".to_owned(),
        count => format!("{count} songs"),
    };
    Question {
        title: format!("Remove the download of \u{201c}{}\u{201d}?", item.title()),
        note: format!("{songs} will no longer be kept on this device."),
    }
}

fn kept_tile(item: &Item, summary: Tile, place: Place) -> KeptTile {
    KeptTile {
        link: item.link(),
        detail: labels(&summary.names),
        title: summary.title,
        cover: item.cover_art().unwrap_or_default().to_owned(),
        place,
    }
}

fn kept_song(link: String, song: &Child) -> KeptSong {
    let row = song_track(song);
    KeptSong {
        link,
        title: row.title,
        artist: labels(&row.names[..row.split]),
        length: song.duration.map(duration).unwrap_or_default(),
        cover: song.cover_art.clone().unwrap_or_default(),
        song: song.clone(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn song(id: &str) -> Child {
        Child {
            id: id.into(),
            title: format!("Song {id}"),
            artist: Some("Mara".into()),
            album: Some("Harbour".into()),
            duration: Some(185),
            cover_art: Some(format!("cover-{id}")),
            ..Child::default()
        }
    }

    fn album() -> Item {
        let mut album: opensubsonic::AlbumID3WithSongs = from_value(json!({
            "id": "a1", "name": "Harbour", "artist": "Mara",
            "songCount": 2, "duration": 0, "created": "",
        }))
        .unwrap();
        album.song = vec![song("1"), song("2")];
        Item::Album(album)
    }

    fn playlist() -> Item {
        let mut playlist: opensubsonic::PlaylistWithSongs = from_value(json!({
            "id": "p1", "name": "Road", "songCount": 1, "duration": 0, "created": "", "changed": "",
        }))
        .unwrap();
        playlist.entry = vec![song("3")];
        Item::Playlist(playlist)
    }

    fn folder() -> Item {
        let mut folder: opensubsonic::Directory =
            from_value(json!({"id": "f1", "name": "Tapes"})).unwrap();
        folder.child = vec![song("4"), song("5")];
        Item::Folder(folder)
    }

    #[test]
    fn collections_are_tiles_and_lone_songs_are_rows_in_the_order_asked() {
        let shelves = build(&[
            Item::Song(Box::new(song("9"))),
            album(),
            playlist(),
            folder(),
        ]);

        let tiles: Vec<_> = shelves
            .tiles
            .iter()
            .map(|tile| {
                (
                    tile.title.as_str(),
                    tile.detail.as_str(),
                    tile.place.clone(),
                )
            })
            .collect();
        assert_eq!(
            tiles,
            [
                ("Harbour", "Mara", Place::about(Route::Album, "a1")),
                ("Road", "1 track", Place::about(Route::Playlist, "Road")),
                ("Tapes", "2 tracks", Place::about(Route::Folders, "f1")),
            ]
        );
        assert_eq!(shelves.tiles[2].cover, "cover-4");
        let row = &shelves.songs[0];
        assert_eq!(
            (&*row.link, &*row.title, &*row.artist, &*row.length),
            ("song:9", "Song 9", "Mara", "3:05")
        );
    }

    #[test]
    fn the_question_names_what_goes_and_how_many_songs() {
        let question = removal_question(&album());
        assert_eq!(
            question.title,
            "Remove the download of \u{201c}Harbour\u{201d}?"
        );
        assert_eq!(
            question.note,
            "2 songs will no longer be kept on this device."
        );
        let alone = removal_question(&Item::Song(Box::new(song("9"))));
        assert_eq!(alone.note, "1 song will no longer be kept on this device.");
    }
}
