//! The library as the folders it is stored in.

use opensubsonic::Child;

use crate::next::source::Reply;

#[derive(Clone, PartialEq, Debug)]
pub struct MusicFolder {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Default, Debug)]
pub struct Listing {
    /// The folders down to this one, this one last; none at the root.
    pub path: Vec<MusicFolder>,
    pub folders: Vec<MusicFolder>,
    pub songs: Vec<Child>,
}

pub trait FolderSource {
    /// What is in the folder with this id; the root's id is empty.
    fn folder<'a>(&'a self, id: &'a str) -> Reply<'a, Listing>;
    /// Every song in the folder and in those below it.
    fn folder_songs<'a>(&'a self, id: &'a str) -> Reply<'a, Vec<Child>>;
}
