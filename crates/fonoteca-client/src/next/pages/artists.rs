//! Artists: every artist of the library as round tiles, narrowed by what is typed.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use opensubsonic::{AlbumID3, ArtistID3};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::browse::fields::ArtistFacts;
use crate::browse::focus::artist_facts_of;
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::filters::FilterPanel;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::people_sort;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::song_menu;
use crate::next::ui::{AppWindow, ArtistsPage, PickList, Route, TileSummary};
use crate::next::view::artists;
use crate::next::view::people_sort::PeopleSort;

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
    /// What the filters look at of each artist, in the order of `artists`.
    facts: RefCell<Vec<ArtistFacts>>,
    /// The albums the artists' genres and plays are counted from.
    albums: RefCell<Vec<AlbumID3>>,
    filters: Rc<FilterPanel<ArtistFacts>>,
    filter: RefCell<String>,
    sort: Cell<PeopleSort>,
    /// Each artist's plays by id, asked for only to sort by them.
    plays: RefCell<HashMap<String, i64>>,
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
        global.on_artist_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|row| page.shown_ids.borrow().get(row).cloned());
                if let Some(id) = id {
                    song_menu::artist_tile(&ctx, id);
                }
            }
        });
        global.on_sort_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let picked = page.clone();
                people_sort::offer(&ctx, page.sort.get(), true, move |ctx, sort| {
                    picked.sort_by(ctx, sort);
                });
            }
        });
        let buttons = self.page.filters.buttons({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.show(&ctx)
        });
        global.on_filters_clicked(buttons.open);
        global.on_filter_removed(buttons.remove);
        global.on_filters_cleared(buttons.clear);
        global.on_try_again({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.load(&ctx)
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        let saved = ctx.source.preferences();
        self.page.sort.set(PeopleSort::saved(
            saved.artist_sort,
            saved.artist_descending,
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
            Rc::new(move |lend| lend(&items.facts.borrow())),
            move || redraw.show(&redraw_ctx),
        );
    }

    /// Asks for the albums, which what the filters know of the artists is counted from.
    fn load_albums(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.albums().await;
            if page.generation.get() != generation {
                return;
            }
            if let Ok(albums) = answer {
                *page.albums.borrow_mut() = albums.iter().map(|album| album.facts()).collect();
                page.show(&ctx);
            }
        })
        .expect("the event loop is running when a route is entered");
    }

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
            page.load_plays(&ctx);
            match answer {
                Ok(artists) => *page.artists.borrow_mut() = artists,
                Err(_) => page.is_offline.set(true),
            }
            page.show(&ctx);
            page.load_albums(&ctx);
        })
        .expect("the event loop is running when a route is entered");
    }

    fn sort_by(self: &Rc<Self>, ctx: &Ctx, sort: PeopleSort) {
        self.sort.set(sort);
        let mut saved = ctx.source.preferences();
        saved.artist_sort = sort.number();
        saved.artist_descending = sort.is_descending;
        ctx.source.keep_preferences(&saved);
        self.show(ctx);
        self.load_plays(ctx);
    }

    fn load_plays(self: &Rc<Self>, ctx: &Ctx) {
        if !self.sort.get().is_by_plays {
            return;
        }
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.artist_plays().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(plays) => {
                    *page.plays.borrow_mut() = plays;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when plays are asked for");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        *self.facts.borrow_mut() = artist_facts_of(&self.artists.borrow(), &self.albums.borrow());
        let allowed = self.filters.allowed(&self.facts.borrow());
        let shown = artists::build(
            &self.artists.borrow(),
            &self.filter.borrow(),
            self.sort.get(),
            &self.plays.borrow(),
            allowed.as_deref(),
        );
        let editor = self.filters.show(ctx, &self.facts.borrow());
        *self.shown_ids.borrow_mut() = shown.tiles.iter().map(|tile| tile.id.clone()).collect();
        let picks = shown
            .tiles
            .iter()
            .map(|tile| vec![Pick::Artist(tile.id.clone())])
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::Artists, 0, picks);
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
        let global = ui.global::<ArtistsPage>();
        global.set_artist_count(shown.count.into());
        global.set_filter_text(self.filter.borrow().as_str().into());
        global.set_sort_label(self.sort.get().label().into());
        global.set_loading(self.is_loading.get());
        global.set_offline(self.is_offline.get());
        global.set_filters_active(editor.is_active);
        global.set_filters(model_of(
            editor.chips.iter().map(|chip| chip.as_str().into()),
        ));
    }
}
