//! The person's own tags, which can sit under one another.

use opensubsonic::{Child, Tag};

use crate::next::source::Reply;

pub trait TagSource {
    fn tags(&self) -> Reply<'_, Vec<Tag>>;
    /// The songs with the tag or with one under it.
    fn tag_songs<'a>(&'a self, tag: &'a str) -> Reply<'a, Vec<Child>>;
    /// Answers the new tag's id.
    fn create_tag<'a>(&'a self, name: &'a str, parent: Option<&'a str>) -> Reply<'a, String>;
    fn rename_tag<'a>(&'a self, tag: &'a str, name: &'a str) -> Reply<'a, ()>;
    /// Puts the tag on the songs, or takes it off them.
    fn mark_songs<'a>(&'a self, tag: &'a str, songs: &'a [String], on: bool) -> Reply<'a, ()>;
    /// Moves a tag under `parent`, or to the top.
    fn move_tag<'a>(&'a self, tag: &'a str, parent: Option<&'a str>) -> Reply<'a, ()>;
    /// Deletes a tag and those under it. The songs stay.
    fn delete_tag<'a>(&'a self, tag: &'a str) -> Reply<'a, ()>;
}
