//! Albums: every album of the library as tiles, with the filter box, sort and filters.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::AlbumID3;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::filters::FilterPanel;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::QueuePlace;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::source::Album;
use crate::next::ui::{AlbumsPage, AppWindow, ListChoice, PickList, Route, TileSummary};
use crate::next::view::albums::{self, Choice, Sort, State};

pub struct Albums {
    page: Rc<Page>,
}

impl Albums {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    state: RefCell<State>,
    albums: RefCell<Vec<Album>>,
    /// What the filters look at of each album, in the order of `albums`.
    facts: RefCell<Vec<AlbumID3>>,
    filters: Rc<FilterPanel<AlbumID3>>,
    shown_ids: RefCell<Vec<String>>,
    /// The id of the album whose tile menu is open.
    menu_album: RefCell<Option<String>>,
    tiles: Rc<VecModel<TileSummary>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Albums {
    fn routes(&self) -> &'static [Route] {
        &[Route::Albums]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let albums = ui.global::<AlbumsPage>();
        albums.set_albums(ModelRc::from(self.page.tiles.clone()));
        self.page.wire_state_changes(ctx, &albums);
        self.page.wire_filter_box(ctx, &albums);
        self.page.wire_editor(ctx);
        self.page.wire_tile_menu(ctx, &albums);
        albums.on_album_clicked({
            let page = self.page.clone();
            let ctx = ctx.clone();
            move |row| {
                let id = page.shown_ids.borrow().get(row_of(row)).cloned();
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Album, id));
                }
            }
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let page = self.page.clone();
        page.state
            .borrow_mut()
            .set_sort(Sort::from_saved(ctx.source.preferences().album_sort));
        page.filters.restore_saved(ctx);
        page.wire_editor(ctx);
        let ctx = ctx.clone();
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.albums().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(albums) => {
                    *page.facts.borrow_mut() = albums.iter().map(Album::facts).collect();
                    *page.albums.borrow_mut() = albums;
                    page.refresh(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.state.borrow_mut().close_overlay();
        self.page.filters.hide(ctx);
        self.page.close_tile_menu(ctx);
        self.page.refresh(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.refresh(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        if self.page.close_tile_menu(ctx) {
            return true;
        }
        let closed =
            self.page.filters.close_overlay() || self.page.state.borrow_mut().close_overlay();
        if closed {
            self.page.refresh(ctx);
        }
        closed
    }
}

/// Does what the tile menu's line at `entry` says with the album `id`: play it now, next or
/// last, or start a radio from it.
fn send_album(ctx: &Ctx, id: String, entry: i32) {
    let place = match entry {
        0 => None,
        1 => Some(QueuePlace::Next),
        2 => Some(QueuePlace::Last),
        _ => return ctx.player.start_radio(format!("album:{id}")),
    };
    let ctx = ctx.clone();
    slint::spawn_local(async move {
        match ctx.source.album(&id).await {
            Ok(album) => match place {
                None => ctx.player.play_songs(album.song, 0),
                Some(place) => {
                    ctx.player.add_songs(album.song, place);
                    ctx.show_done("Added to the queue");
                }
            },
            Err(error) => ctx.show_error(&error.to_string()),
        }
    })
    .expect("the event loop is running when a menu line is pressed");
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Page {
    fn update(&self, ctx: &Ctx, change: impl FnOnce(&mut State)) {
        change(&mut self.state.borrow_mut());
        self.refresh(ctx);
    }

    fn wire_state_changes(self: &Rc<Self>, ctx: &Ctx, albums: &AlbumsPage<'_>) {
        albums.on_sort_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, State::toggle_sort_menu)
        });
        albums.on_sort_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| {
                page.update(&ctx, |state| state.pick_sort(row_of(choice)));
                page.keep_sort(&ctx);
            }
        });
        albums.on_filters_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.filters.open();
                page.refresh(&ctx);
            }
        });
    }

    /// Hands the filters' editor to this page, which the other list pages hand to themselves.
    fn wire_editor(self: &Rc<Self>, ctx: &Ctx) {
        let (items, redraw) = (self.clone(), self.clone());
        let redraw_ctx = ctx.clone();
        self.filters.wire(
            ctx,
            Rc::new(move |lend| lend(&items.facts.borrow())),
            move || redraw.refresh(&redraw_ctx),
        );
    }

    fn keep_sort(&self, ctx: &Ctx) {
        let (number, is_descending) = self.state.borrow().sort().saved();
        let mut saved = ctx.source.preferences();
        saved.album_sort = number;
        saved.album_descending = is_descending;
        ctx.source.keep_preferences(&saved);
    }

    fn wire_tile_menu(self: &Rc<Self>, ctx: &Ctx, albums: &AlbumsPage<'_>) {
        albums.on_tile_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row, at_x, at_y| {
                let row = row_of(row);
                let Some(id) = page.shown_ids.borrow().get(row).cloned() else {
                    return;
                };
                let Some(ui) = ctx.ui() else { return };
                let global = ui.global::<AlbumsPage>();
                let title = page.tiles.row_data(row).map(|tile| tile.title);
                global.set_tile_menu_title(title.unwrap_or_default());
                global.set_tile_menu_x(at_x);
                global.set_tile_menu_y(at_y);
                global.set_tile_menu_open(true);
                *page.menu_album.borrow_mut() = Some(id);
            }
        });
        albums.on_tile_menu_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |entry| {
                let id = page.menu_album.borrow().clone();
                page.close_tile_menu(&ctx);
                if let Some(id) = id {
                    send_album(&ctx, id, entry);
                }
            }
        });
        albums.on_tile_menu_dismissed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.close_tile_menu(&ctx);
            }
        });
    }

    /// True when a menu was open.
    fn close_tile_menu(&self, ctx: &Ctx) -> bool {
        let was_open = self.menu_album.borrow_mut().take().is_some();
        if let Some(ui) = ctx.ui() {
            ui.global::<AlbumsPage>().set_tile_menu_open(false);
        }
        was_open
    }

    fn wire_filter_box(self: &Rc<Self>, ctx: &Ctx, albums: &AlbumsPage<'_>) {
        albums.on_filter_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| page.update(&ctx, |state| state.set_filter_text(text.into()))
        });
    }

    fn refresh(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else {
            return;
        };
        let state = self.state.borrow();
        let allowed = self.filters.allowed(&self.facts.borrow());
        let view = albums::build(&self.albums.borrow(), &state, allowed.as_deref());
        let page = ui.global::<AlbumsPage>();

        *self.shown_ids.borrow_mut() = view.tiles.iter().map(|tile| tile.id.clone()).collect();
        let picks = view
            .tiles
            .iter()
            .map(|tile| vec![Pick::Album(tile.id.clone())])
            .collect();
        let marks = ctx.selection.borrow_mut().marks(PickList::Albums, 0, picks);
        self.tiles.set_vec(
            view.tiles
                .iter()
                .zip(marks)
                .map(|(tile, selected)| TileSummary {
                    selected,
                    ..self.covers.tile(&tile.title, &tile.detail, &tile.cover)
                })
                .collect::<Vec<_>>(),
        );
        page.set_album_count(view.count.into());
        page.set_filter_text(state.filter_text().into());
        page.set_sort_label(view.sort_label.into());
        page.set_sort_open(view.sort_open);
        page.set_sort_choices(list_choices(view.sort_choices));
        page.set_filters_active(self.filters.is_narrowing());
        self.filters.show(ctx, &self.facts.borrow());
    }
}

fn list_choices(choices: Vec<Choice>) -> ModelRc<ListChoice> {
    model_of(choices.into_iter().map(|choice| ListChoice {
        label: choice.label.into(),
        heading: false,
        checked: choice.checked,
    }))
}
