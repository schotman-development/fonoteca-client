//! What a tile says, before its pictures are loaded.

use std::path::PathBuf;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tile {
    /// What a press on the tile opens.
    pub id: String,
    pub title: String,
    pub detail: String,
    pub cover: PathBuf,
    /// The covers of a picture made of several, such as a playlist's.
    pub mosaic: Vec<PathBuf>,
}
