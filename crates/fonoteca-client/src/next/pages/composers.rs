//! Composers: every composer of the library as round tiles, narrowed by what is typed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Composer;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::menu::{Line, Menu};
use crate::next::pages::shared::filters::FilterPanel;
use crate::next::pages::shared::people_sort;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::ui::{AppWindow, ComposersPage, PickList, Route, TileSummary};
use crate::next::view::composers;
use crate::next::view::people_sort::PeopleSort;

pub struct Composers {
    page: Rc<Page>,
}

impl Composers {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    composers: RefCell<Vec<Composer>>,
    filters: Rc<FilterPanel<Composer>>,
    filter: RefCell<String>,
    sort: Cell<PeopleSort>,
    shown_ids: RefCell<Vec<String>>,
    tiles: Rc<VecModel<TileSummary>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Composers {
    fn routes(&self) -> &'static [Route] {
        &[Route::Composers]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<ComposersPage>();
        global.set_composers(ModelRc::from(self.page.tiles.clone()));
        global.on_filter_edited({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |text| {
                *page.filter.borrow_mut() = text.into();
                page.show(&ctx);
            }
        });
        global.on_sort_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let counts_plays = page
                    .composers
                    .borrow()
                    .iter()
                    .any(|composer| composer.play_count.is_some());
                let picked = page.clone();
                people_sort::offer(&ctx, page.sort.get(), counts_plays, move |ctx, sort| {
                    picked.sort_by(ctx, sort);
                });
            }
        });
        let buttons = self.page.filters.buttons({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.show(&ctx)
        });
        global.on_filters_clicked(buttons.open);
        global.on_composer_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown_ids.borrow().get(row).cloned());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Composer, id));
                }
            }
        });
        global.on_composer_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown_ids.borrow().get(row).cloned());
                let Some(id) = id else { return };
                let open = Line::new("Open", move |ctx| {
                    ctx.nav.open(ctx, Place::about(Route::Composer, id.clone()));
                });
                ctx.menus.show(
                    &ctx,
                    Menu {
                        title: "Composer".into(),
                        lines: vec![open],
                        ..Menu::default()
                    },
                );
            }
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        let saved = ctx.source.preferences();
        self.page.sort.set(PeopleSort::saved(
            saved.composer_sort,
            saved.composer_descending,
        ));
        self.page.filters.restore_saved(ctx);
        self.page.wire_editor(ctx);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.filters.hide(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed = self.page.filters.close_overlay();
        if closed {
            self.page.show(ctx);
        }
        closed
    }
}

impl Page {
    /// Hands the filters' editor to this page, which the other list pages hand to themselves.
    fn wire_editor(self: &Rc<Self>, ctx: &Ctx) {
        let (items, redraw) = (self.clone(), self.clone());
        let redraw_ctx = ctx.clone();
        self.filters.wire(
            ctx,
            Rc::new(move |lend| lend(&items.composers.borrow())),
            move || redraw.show(&redraw_ctx),
        );
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.composers().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(composers) => {
                    *page.composers.borrow_mut() = composers;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn sort_by(&self, ctx: &Ctx, sort: PeopleSort) {
        self.sort.set(sort);
        let mut saved = ctx.source.preferences();
        saved.composer_sort = sort.number();
        saved.composer_descending = sort.is_descending;
        ctx.source.keep_preferences(&saved);
        self.show(ctx);
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let allowed = self.filters.allowed(&self.composers.borrow());
        let shown = composers::build(
            &self.composers.borrow(),
            &self.filter.borrow(),
            self.sort.get(),
            allowed.as_deref(),
        );
        let editor = self.filters.show(ctx, &self.composers.borrow());
        *self.shown_ids.borrow_mut() = shown.tiles.iter().map(|tile| tile.id.clone()).collect();
        let picks = shown
            .tiles
            .iter()
            .map(|tile| vec![Pick::Composer(tile.id.clone())])
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::Composers, 0, picks);
        self.tiles.set_vec(
            shown
                .tiles
                .iter()
                .zip(marks)
                .map(|(tile, selected)| TileSummary {
                    selected,
                    ..self.covers.tile(&tile.name, &tile.detail, &tile.cover)
                })
                .collect::<Vec<_>>(),
        );
        let global = ui.global::<ComposersPage>();
        global.set_composer_count(shown.count.into());
        global.set_filter_text(self.filter.borrow().as_str().into());
        global.set_sort_label(self.sort.get().label().into());
        global.set_filters_active(editor.is_active);
    }
}
