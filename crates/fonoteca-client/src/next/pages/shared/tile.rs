//! Tiles on screen: covers loaded once and the tile a grid draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use slint::Image;

use crate::next::pages::shared::model_of;
use crate::next::ui::TileSummary;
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

    pub fn image(&self, path: &Path) -> Image {
        self.0
            .borrow_mut()
            .entry(path.to_path_buf())
            .or_insert_with(|| Image::load_from_path(path).unwrap_or_default())
            .clone()
    }
}
