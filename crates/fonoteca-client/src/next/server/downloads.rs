//! What is kept on this device: asking for it, letting go of it and loving what is kept. The
//! files themselves come from the old app's offline folder, fetched by [`runner`].

mod runner;

use std::cell::Cell;
use std::iter::once;
use std::rc::Rc;

use opensubsonic::Client;

use crate::next::server::covers::{self, Covers};
use crate::next::server::session::{Session, failed};
use crate::next::server::{ServerSource, loves};
use crate::next::source::downloads::DownloadsSource;
use crate::next::source::{Reply, SourceError};
use crate::offline::{Downloads, Item};
use crate::prefs::{self, Prefs};
use crate::quality;

/// The downloads of this device, which all of the settings and the pages share.
pub struct KeptMusic {
    downloads: Downloads,
    /// Whether what the last run left was picked up, which needs the account to fetch for.
    has_resumed: Cell<bool>,
}

impl KeptMusic {
    pub fn new() -> Self {
        let downloads = Downloads::load();
        // The notification's stop, as the old app's own is.
        #[cfg(target_os = "android")]
        crate::download_job::on_stop({
            let downloads = downloads.clone();
            move || downloads.halt("Downloads stopped.".to_owned())
        });
        Self {
            downloads,
            has_resumed: Cell::new(false),
        }
    }

    pub fn has_songs_from(&self, server: &str) -> bool {
        self.downloads.has_songs_from(server)
    }

    /// Deletes every download: they go with the account.
    pub fn remove_all(&self) -> std::io::Result<()> {
        self.has_resumed.set(false);
        self.downloads.remove_all()
    }

    /// The downloads, with what the last run left picked up the first time they are asked for.
    pub fn of(&self, session: &Session) -> &Downloads {
        // While the server isn't there, a song plays in whatever quality it is kept in, and
        // nothing is fetched until it answers.
        let is_offline = session.problem.is_some();
        self.downloads.set_offline(is_offline);
        if !is_offline && !self.has_resumed.replace(true) {
            let saved = prefs::load();
            self.downloads
                .set_limit(crate::offline::limit_of(saved.download_limit as usize));
            self.downloads.clear_partials();
            self.choose_quality(&session.client, &saved);
            self.fetch(session);
        }
        &self.downloads
    }

    /// Takes up what the settings ask for that changed, for the account in use if there is one.
    pub fn preferences_changed(&self, before: &Prefs, after: &Prefs, session: Option<&Session>) {
        if before.download_limit != after.download_limit {
            let limit = crate::offline::limit_of(after.download_limit as usize);
            self.downloads.set_limit(limit);
        }
        let Some(session) = session else { return };
        self.choose_quality(&session.client, after);
        if before.download_limit != after.download_limit
            || before.download_on_mobile_data != after.download_on_mobile_data
        {
            self.fetch(session);
        }
    }

    pub fn fetch(&self, session: &Session) {
        runner::pump(self.downloads.clone(), session.client.clone());
    }

    /// Has songs fetched in the format and bitrate, or the level, the settings pick, for the
    /// server in use.
    fn choose_quality(&self, client: &Client, saved: &Prefs) {
        let decides = client.supports(quality::TRANSCODING);
        let (format, bit_rate) = quality::download_request(saved, decides);
        self.downloads.set_quality(format, bit_rate);
    }
}

/// Every cover of what an item holds, which the pages draw as files.
fn cover_fields(item: &mut Item) -> Vec<&mut Option<String>> {
    fn of_songs(songs: &mut [opensubsonic::Child]) -> impl Iterator<Item = &mut Option<String>> {
        songs.iter_mut().map(|song| &mut song.cover_art)
    }
    match item {
        Item::Album(album) => once(&mut album.album.cover_art)
            .chain(of_songs(&mut album.song))
            .collect(),
        Item::Playlist(playlist) => once(&mut playlist.playlist.cover_art)
            .chain(of_songs(&mut playlist.entry))
            .collect(),
        Item::Song(song) => vec![&mut song.cover_art],
        Item::Folder(folder) => of_songs(&mut folder.child).collect(),
    }
}

/// Writes the cover files of `ids` out of what was kept for offline use, where they are not there.
async fn restore_covers(covers: &Covers, downloads: &Downloads, ids: &[String]) {
    let wanted: Vec<_> = ids
        .iter()
        .filter(|id| !covers.path_of(id).exists())
        .filter_map(|id| Some((covers.path_of(id), downloads.cover(id)?)))
        .collect();
    tokio::task::spawn_blocking(move || {
        for (path, bytes) in wanted {
            if let Err(error) = covers::write(&path, &bytes) {
                eprintln!("A kept cover wasn't restored: {error}");
            }
        }
    })
    .await
    .expect("restoring covers does not panic");
}

fn io_failed(error: std::io::Error) -> SourceError {
    SourceError(error.to_string())
}

impl ServerSource {
    fn kept(&self) -> Result<(Rc<Session>, &Downloads), SourceError> {
        let session = self.session()?;
        let downloads = self.kept_music.of(&session);
        Ok((session, downloads))
    }
}

impl DownloadsSource for ServerSource {
    fn downloads(&self) -> Reply<'_, Vec<Item>> {
        Box::pin(async move {
            let (session, downloads) = self.kept()?;
            let mut items = downloads.items();
            let ids: Vec<String> = (items.iter_mut().flat_map(cover_fields))
                .filter_map(|field| session.covers.localize(field))
                .collect();
            restore_covers(&session.covers, downloads, &ids).await;
            session.covers.keep(ids).await;
            Ok(items)
        })
    }

    fn add_download(&self, mut item: Item) -> Reply<'_, ()> {
        Box::pin(async move {
            let (session, downloads) = self.kept()?;
            // The pages hold covers as files; the downloads fetch them by their ids.
            for field in cover_fields(&mut item) {
                session.covers.delocalize(field);
            }
            downloads.add(&session.address, item).map_err(io_failed)?;
            self.kept_music.fetch(&session);
            Ok(())
        })
    }

    fn remove_download<'a>(&'a self, link: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let (session, downloads) = self.kept()?;
            let removed = downloads.remove(link);
            self.kept_music.fetch(&session);
            removed.map_err(io_failed)
        })
    }

    /// The server's heart is the truth; the kept copy of the song follows it.
    fn set_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let (session, downloads) = self.kept()?;
            let client = &session.client;
            let answer = match loved {
                true => client.star(&[song], &[], &[]).await,
                false => client.unstar(&[song], &[], &[]).await,
            };
            answer.map_err(failed)?;
            loves::sync(session.clone());
            let kept = downloads.items().into_iter().find_map(|item| match item {
                Item::Song(mut kept) if kept.id == song => {
                    kept.starred = loved.then(String::new);
                    Some(Item::Song(kept))
                }
                _ => None,
            });
            if let Some(kept) = kept {
                downloads.follow(kept).map_err(io_failed)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use opensubsonic::Child;

    use super::*;
    use crate::next::server::tests::covers;

    #[test]
    fn a_kept_song_shows_its_cover_as_a_file_and_is_kept_by_the_cover_id() {
        let covers = covers();
        let song = Child {
            cover_art: Some("al-1".into()),
            ..Child::default()
        };
        let mut item = Item::Song(Box::new(song));
        for field in cover_fields(&mut item) {
            assert_eq!(covers.localize(field).as_deref(), Some("al-1"));
        }
        let Item::Song(shown) = &item else { panic!() };
        assert!(
            shown
                .cover_art
                .as_deref()
                .is_some_and(|path| path.ends_with(".png"))
        );
        for field in cover_fields(&mut item) {
            covers.delocalize(field);
        }
        assert_eq!(item.cover_art(), Some("al-1"));
    }
}
