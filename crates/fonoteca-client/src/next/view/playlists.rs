//! The playlist pages without a window: the tiles of one folder, where things can move, and what a
//! playlist's page says above its songs.

use opensubsonic::{Child, Playlist, PlaylistFolder};

use crate::browse::{
    Placed, count, duration, folder_nodes, folder_summary, placed, playlist_summary, tree,
};
use crate::queue::Queue;
use crate::rows::Tile;

/// What a path of folder names puts between them.
const PATH_SEPARATOR: &str = " / ";
/// The move target that takes a playlist out of every folder.
const TOP_LABEL: &str = "Playlists";
const COVER_COUNT: usize = 4;

#[derive(Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub is_folder: bool,
    /// A cover art id; empty for a folder.
    pub cover: String,
}

fn entry(id: &str, tile: Tile, cover: String) -> Entry {
    Entry {
        id: id.to_owned(),
        detail: tile
            .names
            .first()
            .map(|name| name.label.clone())
            .unwrap_or_default(),
        title: tile.title,
        is_folder: tile.folder,
        cover,
    }
}

/// The folders and playlists in `folder`, or at the top.
pub fn entries(
    playlists: &[Playlist],
    folders: &[PlaylistFolder],
    folder: Option<&str>,
) -> Vec<Entry> {
    placed(playlists, Some(folders), folder)
        .into_iter()
        .map(|item| match item {
            Placed::Folder(sub) => {
                let inside = placed(playlists, Some(folders), Some(&sub.id)).len();
                entry(&sub.id, folder_summary(sub, inside), String::new())
            }
            Placed::Playlist(playlist) => entry(
                &playlist.id,
                playlist_summary(playlist),
                playlist.cover_art.clone().unwrap_or_default(),
            ),
        })
        .collect()
}

/// The folders down to `id`, that one last.
pub fn path<'a>(folders: &'a [PlaylistFolder], id: &str) -> Vec<&'a PlaylistFolder> {
    let mut path = Vec::new();
    let mut next = folders.iter().find(|folder| folder.id == id);
    while let Some(folder) = next {
        path.push(folder);
        // The length bound ends a server's loop of parents.
        next = folders
            .iter()
            .find(|parent| Some(&parent.id) == folder.parent_id.as_ref())
            .filter(|_| path.len() < folders.len());
    }
    path.reverse();
    path
}

/// Whether the playlist is in `folder` or in a folder below it.
pub fn is_below(playlist: &Playlist, folders: &[PlaylistFolder], folder: &str) -> bool {
    let parent = playlist.playlist_folder_id.as_deref().unwrap_or_default();
    path(folders, parent).iter().any(|sub| sub.id == folder)
}

/// Where a playlist, or the folder `moved`, can go: the top, and every folder that is not `moved`
/// or in it, each as its path.
pub fn move_targets(
    folders: &[PlaylistFolder],
    moved: Option<&str>,
) -> Vec<(Option<String>, String)> {
    let nodes = folder_nodes(folders);
    let under = tree(&nodes).into_iter().filter_map(|((id, ..), _)| {
        let path = path(folders, id);
        if path.iter().any(|folder| Some(folder.id.as_str()) == moved) {
            return None;
        }
        let names: Vec<&str> = path.iter().map(|folder| folder.name.as_str()).collect();
        Some((Some(id.to_owned()), names.join(PATH_SEPARATOR)))
    });
    [(None, TOP_LABEL.to_owned())]
        .into_iter()
        .chain(under)
        .collect()
}

/// How many songs there are and how long they play.
pub fn facts(songs: &[Child]) -> String {
    let seconds = songs.iter().filter_map(|song| song.duration).sum();
    format!(
        "{} · {}",
        count(songs.len(), "track", "tracks"),
        duration(seconds)
    )
}

/// The covers of the picture of four, from the songs in order, each once.
pub fn covers(songs: &[Child]) -> Vec<&str> {
    let mut covers: Vec<&str> = Vec::new();
    for cover in songs.iter().filter_map(|song| song.cover_art.as_deref()) {
        if covers.len() < COVER_COUNT && !covers.contains(&cover) {
            covers.push(cover);
        }
    }
    covers
}

/// The songs in a random order that `seed` settles; the movements of a work stay together.
pub fn shuffled(songs: Vec<Child>, seed: u64) -> Vec<Child> {
    let mut queue = Queue::new(songs);
    queue.shuffle(None, seed);
    queue.songs().cloned().collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn playlist(id: &str, folder: Option<&str>) -> Playlist {
        from_value(json!({
            "id": id, "name": id, "songCount": 2, "duration": 0,
            "created": "", "changed": "", "playlistFolderId": folder,
        }))
        .unwrap()
    }

    fn folder(id: &str, parent: Option<&str>) -> PlaylistFolder {
        from_value(json!({ "id": id, "name": id, "parentId": parent })).unwrap()
    }

    #[test]
    fn a_folder_lists_what_is_in_it_and_counts_it() {
        let playlists = [playlist("loose", None), playlist("kept", Some("a"))];
        let folders = [folder("a", None), folder("b", Some("a"))];
        let top = entries(&playlists, &folders, None);
        let shown: Vec<_> = top
            .iter()
            .map(|e| (e.title.as_str(), e.detail.as_str()))
            .collect();
        assert_eq!(shown, [("a", "2 items"), ("loose", "2 tracks")]);
        assert_eq!(entries(&playlists, &folders, Some("a")).len(), 2);
        assert!(is_below(&playlists[1], &folders, "a"));
        assert!(!is_below(&playlists[0], &folders, "a"));
    }

    #[test]
    fn a_folder_cannot_move_into_itself_or_what_is_in_it() {
        let folders = [folder("a", None), folder("b", Some("a")), folder("c", None)];
        let labels: Vec<_> = move_targets(&folders, Some("a"))
            .into_iter()
            .map(|(_, label)| label)
            .collect();
        assert_eq!(labels, ["Playlists", "c"]);
        assert_eq!(move_targets(&folders, None)[2].1, "a / b");
    }

    #[test]
    fn a_playlist_says_its_length_and_pictures_its_first_albums() {
        let song = |cover: &str| Child {
            cover_art: Some(cover.into()),
            duration: Some(90),
            ..Child::default()
        };
        let songs: Vec<_> = ["a", "a", "b", "c", "d", "e"].map(song).into();
        assert_eq!(facts(&songs), "6 tracks · 9:00");
        assert_eq!(covers(&songs), ["a", "b", "c", "d"]);
    }

    #[test]
    fn shuffling_keeps_every_song() {
        let songs: Vec<Child> = (0..8)
            .map(|id| Child {
                id: id.to_string(),
                ..Child::default()
            })
            .collect();
        let mut ids: Vec<_> = shuffled(songs.clone(), 7)
            .into_iter()
            .map(|s| s.id)
            .collect();
        ids.sort();
        assert_eq!(ids, songs.into_iter().map(|s| s.id).collect::<Vec<_>>());
    }
}
