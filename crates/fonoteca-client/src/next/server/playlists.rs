//! The person's playlists and the folders they sit in, read and changed on the server.

use opensubsonic::{
    Child, Client, Playlist, PlaylistFolder, PlaylistFolderUpdate, PlaylistUpdate,
    PlaylistWithSongs,
};

use crate::next::server::not_built::not_built;
use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, made_for_you};
use crate::next::smart::SmartRules;
use crate::next::source::playlists::{Organization, PlaylistSource};
use crate::next::source::{Reply, SourceError};

/// The extension that lets playlists sit in folders.
const FOLDERS: &str = "playlistFolders";
/// What the server takes as the top level where a folder is asked for.
const TOP_LEVEL: &str = "";

fn song_ids(songs: &[Child]) -> Vec<&str> {
    songs.iter().map(|song| song.id.as_str()).collect()
}

fn offers_folders(client: &Client) -> bool {
    client.supports(FOLDERS)
}

async fn organization(session: &Session) -> Result<Organization, SourceError> {
    let (mut playlists, folders) = session
        .read(async |client| {
            let playlists = client.get_playlists(None).await?.playlist;
            let folders = if offers_folders(client) {
                client.get_playlist_folders(None).await?.playlist_folder
            } else {
                Vec::new()
            };
            Ok((playlists, folders))
        })
        .await?;
    let covers: Vec<String> = playlists
        .iter_mut()
        .filter_map(|playlist| session.covers.localize(&mut playlist.cover_art))
        .collect();
    session.covers.keep(covers).await;
    Ok(Organization { playlists, folders })
}

async fn playlist_with_songs(
    session: &Session,
    id: &str,
) -> Result<PlaylistWithSongs, SourceError> {
    let id = id.to_owned();
    let mut found = session
        .read(async move |client| client.get_playlist(&id).await)
        .await?;
    let own_cover = session.covers.localize(&mut found.playlist.cover_art);
    session.covers.keep(own_cover).await;
    session.covers.keep_songs(&mut found.entry).await;
    Ok(found)
}

async fn create(
    client: &Client,
    name: &str,
    folder: Option<&str>,
    songs: &[Child],
) -> opensubsonic::Result<()> {
    let made = client.create_playlist(name, &song_ids(songs)).await?;
    if let (Some(made), Some(folder)) = (made, folder) {
        client
            .move_playlists(&[&made.playlist.id], Some(folder), &[])
            .await?;
    }
    Ok(())
}

async fn rename(client: &Client, id: &str, name: &str) -> opensubsonic::Result<()> {
    let found = client.asking_the_server().get_playlist(id).await?;
    if found.playlist.smart == Some(true) {
        return client.update_smart_playlist(id, Some(name), None).await;
    }
    let update = PlaylistUpdate {
        name: Some(name),
        ..PlaylistUpdate::default()
    };
    client.update_playlist(id, &update).await
}

/// What leaves a folder when it is deleted, and where it goes.
#[derive(Debug, PartialEq)]
struct Lifting<'a> {
    parent: &'a str,
    playlists: Vec<&'a str>,
    folders: Vec<&'a str>,
}

/// The server only deletes an empty folder, so what is in it goes up to where the folder was.
fn lifting<'a>(folders: &'a [PlaylistFolder], playlists: &'a [Playlist], id: &str) -> Lifting<'a> {
    let parent = folders
        .iter()
        .find(|folder| folder.id == id)
        .and_then(|folder| folder.parent_id.as_deref())
        .unwrap_or(TOP_LEVEL);
    Lifting {
        parent,
        playlists: playlists
            .iter()
            .filter(|playlist| playlist.playlist_folder_id.as_deref() == Some(id))
            .map(|playlist| playlist.id.as_str())
            .collect(),
        folders: folders
            .iter()
            .filter(|folder| folder.parent_id.as_deref() == Some(id))
            .map(|folder| folder.id.as_str())
            .collect(),
    }
}

async fn delete_folder(client: &Client, id: &str) -> opensubsonic::Result<()> {
    let fresh = client.asking_the_server();
    let playlists = fresh.get_playlists(None).await?.playlist;
    let folders = fresh.get_playlist_folders(None).await?.playlist_folder;
    let lifted = lifting(&folders, &playlists, id);
    if !lifted.playlists.is_empty() {
        client
            .move_playlists(&lifted.playlists, Some(lifted.parent), &[])
            .await?;
    }
    for folder in lifted.folders {
        let update = PlaylistFolderUpdate {
            parent_id: Some(lifted.parent),
            ..PlaylistFolderUpdate::default()
        };
        client.update_playlist_folder(folder, &update).await?;
    }
    client.delete_playlist_folder(id).await
}

impl ServerSource {
    /// Runs one change on the server, refusing at once one that needs folders where it has none.
    async fn change<Done>(
        &self,
        needs_folders: bool,
        change: impl AsyncFnOnce(&Client) -> opensubsonic::Result<Done>,
    ) -> Result<Done, SourceError> {
        let session = self.session()?;
        if needs_folders && !offers_folders(&session.client) {
            return Err(SourceError("Your server keeps no playlist folders.".into()));
        }
        change(&session.client).await.map_err(failed)
    }
}

impl PlaylistSource for ServerSource {
    fn playlist_organization(&self) -> Reply<'_, Organization> {
        Box::pin(async move {
            let session = self.session()?;
            organization(&session).await
        })
    }

    fn playlist<'a>(&'a self, id: &'a str) -> Reply<'a, PlaylistWithSongs> {
        Box::pin(async move {
            let session = self.session()?;
            playlist_with_songs(&session, id).await
        })
    }

    fn create_playlist<'a>(
        &'a self,
        name: &'a str,
        folder: Option<&'a str>,
        songs: Vec<Child>,
    ) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change(folder.is_some(), async |client| {
                create(client, name, folder, &songs).await
            })
            .await
        })
    }

    fn rename_playlist<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change(false, async |client| rename(client, id, name).await)
                .await
        })
    }

    fn delete_playlist<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change(false, async |client| client.delete_playlist(id).await)
                .await
        })
    }

    fn move_playlist<'a>(&'a self, id: &'a str, folder: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            let target = folder.unwrap_or(TOP_LEVEL);
            self.change(true, async |client| {
                client.move_playlists(&[id], Some(target), &[]).await
            })
            .await
        })
    }

    fn move_playlist_folder<'a>(&'a self, id: &'a str, parent: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            let update = PlaylistFolderUpdate {
                parent_id: Some(parent.unwrap_or(TOP_LEVEL)),
                ..PlaylistFolderUpdate::default()
            };
            self.change(true, async |client| {
                client.update_playlist_folder(id, &update).await
            })
            .await
        })
    }

    fn delete_playlist_folder<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change(true, async |client| delete_folder(client, id).await)
                .await
        })
    }

    fn add_to_playlist<'a>(&'a self, id: &'a str, songs: Vec<Child>) -> Reply<'a, ()> {
        Box::pin(async move {
            let update = PlaylistUpdate {
                song_ids_to_add: &song_ids(&songs),
                ..PlaylistUpdate::default()
            };
            self.change(false, async |client| {
                client.update_playlist(id, &update).await
            })
            .await
        })
    }

    fn remove_from_playlist<'a>(&'a self, id: &'a str, index: usize) -> Reply<'a, ()> {
        Box::pin(async move {
            let index = u32::try_from(index)
                .map_err(|_| SourceError("That place in the playlist is too far on.".into()))?;
            let update = PlaylistUpdate {
                song_indexes_to_remove: &[index],
                ..PlaylistUpdate::default()
            };
            self.change(false, async |client| {
                client.update_playlist(id, &update).await
            })
            .await
        })
    }

    // The rules are Fonoteca's own extension, which Navidrome has none to try them on.
    fn smart_rules<'a>(&'a self, _id: &'a str) -> Reply<'a, SmartRules> {
        not_built("the rules of a smart playlist")
    }

    fn save_smart_playlist<'a>(
        &'a self,
        _id: Option<&'a str>,
        _name: &'a str,
        _rules: SmartRules,
    ) -> Reply<'a, String> {
        not_built("saving a smart playlist")
    }

    fn created_songs<'a>(&'a self, title: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            made_for_you::songs_of(&session, title).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::fixture;
    use opensubsonic::Playlists;

    fn folder(id: &str, parent: Option<&str>) -> PlaylistFolder {
        PlaylistFolder {
            id: id.into(),
            name: id.into(),
            parent_id: parent.map(String::from),
            sort_order: None,
        }
    }

    fn playlist_in(id: &str, folder: Option<&str>) -> Playlist {
        let json = serde_json::json!({
            "id": id, "name": id, "songCount": 0, "duration": 0,
            "created": "2026-01-01T00:00:00Z", "changed": "2026-01-01T00:00:00Z",
            "playlistFolderId": folder,
        });
        serde_json::from_value(json).expect("a playlist")
    }

    #[test]
    fn what_is_in_a_deleted_folder_goes_up_to_where_it_was() {
        let folders = [
            folder("a", None),
            folder("b", Some("a")),
            folder("c", Some("b")),
        ];
        let playlists = [playlist_in("p", Some("b")), playlist_in("q", Some("a"))];
        let expected = Lifting {
            parent: "a",
            playlists: vec!["p"],
            folders: vec!["c"],
        };
        assert_eq!(lifting(&folders, &playlists, "b"), expected);
        assert_eq!(lifting(&folders, &playlists, "a").parent, TOP_LEVEL);
    }

    #[test]
    fn a_recorded_playlist_has_its_songs_where_the_list_has_only_its_count() {
        let list: Playlists = fixture("getPlaylists.json", "playlists");
        let listed = &list.playlist[0];
        let whole: PlaylistWithSongs = fixture("getPlaylist.json", "playlist");
        assert_eq!(listed.name, "Road trip");
        assert_eq!(whole.entry.len() as i64, listed.song_count);
    }
}
