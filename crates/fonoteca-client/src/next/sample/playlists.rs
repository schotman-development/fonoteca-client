//! Invented playlists and their folders, which the playlist pages change.

use std::cell::{Cell, RefCell};

use opensubsonic::{Child, Playlist, PlaylistFolder, PlaylistWithSongs};

use crate::next::sample::{PLAYLISTS, Sample, cover_of, sample_songs, tracks};
use crate::next::source::playlists::{Organization, PlaylistSource};
use crate::next::source::{Reply, SourceError};
use crate::prefs;
use crate::rules::{Entry, Group, Matching, Now, today};
use crate::smart::{Field, Operator, Rule, SmartRules, Sort, SortKey, Value, select};

/// For each of `PLAYLISTS`, the folder it is in and whether it is kept by rules.
const PLACED: [(&str, bool); PLAYLISTS.len()] = [
    ("", false),
    ("Travel", false),
    ("Moods", false),
    ("", true),
    ("Moods", false),
];
const FOLDERS: [&str; 5] = ["Moods", "Travel", "Archive", "Parties", "Study"];
const SONGS_PER_PLAYLIST: usize = 24;
const MADE_ON: &str = "2026-10-02T09:00:00Z";

struct Kept {
    playlist: Playlist,
    songs: Vec<Child>,
    /// What a smart playlist is kept by.
    rules: Option<SmartRules>,
}

pub struct Playlists {
    kept: RefCell<Vec<Kept>>,
    folders: RefCell<Vec<PlaylistFolder>>,
    next_id: Cell<usize>,
}

/// The id of the playlist made `number`th, those of `PLAYLISTS` first.
pub(super) fn playlist_id(number: usize) -> String {
    format!("sample-playlist-{number}")
}

fn folder_id(name: &str) -> String {
    format!("sample-folder-{name}")
}

/// Songs spread over the library, different for each `seed`.
fn some_songs(seed: usize) -> Vec<Child> {
    let songs = sample_songs();
    (0..SONGS_PER_PLAYLIST)
        .map(|at| songs[(seed * 31 + at * 13) % songs.len()].clone())
        .collect()
}

fn made(id: usize, name: &str, folder: Option<String>) -> Playlist {
    Playlist {
        id: playlist_id(id),
        name: name.into(),
        comment: None,
        owner: None,
        public: None,
        song_count: 0,
        duration: 0,
        created: MADE_ON.into(),
        changed: MADE_ON.into(),
        cover_art: Some(cover_of(id).display().to_string()),
        allowed_user: Vec::new(),
        readonly: None,
        valid_until: None,
        playlist_folder_id: folder,
        playlist_folder_sort_order: None,
        smart: None,
        smart_rules: None,
    }
}

/// Marked as a server marks a smart playlist whose rules it gives; `Kept` holds the rules.
fn as_smart(playlist: Playlist) -> Playlist {
    Playlist {
        readonly: Some(true),
        smart: Some(true),
        smart_rules: Some(serde_json::Value::Null),
        ..playlist
    }
}

/// What the sample's smart playlist is kept by: a rule, and a group of rules beside it.
fn focus_rules() -> SmartRules {
    let genre = |name: &str| {
        Entry::Leaf(Rule {
            field: Field::Genre,
            operator: Operator::Is,
            value: Some(Value::Text(name.into())),
        })
    };
    SmartRules {
        root: Group {
            match_all: true,
            rules: vec![
                Entry::Leaf(Rule {
                    field: Field::PlayCount,
                    operator: Operator::GreaterThan,
                    value: Some(Value::Number(2)),
                }),
                Entry::Group(Group {
                    match_all: false,
                    rules: vec![genre("Electronic"), genre("Jazz")],
                }),
            ],
        },
        sort: Sort {
            by: SortKey::PlayCount,
            descending: true,
        },
        limit: Some(SONGS_PER_PLAYLIST as u32),
    }
}

/// The songs of the library the rules pick, with the loved ones marked for a rule on them.
fn picked_by(rules: &SmartRules, loved: &tracks::Loved) -> Vec<Child> {
    let mut songs = sample_songs();
    loved.mark(&mut songs);
    let tags = Default::default();
    let seconds = prefs::now();
    let now = Now {
        today: today(seconds),
        matching: Matching::Device,
        tags: &tags,
    };
    select(&songs, rules, &now, seconds / 3600)
        .into_iter()
        .cloned()
        .collect()
}

impl Kept {
    /// The playlist with its count and length as its songs now are.
    fn counted(&self) -> Playlist {
        Playlist {
            song_count: self.songs.len() as i64,
            duration: self.songs.iter().filter_map(|song| song.duration).sum(),
            ..self.playlist.clone()
        }
    }
}

impl Default for Playlists {
    fn default() -> Self {
        let kept = PLAYLISTS
            .iter()
            .zip(PLACED)
            .enumerate()
            .map(|(id, (&name, (folder, smart)))| {
                let folder = (!folder.is_empty()).then(|| folder_id(folder));
                let rules = smart.then(focus_rules);
                let songs = match &rules {
                    Some(rules) => picked_by(rules, &tracks::Loved::default()),
                    None => some_songs(id),
                };
                Kept {
                    playlist: if smart {
                        as_smart(made(id, name, folder))
                    } else {
                        made(id, name, folder)
                    },
                    songs,
                    rules,
                }
            })
            .collect();
        let folders = FOLDERS
            .iter()
            .map(|&name| PlaylistFolder {
                id: folder_id(name),
                name: name.into(),
                parent_id: None,
                sort_order: None,
            })
            .collect();
        Self {
            kept: RefCell::new(kept),
            folders: RefCell::new(folders),
            next_id: Cell::new(PLAYLISTS.len()),
        }
    }
}

impl Playlists {
    fn change(&self, id: &str, change: impl FnOnce(&mut Kept)) -> Result<(), SourceError> {
        let mut kept = self.kept.borrow_mut();
        let found = kept.iter_mut().find(|kept| kept.playlist.id == id);
        change(found.ok_or_else(|| missing(id))?);
        Ok(())
    }
}

fn missing(id: &str) -> SourceError {
    SourceError(format!("There is no playlist {id}."))
}

impl PlaylistSource for Sample {
    fn playlist_organization(&self) -> Reply<'_, Organization> {
        Box::pin(async {
            Ok(Organization {
                playlists: self
                    .playlists
                    .kept
                    .borrow()
                    .iter()
                    .map(Kept::counted)
                    .collect(),
                folders: self.playlists.folders.borrow().clone(),
            })
        })
    }

    fn playlist<'a>(&'a self, id: &'a str) -> Reply<'a, PlaylistWithSongs> {
        Box::pin(async move {
            let kept = self.playlists.kept.borrow();
            let found = kept.iter().find(|kept| kept.playlist.id == id);
            let found = found.ok_or_else(|| missing(id))?;
            let mut entry = found.songs.clone();
            self.tracks.mark(&mut entry);
            Ok(PlaylistWithSongs {
                playlist: found.counted(),
                entry,
            })
        })
    }

    fn create_playlist<'a>(
        &'a self,
        name: &'a str,
        folder: Option<&'a str>,
        songs: Vec<Child>,
    ) -> Reply<'a, ()> {
        Box::pin(async move {
            let id = self.playlists.next_id.get();
            self.playlists.next_id.set(id + 1);
            self.playlists.kept.borrow_mut().push(Kept {
                playlist: made(id, name, folder.map(String::from)),
                songs,
                rules: None,
            });
            Ok(())
        })
    }

    fn rename_playlist<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.playlists
                .change(id, |kept| kept.playlist.name = name.into())
        })
    }

    fn delete_playlist<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.playlists
                .kept
                .borrow_mut()
                .retain(|kept| kept.playlist.id != id);
            Ok(())
        })
    }

    fn move_playlist<'a>(&'a self, id: &'a str, folder: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            self.playlists.change(id, |kept| {
                kept.playlist.playlist_folder_id = folder.map(String::from);
            })
        })
    }

    fn move_playlist_folder<'a>(&'a self, id: &'a str, parent: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            if let Some(moved) = self
                .playlists
                .folders
                .borrow_mut()
                .iter_mut()
                .find(|f| f.id == id)
            {
                moved.parent_id = parent.map(String::from);
            }
            Ok(())
        })
    }

    fn create_playlist_folder<'a>(
        &'a self,
        name: &'a str,
        parent: Option<&'a str>,
    ) -> Reply<'a, ()> {
        Box::pin(async move {
            self.playlists.folders.borrow_mut().push(PlaylistFolder {
                id: folder_id(name),
                name: name.into(),
                parent_id: parent.map(String::from),
                sort_order: None,
            });
            Ok(())
        })
    }

    fn rename_playlist_folder<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            if let Some(folder) = self
                .playlists
                .folders
                .borrow_mut()
                .iter_mut()
                .find(|f| f.id == id)
            {
                folder.name = name.into();
            }
            Ok(())
        })
    }

    fn delete_playlist_folder<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let mut folders = self.playlists.folders.borrow_mut();
            let parent = folders
                .iter()
                .find(|folder| folder.id == id)
                .and_then(|folder| folder.parent_id.clone());
            folders.retain(|folder| folder.id != id);
            for folder in folders.iter_mut() {
                if folder.parent_id.as_deref() == Some(id) {
                    folder.parent_id = parent.clone();
                }
            }
            for kept in self.playlists.kept.borrow_mut().iter_mut() {
                if kept.playlist.playlist_folder_id.as_deref() == Some(id) {
                    kept.playlist.playlist_folder_id = parent.clone();
                }
            }
            Ok(())
        })
    }

    fn add_to_playlist<'a>(&'a self, id: &'a str, songs: Vec<Child>) -> Reply<'a, ()> {
        Box::pin(async move { self.playlists.change(id, |kept| kept.songs.extend(songs)) })
    }

    fn remove_from_playlist<'a>(&'a self, id: &'a str, index: usize) -> Reply<'a, ()> {
        Box::pin(async move {
            self.playlists.change(id, |kept| {
                if index < kept.songs.len() {
                    kept.songs.remove(index);
                }
            })
        })
    }

    fn smart_rules<'a>(&'a self, id: &'a str) -> Reply<'a, SmartRules> {
        Box::pin(async move {
            let kept = self.playlists.kept.borrow();
            let found = kept.iter().find(|kept| kept.playlist.id == id);
            let rules = found.ok_or_else(|| missing(id))?.rules.clone();
            rules.ok_or_else(|| SourceError("This playlist has no rules to edit.".into()))
        })
    }

    fn save_smart_playlist<'a>(
        &'a self,
        id: Option<&'a str>,
        name: &'a str,
        rules: SmartRules,
    ) -> Reply<'a, String> {
        Box::pin(async move {
            let songs = picked_by(&rules, &self.tracks);
            if let Some(id) = id {
                self.playlists.change(id, |kept| {
                    kept.playlist.name = name.into();
                    kept.songs = songs;
                    kept.rules = Some(rules);
                })?;
                return Ok(id.to_owned());
            }
            let number = self.playlists.next_id.get();
            self.playlists.next_id.set(number + 1);
            self.playlists.kept.borrow_mut().push(Kept {
                playlist: as_smart(made(number, name, None)),
                songs,
                rules: Some(rules),
            });
            Ok(playlist_id(number))
        })
    }

    fn created_songs<'a>(&'a self, title: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let mut songs = some_songs(title.len());
            self.tracks.mark(&mut songs);
            Ok(songs)
        })
    }
}
