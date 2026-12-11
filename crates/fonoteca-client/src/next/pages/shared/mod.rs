pub mod counts;
pub mod settings;
pub mod sidebar;
pub mod songs;
pub mod tile;

use slint::{ModelRc, VecModel};

/// A model of rows that are set once and never changed.
pub fn model_of<Row: Clone + 'static>(rows: impl Iterator<Item = Row>) -> ModelRc<Row> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}
