//! Tiles on screen: covers loaded once and the tile a grid draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use slint::{Image, ModelRc};

use crate::next::ctx::Ctx;
use crate::next::pages::shared::model_of;
use crate::next::selection::Pick;
use crate::next::ui::{PickList, TileSummary};
use crate::next::view::tile::Tile;

#[derive(Default)]
pub struct Covers(RefCell<HashMap<PathBuf, Image>>);

impl Covers {
    pub fn tile(&self, title: &str, detail: &str, cover: &Path) -> TileSummary {
        TileSummary {
            title: title.into(),
            detail: detail.into(),
            cover: self.image(cover),
            ..Default::default()
        }
    }

    pub fn summary(&self, tile: &Tile) -> TileSummary {
        TileSummary {
            covers: model_of(tile.mosaic.iter().map(|cover| self.image(cover))),
            ..self.tile(&tile.title, &tile.detail, &tile.cover)
        }
    }

    /// The tiles of a section of `list` as drawn, each standing for `pick` of its id and marked
    /// when picked.
    pub fn picked(
        &self,
        ctx: &Ctx,
        (list, section): (PickList, usize),
        tiles: &[Tile],
        pick: fn(String) -> Pick,
    ) -> ModelRc<TileSummary> {
        let picks = tiles
            .iter()
            .map(|tile| vec![pick(tile.id.clone())])
            .collect();
        let marks = ctx.selection.borrow_mut().marks(list, section, picks);
        model_of(tiles.iter().zip(marks).map(|(tile, selected)| TileSummary {
            selected,
            ..self.summary(tile)
        }))
    }

    /// A picture that is not there yet, as a cover still being fetched, is not kept blank: it is
    /// looked for again the next time.
    pub fn image(&self, path: &Path) -> Image {
        if let Some(image) = self.0.borrow().get(path) {
            return image.clone();
        }
        let Ok(image) = Image::load_from_path(path) else {
            return Image::default();
        };
        self.0
            .borrow_mut()
            .insert(path.to_path_buf(), image.clone());
        image
    }
}
