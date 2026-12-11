//! The composers of the library and the classical works they wrote.

use opensubsonic::{Composer, Composition};

use crate::next::source::Reply;

pub trait ComposerSource {
    /// Every composer, in the server's order, which is by their sort name.
    fn composers(&self) -> Reply<'_, Vec<Composer>>;
    /// Every composition, or only those of `composer`, by name.
    fn compositions<'a>(&'a self, composer: Option<&'a str>) -> Reply<'a, Vec<Composition>>;
    /// One composition with its movements and every recording of it.
    fn composition<'a>(&'a self, id: &'a str) -> Reply<'a, Composition>;
    /// Loves a composition, or takes the love back.
    fn set_composition_loved<'a>(&'a self, id: &'a str, loved: bool) -> Reply<'a, ()>;
}
