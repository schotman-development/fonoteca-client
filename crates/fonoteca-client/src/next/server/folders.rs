//! The library as the folders it is stored in.

use opensubsonic::{Child, Client, Directory};

use crate::browse::{top_level, whole_folder};
use crate::next::server::ServerSource;
use crate::next::server::session::{Session, failed};
use crate::next::source::folders::{FolderSource, Listing, MusicFolder};
use crate::next::source::{Reply, SourceError};

/// The id the folder page gives the top of the library.
const ROOT: &str = "";

fn folder_of(entry: &Child) -> MusicFolder {
    MusicFolder {
        id: entry.id.clone(),
        name: entry.title.clone(),
    }
}

/// Folders first, as they are listed, and the songs beside them.
fn split(entries: Vec<Child>) -> (Vec<MusicFolder>, Vec<Child>) {
    let (folders, songs): (Vec<Child>, Vec<Child>) =
        entries.into_iter().partition(|entry| entry.is_dir);
    (folders.iter().map(folder_of).collect(), songs)
}

/// The folders down to `directory`, this one last. A server names the parent of its top folders
/// too, but none that can be asked for, which ends the walk.
async fn path_to(client: &Client, directory: &Directory) -> opensubsonic::Result<Vec<MusicFolder>> {
    let mut path = vec![MusicFolder {
        id: directory.id.clone(),
        name: directory.name.clone(),
    }];
    let mut parent = directory.parent.clone();
    while let Some(id) = parent.filter(|id| !path.iter().any(|seen| seen.id == *id)) {
        let Ok(above) = client.get_music_directory(&id).await else {
            break;
        };
        parent = above.parent.clone();
        path.push(MusicFolder {
            id: above.id,
            name: above.name,
        });
    }
    path.reverse();
    Ok(path)
}

async fn listing(session: &Session, id: &str) -> Result<Listing, SourceError> {
    let id = id.to_owned();
    let (path, entries) = session
        .read(async move |client| {
            if id == ROOT {
                let indexes = client.get_indexes(None, None).await?;
                return Ok((Vec::new(), indexes.map(top_level).unwrap_or_default()));
            }
            let directory = client.get_music_directory(&id).await?;
            let path = path_to(client, &directory).await?;
            Ok((path, directory.child))
        })
        .await?;
    let (folders, mut songs) = split(entries);
    session.covers.keep_songs(&mut songs).await;
    Ok(Listing {
        path,
        folders,
        songs,
    })
}

/// A downloaded folder holds every song that was under it, so it stands alone in its path.
async fn kept_listing(session: &Session, directory: Directory) -> Listing {
    let path = vec![MusicFolder {
        id: directory.id,
        name: directory.name,
    }];
    let (folders, mut songs) = split(directory.child);
    session.covers.keep_songs(&mut songs).await;
    Listing {
        path,
        folders,
        songs,
    }
}

async fn songs_below(session: &Session, id: &str) -> Result<Vec<Child>, SourceError> {
    let client = &session.client;
    let mut songs = if id == ROOT {
        let indexes = client.get_indexes(None, None).await.map_err(failed)?;
        let mut songs = Vec::new();
        for entry in indexes.map(top_level).unwrap_or_default() {
            if entry.is_dir {
                let inside = whole_folder(client, &entry.id).await.map_err(failed)?;
                songs.extend(inside.child);
            } else {
                songs.push(entry);
            }
        }
        songs
    } else {
        whole_folder(client, id).await.map_err(failed)?.child
    };
    session.covers.keep_songs(&mut songs).await;
    Ok(songs)
}

impl FolderSource for ServerSource {
    fn folder<'a>(&'a self, id: &'a str) -> Reply<'a, Listing> {
        Box::pin(async move {
            let session = self.session()?;
            // Without the server, a downloaded folder is still there.
            let kept = session
                .problem
                .as_ref()
                .and_then(|_| self.kept_music.of(&session).folder(id));
            match (listing(&session, id).await, kept) {
                (Err(_), Some(kept)) => Ok(kept_listing(&session, kept).await),
                (found, _) => found,
            }
        })
    }

    fn folder_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            let kept = session
                .problem
                .as_ref()
                .and_then(|_| self.kept_music.of(&session).folder(id));
            match kept {
                Some(kept) => Ok(kept_listing(&session, kept).await.songs),
                None => songs_below(&session, id).await,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::server::tests::fixture;
    use opensubsonic::Indexes;

    fn entry(id: &str, title: &str, is_dir: bool) -> Child {
        Child {
            id: id.into(),
            title: title.into(),
            is_dir,
            ..Child::default()
        }
    }

    #[test]
    fn folders_and_songs_are_told_apart_in_their_order() {
        let (folders, songs) = split(vec![
            entry("1", "Song", false),
            entry("2", "Folder B", true),
            entry("3", "Folder A", true),
        ]);
        let names: Vec<&str> = folders.iter().map(|folder| folder.name.as_str()).collect();
        assert_eq!(names, ["Folder B", "Folder A"]);
        assert_eq!(songs.len(), 1);
    }

    #[test]
    fn the_top_of_the_library_lists_its_folders() {
        let indexes: Indexes = fixture("getIndexes.json", "indexes");
        let (folders, songs) = split(top_level(indexes));
        assert!(folders.iter().any(|folder| folder.name == "Ilse Brand"));
        assert!(songs.is_empty());
    }

    #[test]
    fn a_folder_lists_the_albums_under_it() {
        let directory: Directory = fixture("getMusicDirectory.json", "directory");
        let (folders, _) = split(directory.child);
        assert_eq!(folders[0].name, "Paper Boats");
    }
}
