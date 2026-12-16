//! The person's playlists and the folders they sit in.

use opensubsonic::{Child, Playlist, PlaylistFolder, PlaylistWithSongs};

use crate::next::source::Reply;
use crate::smart::SmartRules;

#[derive(Clone, Default, Debug)]
pub struct Organization {
    /// A smart playlist is one that is read only.
    pub playlists: Vec<Playlist>,
    pub folders: Vec<PlaylistFolder>,
}

pub trait PlaylistSource {
    fn playlist_organization(&self) -> Reply<'_, Organization>;
    fn playlist<'a>(&'a self, id: &'a str) -> Reply<'a, PlaylistWithSongs>;
    fn create_playlist<'a>(
        &'a self,
        name: &'a str,
        folder: Option<&'a str>,
        songs: Vec<Child>,
    ) -> Reply<'a, ()>;
    fn create_playlist_folder<'a>(
        &'a self,
        name: &'a str,
        parent: Option<&'a str>,
    ) -> Reply<'a, ()>;
    fn rename_playlist_folder<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()>;
    fn rename_playlist<'a>(&'a self, id: &'a str, name: &'a str) -> Reply<'a, ()>;
    fn delete_playlist<'a>(&'a self, id: &'a str) -> Reply<'a, ()>;
    fn move_playlist<'a>(&'a self, id: &'a str, folder: Option<&'a str>) -> Reply<'a, ()>;
    fn move_playlist_folder<'a>(&'a self, id: &'a str, parent: Option<&'a str>) -> Reply<'a, ()>;
    /// Deletes the folder; what was in it moves up to where it was.
    fn delete_playlist_folder<'a>(&'a self, id: &'a str) -> Reply<'a, ()>;
    fn add_to_playlist<'a>(&'a self, id: &'a str, songs: Vec<Child>) -> Reply<'a, ()>;
    /// Takes the song at `index` out.
    fn remove_from_playlist<'a>(&'a self, id: &'a str, index: usize) -> Reply<'a, ()>;
    /// The rules a smart playlist is kept by.
    fn smart_rules<'a>(&'a self, id: &'a str) -> Reply<'a, SmartRules>;
    /// Makes a smart playlist, or sets the name and rules of the one with `id`; answers its id.
    fn save_smart_playlist<'a>(
        &'a self,
        id: Option<&'a str>,
        name: &'a str,
        rules: SmartRules,
    ) -> Reply<'a, String>;
    /// The songs of a playlist that was made for the person.
    fn created_songs<'a>(&'a self, title: &'a str) -> Reply<'a, Vec<Child>>;
}
