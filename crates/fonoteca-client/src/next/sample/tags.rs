//! Invented tags over the sample songs.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use opensubsonic::{Child, Tag};

use crate::next::sample::{Sample, sample_songs};
use crate::next::source::Reply;
use crate::next::source::tags::TagSource;

/// Name and the tag it is under, which comes before it.
const TAGS: [(&str, &str); 24] = [
    ("Mood", ""),
    ("Occasion", ""),
    ("Late night", ""),
    ("Morning", ""),
    ("Focus", ""),
    ("Road trip", ""),
    ("Rainy day", ""),
    ("Summer", ""),
    ("Winter", ""),
    ("Dinner", ""),
    ("Workout", ""),
    ("Quiet", ""),
    ("Loud", ""),
    ("Favourite openers", ""),
    ("Closers", ""),
    ("Instrumental", ""),
    ("Duets", ""),
    ("Live takes", ""),
    ("Calm", "Mood"),
    ("Bright", "Mood"),
    ("Wistful", "Mood"),
    ("Birthday", "Occasion"),
    ("Travel", "Occasion"),
    ("Wedding", "Occasion"),
];
/// Each tag is on every such song, counted from its own place.
const SONGS_APART: usize = 7;

pub struct Tagged {
    tags: RefCell<Vec<Tag>>,
    next_id: Cell<usize>,
    /// What the person ticked (true) and unticked since, by tag and song.
    marked: RefCell<HashMap<(String, String), bool>>,
}

fn id_of(place: usize) -> String {
    format!("sample-tag-{place}")
}

impl Default for Tagged {
    fn default() -> Self {
        let tags = TAGS
            .iter()
            .enumerate()
            .map(|(place, &(name, parent))| Tag {
                id: id_of(place),
                name: name.into(),
                parent_id: TAGS.iter().position(|(n, _)| *n == parent).map(id_of),
                song_count: 0,
            })
            .collect();
        Self {
            tags: RefCell::new(tags),
            next_id: Cell::new(TAGS.len()),
            marked: RefCell::default(),
        }
    }
}

impl Tagged {
    /// The tag and those under it.
    fn subtree(&self, root: &str) -> HashSet<String> {
        let tags = self.tags.borrow();
        let mut found = HashSet::from([root.to_owned()]);
        while let Some(child) = tags.iter().find(|tag| {
            !found.contains(&tag.id) && tag.parent_id.as_ref().is_some_and(|p| found.contains(p))
        }) {
            found.insert(child.id.clone());
        }
        found
    }

    /// The songs of the tags the sample began with, and those ticked since.
    fn songs(&self, tag: &str) -> Vec<Child> {
        let places: Vec<usize> = self
            .subtree(tag)
            .iter()
            .filter_map(|id| (0..TAGS.len()).find(|&place| id_of(place) == *id))
            .collect();
        let marked = self.marked.borrow();
        sample_songs()
            .into_iter()
            .enumerate()
            .filter(|(at, song)| {
                let ticked = marked.get(&(tag.to_owned(), song.id.clone()));
                ticked.copied().unwrap_or_else(|| {
                    places
                        .iter()
                        .any(|place| at % (TAGS.len() * SONGS_APART) % TAGS.len() == *place)
                })
            })
            .map(|(_, song)| song)
            .collect()
    }
}

impl TagSource for Sample {
    fn tags(&self) -> Reply<'_, Vec<Tag>> {
        Box::pin(async {
            let mut tags = self.tags.tags.borrow().clone();
            for tag in &mut tags {
                tag.song_count = self.tags.songs(&tag.id).len() as i64;
            }
            Ok(tags)
        })
    }

    fn tag_songs<'a>(&'a self, tag: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let mut songs = self.tags.songs(tag);
            self.tracks.mark(&mut songs);
            Ok(songs)
        })
    }

    fn rename_tag<'a>(&'a self, tag: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            if let Some(renamed) = self.tags.tags.borrow_mut().iter_mut().find(|t| t.id == tag) {
                renamed.name = name.into();
            }
            Ok(())
        })
    }

    fn mark_songs<'a>(&'a self, tag: &'a str, songs: &'a [String], on: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let mut marked = self.tags.marked.borrow_mut();
            for song in songs {
                marked.insert((tag.to_owned(), song.clone()), on);
            }
            Ok(())
        })
    }

    fn create_tag<'a>(&'a self, name: &'a str, parent: Option<&'a str>) -> Reply<'a, String> {
        Box::pin(async move {
            let place = self.tags.next_id.get();
            self.tags.next_id.set(place + 1);
            self.tags.tags.borrow_mut().push(Tag {
                id: id_of(place),
                name: name.into(),
                parent_id: parent.map(String::from),
                song_count: 0,
            });
            Ok(id_of(place))
        })
    }

    fn move_tag<'a>(&'a self, tag: &'a str, parent: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            if let Some(moved) = self.tags.tags.borrow_mut().iter_mut().find(|t| t.id == tag) {
                moved.parent_id = parent.map(String::from);
            }
            Ok(())
        })
    }

    fn delete_tag<'a>(&'a self, tag: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let gone = self.tags.subtree(tag);
            self.tags
                .tags
                .borrow_mut()
                .retain(|t| !gone.contains(&t.id));
            Ok(())
        })
    }
}
