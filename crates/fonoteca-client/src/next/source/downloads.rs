//! What is kept on this device, and letting go of it.

use crate::next::source::Reply;
use crate::offline::Item;

pub trait DownloadsSource {
    /// What was asked to be kept, in the order it was asked for.
    fn downloads(&self) -> Reply<'_, Vec<Item>>;
    /// Keeps `item` on this device.
    fn add_download(&self, item: Item) -> Reply<'_, ()>;
    /// Lets go of the item whose `Item::link` is `link`.
    fn remove_download<'a>(&'a self, link: &'a str) -> Reply<'a, ()>;
    /// Loves a song kept on its own, or takes the love back.
    fn set_loved<'a>(&'a self, song: &'a str, loved: bool) -> Reply<'a, ()>;
}
