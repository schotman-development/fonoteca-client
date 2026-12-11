//! Composers: every composer of the library as round tiles, narrowed by what is typed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Composer;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::ui::{AppWindow, ComposersPage, Route, TileSummary};
use crate::next::view::composers;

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
    filter: RefCell<String>,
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
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.load(ctx);
    }

    fn leave(&self, _ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
    }
}

impl Page {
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

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let shown = composers::build(&self.composers.borrow(), &self.filter.borrow());
        *self.shown_ids.borrow_mut() = shown.tiles.iter().map(|tile| tile.id.clone()).collect();
        self.tiles.set_vec(
            shown
                .tiles
                .iter()
                .map(|tile| self.covers.tile(&tile.name, &tile.detail, &tile.cover))
                .collect::<Vec<_>>(),
        );
        let global = ui.global::<ComposersPage>();
        global.set_composer_count(shown.count.into());
        global.set_filter_text(self.filter.borrow().as_str().into());
    }
}
