//! Albums: every album of the library as tiles, with the filter box, sort and filters.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::pages::shared::{model_of, show_rows};
use crate::next::route::Place;
use crate::next::source::Album;
use crate::next::ui::{
    AlbumsPage, AppWindow, FilterPicker, FilterRule, FilterValueState, ListChoice, PickerValue,
    Route, TileSummary,
};
use crate::next::view::albums::{self, Choice, PickerShown, State};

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
    shown_ids: RefCell<Vec<String>>,
    tiles: Rc<VecModel<TileSummary>>,
    covers: Covers,
    /// Kept for as long as the page, so a rule's value being typed is not made again.
    rules: Rc<VecModel<FilterRule>>,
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
        albums.set_rules(ModelRc::from(self.page.rules.clone()));
        self.page.wire_state_changes(ctx, &albums);
        self.page.wire_filters(ctx, &albums);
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
        let ctx = ctx.clone();
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.albums().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(albums) => {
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
        self.page.state.borrow_mut().reset_overlays();
        self.page.refresh(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed = self.page.state.borrow_mut().close_overlay();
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
    fn update(&self, ctx: &Ctx, change: impl FnOnce(&mut State)) {
        change(&mut self.state.borrow_mut());
        self.refresh(ctx);
    }

    fn wire_state_changes(self: &Rc<Self>, ctx: &Ctx, albums: &AlbumsPage<'_>) {
        let plain = |change: fn(&mut State)| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, change)
        };
        let indexed = |change: fn(&mut State, usize)| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index: i32| page.update(&ctx, |state| change(state, row_of(index)))
        };
        albums.on_sort_clicked(plain(State::toggle_sort_menu));
        albums.on_sort_picked(indexed(State::pick_sort));
        albums.on_filters_clicked(plain(State::open_filters));
        albums.on_filters_done(plain(State::close_filters));
        albums.on_filters_cleared(plain(State::clear_filters));
        albums.on_match_clicked(plain(State::toggle_matching));
        albums.on_picker_closed(plain(State::close_picker));
        albums.on_rule_added(plain(State::add_rule));
        albums.on_rule_removed(indexed(State::remove_rule));
        albums.on_rule_field_clicked(indexed(State::open_field_choices));
        albums.on_rule_operator_clicked(indexed(State::flip_operator));
        albums.on_rule_value_clicked(indexed(State::open_value_choices));
        albums.on_field_picked(indexed(State::pick_field));
    }

    fn wire_filters(self: &Rc<Self>, ctx: &Ctx, albums: &AlbumsPage<'_>) {
        albums.on_favorites_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |chosen| page.update(&ctx, |state| state.set_favorites_only(chosen))
        });
        albums.on_rule_value_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule, text| page.update(&ctx, |state| state.type_value(row_of(rule), text.into()))
        });
        albums.on_value_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| {
                let library = page.albums.borrow();
                page.update(&ctx, |state| state.pick_value(&library, row_of(choice)));
            }
        });
        albums.on_filter_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| page.update(&ctx, |state| state.set_filter_text(text.into()))
        });
        albums.on_picker_search_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| page.update(&ctx, |state| state.set_picker_search(text.into()))
        });
    }

    fn refresh(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else {
            return;
        };
        let state = self.state.borrow();
        let view = albums::build(&self.albums.borrow(), &state);
        let page = ui.global::<AlbumsPage>();

        *self.shown_ids.borrow_mut() = view.tiles.iter().map(|tile| tile.id.clone()).collect();
        self.tiles.set_vec(
            view.tiles
                .iter()
                .map(|tile| self.covers.tile(&tile.title, &tile.detail, &tile.cover))
                .collect::<Vec<_>>(),
        );
        page.set_album_count(view.count.into());
        page.set_filter_text(state.filter_text().into());
        page.set_sort_label(view.sort_label.into());
        page.set_sort_open(view.sort_open);
        page.set_sort_choices(list_choices(view.sort_choices));
        page.set_filters_active(view.filters_active);
        page.set_filters_open(view.filters_open);
        page.set_match_label(view.match_label.into());
        page.set_favorites_only(view.favorites_only);
        let rules = view.rules.into_iter().map(|rule| FilterRule {
            field: rule.field.into(),
            operator: rule.operator.into(),
            value: rule.value.into(),
        });
        show_rows(&self.rules, rules.collect());
        page.set_picker(match view.picker {
            PickerShown::Nothing => FilterPicker::None,
            PickerShown::Values => FilterPicker::Values,
            PickerShown::Fields => FilterPicker::Fields,
        });
        page.set_picker_title(view.picker_title.into());
        page.set_picker_placeholder(view.picker_placeholder.into());
        page.set_picker_search(state.picker_search().into());
        page.set_picker_values(model_of(view.picker_values.into_iter().map(|value| {
            PickerValue {
                label: value.label.into(),
                count: value.count.into(),
                state: if value.picked {
                    FilterValueState::Picked
                } else {
                    FilterValueState::Default
                },
            }
        })));
        page.set_field_choices(list_choices(view.field_choices));
    }
}

fn list_choices(choices: Vec<Choice>) -> ModelRc<ListChoice> {
    model_of(choices.into_iter().map(|choice| ListChoice {
        label: choice.label.into(),
        heading: false,
        checked: choice.checked,
    }))
}
