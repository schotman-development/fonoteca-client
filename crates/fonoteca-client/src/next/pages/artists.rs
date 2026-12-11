//! Artists: every artist of the library as round tiles, narrowed by what is typed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::ArtistID3;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::ui::{AppWindow, ArtistsPage, Route, TileSummary};
use crate::next::view::artists;

pub struct Artists {
    page: Rc<Page>,
}

impl Artists {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    artists: RefCell<Vec<ArtistID3>>,
    filter: RefCell<String>,
    is_loading: Cell<bool>,
    is_offline: Cell<bool>,
    shown_ids: RefCell<Vec<String>>,
    tiles: Rc<VecModel<TileSummary>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Artists {
    fn routes(&self) -> &'static [Route] {
        &[Route::Artists]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<ArtistsPage>();
        global.set_artists(ModelRc::from(self.page.tiles.clone()));
        global.on_filter_edited({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |text| {
                *page.filter.borrow_mut() = text.into();
                page.show(&ctx);
            }
        });
        global.on_artist_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown_ids.borrow().get(row).cloned());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Artist, id));
                }
            }
        });
        global.on_try_again({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.load(&ctx)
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
        self.is_loading.set(true);
        self.is_offline.set(false);
        self.show(ctx);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.artists().await;
            if page.generation.get() != generation {
                return;
            }
            page.is_loading.set(false);
            match answer {
                Ok(artists) => *page.artists.borrow_mut() = artists,
                Err(_) => page.is_offline.set(true),
            }
            page.show(&ctx);
        })
        .expect("the event loop is running when a route is entered");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let shown = artists::build(&self.artists.borrow(), &self.filter.borrow());
        *self.shown_ids.borrow_mut() = shown.tiles.iter().map(|tile| tile.id.clone()).collect();
        self.tiles.set_vec(
            shown
                .tiles
                .iter()
                .map(|tile| self.covers.tile(&tile.name, &tile.detail, &tile.cover))
                .collect::<Vec<_>>(),
        );
        let global = ui.global::<ArtistsPage>();
        global.set_artist_count(shown.count.into());
        global.set_filter_text(self.filter.borrow().as_str().into());
        global.set_loading(self.is_loading.get());
        global.set_offline(self.is_offline.get());
    }
}
