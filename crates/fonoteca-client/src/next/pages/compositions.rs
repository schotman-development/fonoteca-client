//! Compositions: every composition of the library as a table, narrowed by what is typed and
//! ordered by the column pressed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Composition;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::menu::{Line, Look, Menu};
use crate::next::pages::shared::filters::FilterPanel;
use crate::next::pages::shared::row_state;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::ui::{
    AppWindow, ColumnAlign, CompositionColumn, CompositionEntry, CompositionsPage, PickList, Route,
    SortDirection,
};
use crate::next::view::compositions::{self, Row, State};
use crate::next::view::table::{Heading, Sorted};

pub struct Compositions {
    page: Rc<Page>,
}

impl Compositions {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    state: RefCell<State>,
    pieces: RefCell<Vec<Composition>>,
    filters: Rc<FilterPanel<Composition>>,
    /// The composition each row shows, as an index into `pieces`.
    order: RefCell<Vec<usize>>,
    rows: Rc<VecModel<CompositionEntry>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Compositions {
    fn routes(&self) -> &'static [Route] {
        &[Route::Compositions]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<CompositionsPage>();
        global.set_compositions(ModelRc::from(self.page.rows.clone()));
        global.on_resized({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |width| page.update(&ctx, |state| state.set_page_width(width))
        });
        global.on_filter_edited({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |text| page.update(&ctx, |state| state.set_filter_text(text.into()))
        });
        global.on_column_sorted({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |heading| {
                page.change_table(&ctx, |state| state.sort_by_heading(row_of(heading)));
            }
        });
        global.on_sort_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.offer_sorts(&ctx)
        });
        global.on_columns_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.offer_columns(&ctx)
        });
        global.on_composition_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                if let Some(id) = page.id_of_row(row_of(row)) {
                    ctx.nav.open(&ctx, Place::about(Route::Composition, id));
                }
            }
        });
        global.on_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let Some(id) = page.id_of_row(row_of(row)) else {
                    return;
                };
                let is_loved = page
                    .pieces
                    .borrow()
                    .iter()
                    .any(|piece| piece.id == id && piece.starred.is_some());
                let open = Line::new("Open", move |ctx| {
                    ctx.nav
                        .open(ctx, Place::about(Route::Composition, id.clone()));
                });
                let page = page.clone();
                let love = Line::new(if is_loved { "Unlove" } else { "Love" }, move |ctx| {
                    page.toggle_loved(ctx, row_of(row));
                });
                ctx.menus.show(
                    &ctx,
                    Menu {
                        title: "Composition".into(),
                        lines: vec![open, love],
                        ..Menu::default()
                    },
                );
            }
        });
        let buttons = self.page.filters.buttons({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.refresh(&ctx)
        });
        global.on_filters_clicked(buttons.open);
        global.on_heart_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| page.toggle_loved(&ctx, row_of(row))
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page
            .state
            .borrow_mut()
            .restore_table(&ctx.source.preferences());
        self.page.filters.restore_saved(ctx);
        self.page.wire_editor(ctx);
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.filters.hide(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.refresh(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed = self.page.filters.close_overlay();
        if closed {
            self.page.refresh(ctx);
        }
        closed
    }
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Page {
    /// Hands the filters' editor to this page, which the other list pages hand to themselves.
    fn wire_editor(self: &Rc<Self>, ctx: &Ctx) {
        let (items, redraw) = (self.clone(), self.clone());
        let redraw_ctx = ctx.clone();
        self.filters.wire(
            ctx,
            Rc::new(move |lend| lend(&items.pieces.borrow())),
            move || redraw.refresh(&redraw_ctx),
        );
    }

    fn update(&self, ctx: &Ctx, change: impl FnOnce(&mut State)) {
        change(&mut self.state.borrow_mut());
        self.refresh(ctx);
    }

    /// A change of the columns or the sort, which this device keeps.
    fn change_table(&self, ctx: &Ctx, change: impl FnOnce(&mut State)) {
        self.update(ctx, change);
        let mut saved = ctx.source.preferences();
        self.state.borrow().keep_table(&mut saved);
        ctx.source.keep_preferences(&saved);
    }

    /// The phone has no column headings to sort by.
    fn offer_sorts(self: &Rc<Self>, ctx: &Ctx) {
        let lines = self
            .state
            .borrow()
            .sort_choices()
            .into_iter()
            .map(|(column, label)| {
                let page = self.clone();
                Line::new(label, move |ctx| {
                    page.change_table(ctx, |state| state.sort_by_column(column));
                })
            })
            .collect();
        ctx.menus.show(
            ctx,
            Menu {
                title: "Sort by".into(),
                lines,
                ..Menu::default()
            },
        );
    }

    fn offer_columns(self: &Rc<Self>, ctx: &Ctx) {
        let lines = self
            .state
            .borrow()
            .column_choices()
            .into_iter()
            .map(|(column, title, is_shown)| {
                let page = self.clone();
                Line::new(title, move |ctx| {
                    page.change_table(ctx, |state| state.toggle_column(column));
                    // A ticked line keeps the menu up; this draws the new tick.
                    page.offer_columns(ctx);
                })
                .looking(Look::Tick(is_shown))
            })
            .collect();
        ctx.menus.show(
            ctx,
            Menu {
                title: "Columns".into(),
                lines,
                ..Menu::default()
            },
        );
    }

    fn id_of_row(&self, row: usize) -> Option<String> {
        let piece = *self.order.borrow().get(row)?;
        Some(self.pieces.borrow()[piece].id.clone())
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.compositions(None).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(pieces) => {
                    *page.pieces.borrow_mut() = pieces;
                    page.refresh(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn toggle_loved(self: &Rc<Self>, ctx: &Ctx, row: usize) {
        let Some(id) = self.id_of_row(row) else {
            return;
        };
        let loved = self
            .pieces
            .borrow()
            .iter()
            .find(|piece| piece.id == id)
            .map(|piece| piece.starred.is_none());
        let Some(loved) = loved else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_composition_loved(&id, loved).await {
                ctx.show_error(&error.to_string());
            }
            page.load(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn refresh(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        self.state
            .borrow_mut()
            .set_allowed(self.filters.allowed(&self.pieces.borrow()));
        let state = self.state.borrow();
        let view = compositions::build(&self.pieces.borrow(), &state);
        let editor = self.filters.show(ctx, &self.pieces.borrow());
        let pieces = self.pieces.borrow();
        let picks = view
            .order
            .iter()
            .map(|&piece| vec![Pick::Work(pieces[piece].id.clone())])
            .collect();
        drop(pieces);
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::Compositions, 0, picks);
        self.rows.set_vec(
            view.rows
                .iter()
                .zip(marks)
                .map(|(row, selected)| self.entry(row, selected))
                .collect::<Vec<_>>(),
        );
        *self.order.borrow_mut() = view.order;
        let global = ui.global::<CompositionsPage>();
        global.set_composition_count(view.count.into());
        global.set_filter_text(state.filter_text().into());
        global.set_sort_label(view.sort_label.into());
        global.set_filters_active(editor.is_active);
        global.set_columns(ModelRc::new(VecModel::from(
            view.headings.iter().map(column).collect::<Vec<_>>(),
        )));
    }

    fn entry(&self, row: &Row, is_selected: bool) -> CompositionEntry {
        CompositionEntry {
            title: row.title.as_str().into(),
            cover: self.covers.image(row.cover.as_ref()),
            state: row_state(is_selected),
            striped: row.is_striped,
            loved: row.is_loved,
            cells: ModelRc::new(VecModel::from(
                row.cells
                    .iter()
                    .map(|cell| SharedString::from(cell.as_str()))
                    .collect::<Vec<_>>(),
            )),
            detail: row.detail.as_str().into(),
            note: row.note.as_str().into(),
        }
    }
}

fn column(heading: &Heading) -> CompositionColumn {
    CompositionColumn {
        label: heading.label.into(),
        sort: match heading.sorted {
            Sorted::No => SortDirection::None,
            Sorted::Ascending => SortDirection::Ascending,
            Sorted::Descending => SortDirection::Descending,
        },
        align: if heading.is_numeric {
            ColumnAlign::Right
        } else {
            ColumnAlign::Left
        },
        width: heading.width,
    }
}
