//! The songs a page lists in a table: sorting them, playing from one and loving one.

use std::cell::RefCell;
use std::path::Path;

use opensubsonic::Child;
use slint::SharedString;

use crate::next::ctx::Ctx;
use crate::next::pages::shared::tile::Covers;
use crate::next::pages::shared::{model_of, row_state};
use crate::next::selection::Pick;
use crate::next::ui::{ColumnAlign, PickList, SortDirection, TableColumn, TrackLine};
use crate::next::view::songs::{Listed, SongTable};
use crate::next::view::table::{Heading, Sorted};
use crate::next::view::tracks::Row;

#[derive(Default)]
pub struct Songs {
    pub table: RefCell<SongTable>,
    all: RefCell<Vec<Child>>,
    /// The song each row shows, as an index into `all`.
    order: RefCell<Vec<usize>>,
}

impl Songs {
    pub fn set(&self, songs: Vec<Child>) {
        *self.all.borrow_mut() = songs;
    }

    /// The table of the songs that pass `filter`.
    pub fn list(&self, filter: &str) -> Listed {
        let listed = self.table.borrow().list(&self.all.borrow(), filter);
        self.order.borrow_mut().clone_from(&listed.order);
        listed
    }

    /// The songs as the rows list them.
    pub fn listed(&self) -> Vec<Child> {
        let all = self.all.borrow();
        self.order
            .borrow()
            .iter()
            .map(|&at| all[at].clone())
            .collect()
    }

    /// Where the song of a row stands in the songs' own order.
    pub fn index_of(&self, row: usize) -> Option<usize> {
        self.order.borrow().get(row).copied()
    }

    pub fn song_at(&self, row: usize) -> Option<Child> {
        let at = self.index_of(row)?;
        self.all.borrow().get(at).cloned()
    }

    /// Publishes the rows of `listed` as `list`, each standing for its song, and tells which are
    /// picked.
    pub fn marks(&self, ctx: &Ctx, list: PickList, listed: &Listed) -> Vec<bool> {
        let all = self.all.borrow();
        let picks = listed
            .order
            .iter()
            .map(|&at| vec![Pick::song(&all[at])])
            .collect();
        ctx.selection.borrow_mut().marks(list, 0, picks)
    }

    /// Plays the rows as they are listed, starting with the one at `row`.
    pub fn play_from(&self, ctx: &Ctx, row: usize) {
        let listed = self.listed();
        if row < listed.len() {
            ctx.player.play_songs(listed, row);
        }
    }
}

/// Loves a song, or takes the love back, and then calls `reload` to show it.
pub fn toggle_loved(ctx: &Ctx, song: Child, reload: impl FnOnce(&Ctx) + 'static) {
    let ctx = ctx.clone();
    slint::spawn_local(async move {
        let loved = song.starred.is_none();
        if let Err(error) = ctx.source.set_track_loved(&song.id, loved).await {
            ctx.show_error(&error.to_string());
        }
        reload(&ctx);
    })
    .expect("the event loop is running when a button is pressed");
}

pub fn sort_direction(sorted: Sorted) -> SortDirection {
    match sorted {
        Sorted::No => SortDirection::None,
        Sorted::Ascending => SortDirection::Ascending,
        Sorted::Descending => SortDirection::Descending,
    }
}

pub fn column_align(heading: &Heading) -> ColumnAlign {
    if heading.is_numeric {
        ColumnAlign::Right
    } else {
        ColumnAlign::Left
    }
}

pub fn table_column(heading: &Heading) -> TableColumn {
    TableColumn {
        label: heading.label.into(),
        sort: sort_direction(heading.sorted),
        align: column_align(heading),
        width: heading.width,
    }
}

pub fn track_line(row: &Row, covers: &Covers, is_selected: bool) -> TrackLine {
    TrackLine {
        title: row.title.as_str().into(),
        cover: covers.image(Path::new(&row.cover)),
        state: row_state(is_selected),
        striped: row.is_striped,
        loved: row.is_loved,
        cells: model_of(
            row.cells
                .iter()
                .map(|cell| SharedString::from(cell.as_str())),
        ),
        detail: row.detail.as_str().into(),
        length: row.length.as_str().into(),
    }
}
