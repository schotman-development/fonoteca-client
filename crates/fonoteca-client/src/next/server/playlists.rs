//! The person's playlists and the folders they sit in, read and changed on the server.

use opensubsonic::{
    Child, Client, Playlist, PlaylistFolder, PlaylistFolderUpdate, PlaylistUpdate,
    PlaylistWithSongs,
};

use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, made_for_you};
use crate::next::source::playlists::{Organization, PlaylistSource};
use crate::next::source::{Reply, SourceError};
use crate::smart::SmartRules;

/// The extension that lets playlists sit in folders.
const FOLDERS: &str = "playlistFolders";
/// The extension that keeps playlists by rules.
const SMART_PLAYLISTS: &str = "fonotecaSmartPlaylists";
const NO_SMART_PLAYLISTS: &str = "Your server keeps no smart playlists.";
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
            // Without the server, a downloaded playlist is still there.
            let kept = session
                .problem
                .as_ref()
                .and_then(|_| self.kept_music.of(&session).playlist(id));
            match (playlist_with_songs(&session, id).await, kept) {
                (Err(_), Some(mut playlist)) => {
                    let own_cover = session.covers.localize(&mut playlist.playlist.cover_art);
                    session.covers.keep(own_cover).await;
                    session.covers.keep_songs(&mut playlist.entry).await;
                    Ok(playlist)
                }
                (found, _) => found,
            }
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

    fn create_playlist_folder<'a>(
        &'a self,
        name: &'a str,
        parent: Option<&'a str>,
    ) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change(true, async |client| {
                client
                    .create_playlist_folder(name, parent, None)
                    .await
                    .map(drop)
            })
            .await
        })
    }

    fn rename_playlist_folder<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let update = PlaylistFolderUpdate {
                name: Some(name),
                ..PlaylistFolderUpdate::default()
            };
            self.change(true, async |client| {
                client.update_playlist_folder(id, &update).await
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

    fn smart_rules<'a>(&'a self, id: &'a str) -> Reply<'a, SmartRules> {
        Box::pin(async move {
            let session = self.session()?;
            let found = playlist_with_songs(&session, id).await?;
            let given = found.playlist.smart_rules.ok_or_else(|| {
                SourceError("Your server didn't send this playlist's rules.".into())
            })?;
            SmartRules::from_value(given).map_err(SourceError)
        })
    }

    fn save_smart_playlist<'a>(
        &'a self,
        id: Option<&'a str>,
        name: &'a str,
        rules: SmartRules,
    ) -> Reply<'a, String> {
        Box::pin(async move {
            let session = self.session()?;
            if !session.client.supports(SMART_PLAYLISTS) {
                return Err(SourceError(NO_SMART_PLAYLISTS.into()));
            }
            if rules.version() >= crate::browse::smart::GROUPS_VERSION
                && !session
                    .client
                    .supports_version(SMART_PLAYLISTS, crate::browse::smart::GROUPS_VERSION)
            {
                return Err(SourceError(
                    crate::browse::smart::NO_GROUPS_ON_SERVER.into(),
                ));
            }
            let json = rules.to_json();
            let client = &session.client;
            match id {
                None => client
                    .create_smart_playlist(name, &json)
                    .await
                    .map(|made| made.playlist.id),
                Some(id) => client
                    .update_smart_playlist(id, Some(name), Some(&json))
                    .await
                    .map(|()| id.to_owned()),
            }
            .map_err(|error| SourceError(crate::browse::smart::refusal_text(&error, id.is_none())))
        })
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
    use opensubsonic::{AlbumID3WithSongs, Playlists};

    use crate::next::source::album::AlbumSource;
    use crate::next::source::folders::FolderSource;
    use crate::offline::Item;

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

    #[test]
    #[ignore = "writes the downloads folder of its process"]
    fn without_the_server_downloaded_albums_playlists_and_folders_still_open() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let address = "http://127.0.0.1:1";
        let login = crate::Login::ApiKey("secret".into());
        let session = Session::unreached(address, login, "refused".into()).unwrap();
        let album: AlbumID3WithSongs = fixture("getAlbum.json", "album");
        let playlist: PlaylistWithSongs = fixture("getPlaylist.json", "playlist");
        let (album_id, playlist_id) = (album.album.id.clone(), playlist.playlist.id.clone());
        let downloads = crate::offline::Downloads::load();
        downloads.add(address, Item::Album(album)).unwrap();
        downloads.add(address, Item::Playlist(playlist)).unwrap();
        let folder: opensubsonic::Directory = fixture("getMusicDirectory.json", "directory");
        let folder_id = folder.id.clone();
        downloads.add(address, Item::Folder(folder)).unwrap();

        let source = ServerSource::new();
        *source.session.borrow_mut() = Some(std::rc::Rc::new(session));
        let album = runtime.block_on(source.album(&album_id)).unwrap();
        assert_eq!(album.album.id, album_id);
        let playlist = runtime.block_on(source.playlist(&playlist_id)).unwrap();
        assert_eq!(playlist.playlist.id, playlist_id);
        assert!(runtime.block_on(source.playlist("never-kept")).is_err());
        let listing = runtime.block_on(source.folder(&folder_id)).unwrap();
        assert_eq!(listing.path[0].id, folder_id);
        let songs = runtime.block_on(source.folder_songs(&folder_id)).unwrap();
        assert_eq!(songs.len(), listing.songs.len());
        downloads.remove_all().unwrap();
    }

    /// A server that keeps smart playlists as Fonoteca's extension says it will, which no server
    /// here does yet: it takes the first version of the rules and refuses moods.
    mod stand_in {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        const EXTENSIONS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","openSubsonicExtensions":[{"name":"formPost","versions":[1]},{"name":"fonotecaSmartPlaylists","versions":[1]}]}}"#;
        const MADE: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","playlist":{"id":"sp-1","name":"Blues","songCount":0,"duration":0,"created":"2026-01-01T00:00:00Z","changed":"2026-01-01T00:00:00Z","readonly":true,"smart":true}}}"#;
        const NO_MOODS: &str = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":10,"message":"Rule 1: this server holds no moods, so \"mood\" cannot be asked."}}}"#;
        const OK: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

        /// The address and every request the stand-in was sent.
        pub fn serve() -> (String, Arc<Mutex<Vec<String>>>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let log = Arc::new(Mutex::new(Vec::new()));
            let requests = log.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = BufReader::new(stream.unwrap());
                    let (mut request, mut length) = (String::new(), 0);
                    loop {
                        let mut line = String::new();
                        if stream.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = n.trim().parse().unwrap();
                        }
                        request.push_str(&line);
                    }
                    let mut body = vec![0; length];
                    stream.read_exact(&mut body).unwrap();
                    request = format!("{request}\r\n{}", String::from_utf8(body).unwrap());
                    let answer = if request.contains("getOpenSubsonicExtensions") {
                        EXTENSIONS
                    } else if request.contains("SmartPlaylist") && request.contains("mood") {
                        NO_MOODS
                    } else if request.contains("createSmartPlaylist") {
                        MADE
                    } else {
                        OK
                    };
                    requests.lock().unwrap().push(request);
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                    let _ = stream.get_mut().write_all(response.as_bytes());
                }
            });
            (address, log)
        }
    }

    #[test]
    fn smart_playlists_are_kept_and_refused_as_the_extension_says() {
        use crate::smart::SmartRules;

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let (address, log) = stand_in::serve();
        let session = runtime
            .block_on(Session::open(
                &address,
                crate::Login::ApiKey("smart".into()),
            ))
            .unwrap();
        let source = ServerSource::new();
        *source.session.borrow_mut() = Some(std::rc::Rc::new(session));
        let rules = |json: &str| SmartRules::from_json(json).unwrap();
        let sent = |what: &str| {
            log.lock()
                .unwrap()
                .iter()
                .filter(|request| request.contains(what))
                .count()
        };

        let flat = rules(
            r#"{"match":"all","rules":[{"field":"albumArtist","operator":"startsWith","value":"Mi"},{"field":"year","operator":"between","value":[1990,1999]}],"sort":{"by":"rating","descending":true},"limit":30}"#,
        );
        let made = runtime.block_on(source.save_smart_playlist(None, "Blues", flat.clone()));
        assert_eq!(made.unwrap(), "sp-1");
        let kept = runtime
            .block_on(source.save_smart_playlist(Some("sp-1"), "Blues now", flat))
            .unwrap();
        assert_eq!(kept, "sp-1");
        assert_eq!(
            (sent("createSmartPlaylist"), sent("updateSmartPlaylist")),
            (1, 1)
        );
        assert!(sent("albumArtist") >= 2, "the new fields reach the server");

        let grouped = rules(
            r#"{"match":"all","rules":[{"field":"genre","operator":"is","value":"Blues"},{"match":"any","rules":[{"field":"favourite","operator":"is","value":true}]}]}"#,
        );
        let refused = runtime
            .block_on(source.save_smart_playlist(None, "Grouped", grouped))
            .unwrap_err();
        assert!(refused.to_string().contains("flat rules only"), "{refused}");
        assert_eq!(
            sent("createSmartPlaylist"),
            1,
            "nothing was sent for groups"
        );

        let moods =
            rules(r#"{"match":"all","rules":[{"field":"mood","operator":"is","value":"calm"}]}"#);
        let refused = runtime
            .block_on(source.save_smart_playlist(None, "Calm", moods))
            .unwrap_err();
        let said = refused.to_string();
        assert!(
            said.contains("holds no moods") && said.contains("Nothing is lost"),
            "{said}"
        );
    }
}
