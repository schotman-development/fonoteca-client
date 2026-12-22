pub mod counts;
pub mod filters;
pub mod people_sort;
pub mod playlist_targets;
pub mod settings;
pub mod sidebar;
pub mod smart_start;
pub mod songs;
pub mod tile;

use slint::{Model, ModelRc, VecModel};

use crate::next::ui::RowState;

/// How a row shows whether it is picked.
pub fn row_state(is_selected: bool) -> RowState {
    if is_selected {
        RowState::Selected
    } else {
        RowState::Default
    }
}

/// A model of rows that are set once and never changed.
pub fn model_of<Row: Clone + 'static>(rows: impl Iterator<Item = Row>) -> ModelRc<Row> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

/// Shows `rows` in a model the screen keeps. While their number stays, only what changed is set, so
/// a box being typed in is not made again and keeps the keyboard.
pub fn show_rows<Row: Clone + PartialEq + 'static>(model: &VecModel<Row>, rows: Vec<Row>) {
    if rows.len() != model.row_count() {
        model.set_vec(rows);
        return;
    }
    for (at, row) in rows.into_iter().enumerate() {
        if model.row_data(at).as_ref() != Some(&row) {
            model.set_row_data(at, row);
        }
    }
}
