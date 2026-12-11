//! The Tags page without a window: the tags of one level as tiles, where a tag can move, and which
//! menu or question is up.

use opensubsonic::Tag;

use crate::browse::{count, tag_nodes, tree};

/// What a path of folder or tag names puts between them.
const PATH_SEPARATOR: &str = " / ";
/// The move target that takes a tag out of every other.
const TOP_LABEL: &str = "Tags";

#[derive(Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub detail: String,
    /// A tag with tags under it opens as a folder.
    pub is_folder: bool,
}

fn children<'a>(tags: &'a [Tag], parent: Option<&'a str>) -> impl Iterator<Item = &'a Tag> {
    tags.iter()
        .filter(move |tag| tag.parent_id.as_deref() == parent)
}

/// The tags under `folder`, or at the top, by name.
pub fn entries(tags: &[Tag], folder: Option<&str>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = children(tags, folder)
        .map(|tag| {
            let inside = children(tags, Some(&tag.id)).count();
            let detail = if inside > 0 {
                count(inside, "tag", "tags")
            } else {
                let songs = usize::try_from(tag.song_count).unwrap_or_default();
                count(songs, "track", "tracks")
            };
            Entry {
                id: tag.id.clone(),
                name: tag.name.clone(),
                detail,
                is_folder: inside > 0,
            }
        })
        .collect();
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    entries
}

/// The tags down to `id`, that one last.
pub fn path<'a>(tags: &'a [Tag], id: &str) -> Vec<&'a Tag> {
    let mut path = Vec::new();
    let mut next = tags.iter().find(|tag| tag.id == id);
    while let Some(tag) = next {
        path.push(tag);
        // The length bound ends a server's loop of parents.
        next = tags
            .iter()
            .find(|parent| Some(&parent.id) == tag.parent_id.as_ref())
            .filter(|_| path.len() < tags.len());
    }
    path.reverse();
    path
}

/// Where the tag `moved` can go: the top, and every tag not in it, each as its path.
pub fn move_targets(tags: &[Tag], moved: &str) -> Vec<(Option<String>, String)> {
    let nodes = tag_nodes(tags);
    let under = tree(&nodes).into_iter().filter_map(|((id, ..), _)| {
        let path = path(tags, id);
        if path.iter().any(|tag| tag.id == moved) {
            return None;
        }
        let names: Vec<&str> = path.iter().map(|tag| tag.name.as_str()).collect();
        Some((Some(id.to_owned()), names.join(PATH_SEPARATOR)))
    });
    [(None, TOP_LABEL.to_owned())]
        .into_iter()
        .chain(under)
        .collect()
}

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Overlay {
    #[default]
    Nothing,
    /// The menu of the tag with this id, hung at a place on the window.
    Menu {
        tag: String,
        x: f32,
        y: f32,
    },
    /// The same menu showing where the tag can move.
    MoveTo {
        tag: String,
        x: f32,
        y: f32,
    },
    /// The question for a new tag's name, under `parent` or at the top.
    NewTag {
        parent: Option<String>,
    },
    Delete {
        tag: String,
    },
}

impl Overlay {
    /// What closing the topmost popup leaves.
    pub fn closed(&self) -> Self {
        match self {
            Overlay::MoveTo { tag, x, y } => Overlay::Menu {
                tag: tag.clone(),
                x: *x,
                y: *y,
            },
            _ => Overlay::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    fn tag(id: &str, name: &str, parent: Option<&str>) -> Tag {
        from_value(json!({ "id": id, "name": name, "parentId": parent, "songCount": 2 })).unwrap()
    }

    fn tags() -> Vec<Tag> {
        vec![
            tag("1", "mood", None),
            tag("2", "Calm", Some("1")),
            tag("3", "Dinner", None),
            tag("4", "Still", Some("2")),
        ]
    }

    #[test]
    fn a_level_lists_its_own_tags_by_name_and_says_which_open() {
        let top = entries(&tags(), None);
        assert_eq!(top[0].name, "Dinner");
        assert_eq!(top[0].detail, "2 tracks");
        assert!(top[1].is_folder);
        assert_eq!(top[1].detail, "1 tag");
        assert_eq!(entries(&tags(), Some("1")).len(), 1);
    }

    #[test]
    fn a_tag_cannot_move_into_itself_or_what_is_in_it() {
        let targets = move_targets(&tags(), "2");
        let labels: Vec<_> = targets.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels, ["Tags", "Dinner", "mood"]);
        assert_eq!(move_targets(&tags(), "3")[2].1, "mood / Calm");
    }

    #[test]
    fn closing_the_move_list_goes_back_to_the_menu() {
        let (tag, x, y) = ("1".to_owned(), 1.0, 2.0);
        let moving = Overlay::MoveTo { tag, x, y };
        assert!(matches!(moving.closed(), Overlay::Menu { .. }));
        assert_eq!(moving.closed().closed(), Overlay::Nothing);
    }
}
