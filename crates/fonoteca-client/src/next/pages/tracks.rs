//! Tracks: every song of the library as a table of the columns the person picked, with the filter,
//! the Columns menu, the menu of one song and its details.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use opensubsonic::Child;

use crate::browse::{after_press, stars_of};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::menu::{Line, Menu as ActionChoices};
use crate::next::pages::shared::filters::FilterPanel;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::playlist_targets::playlist_targets;
use crate::next::pages::shared::smart_start::SmartStart;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::QueuePlace;
use crate::next::route::Place;
use crate::next::song_menu::{self, About};
use crate::next::ui::{
    AppWindow, ColumnAlign, ColumnChoice, Route, RowState, SortDirection, TrackColumn, TrackEntry,
    TracksMenu, TracksPage,
};
use crate::next::view::tracks::{self, Menu, Row, Sorted, State, track_details};
use crate::offline::Item;

const SMART_PLAYLIST_OFFER: &str = "Save as smart playlist";

pub struct Tracks {
    page: Rc<Page>,
}

impl Tracks {
    pub fn new(smart_start: SmartStart) -> Self {
        Self {
            page: Rc::new(Page {
                smart_start,
                ..Page::default()
            }),
        }
    }
}

#[derive(Default)]
struct Page {
    state: RefCell<State>,
    songs: RefCell<Vec<Child>>,
    filters: Rc<FilterPanel<Child>>,
    /// Where the filters go when they are kept as a smart playlist.
    smart_start: SmartStart,
    /// Whether the server keeps smart playlists, which the link to make one needs.
    offers_smart_playlists: Cell<bool>,
    /// The song each row shows, as an index into `songs`.
    order: RefCell<Vec<usize>>,
    /// Where each field of the details leads when it is pressed.
    field_places: RefCell<Vec<Option<Place>>>,
    rows: Rc<VecModel<TrackEntry>>,
    covers: Covers,
    /// The ids of the playlists the open menu offers, in its order.
    targets: RefCell<Vec<String>>,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Tracks {
    fn routes(&self) -> &'static [Route] {
        &[Route::Tracks]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let tracks = ui.global::<TracksPage>();
        tracks.set_tracks(ModelRc::from(self.page.rows.clone()));
        self.page.wire_table(ctx, &tracks);
        self.page.wire_menus(ctx, &tracks);
        self.page.wire_song_menu(ctx, &tracks);
        self.page.wire_filters(ctx, &tracks);
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page
            .state
            .borrow_mut()
            .restore_table(&ctx.source.preferences());
        self.page.filters.restore_saved(ctx);
        self.page
            .offers_smart_playlists
            .set(ctx.source.offers().smart_playlists);
        self.page.wire_editor(ctx);
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.state.borrow_mut().reset_overlays();
        self.page.filters.hide(ctx);
        self.page.refresh(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed =
            self.page.filters.close_overlay() || self.page.state.borrow_mut().close_overlay();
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
            .map(|(column, title, sorted)| {
                let page = self.clone();
                let label = match sorted {
                    Sorted::No => title.to_owned(),
                    Sorted::Ascending => format!("{title} \u{2191}"),
                    Sorted::Descending => format!("{title} \u{2193}"),
                };
                Line::new(label, move |ctx| {
                    page.change_table(ctx, |state| state.sort_by_column(column));
                })
            })
            .collect();
        ctx.menus.show(
            ctx,
            ActionChoices {
                title: "Sort by".into(),
                lines,
                ..ActionChoices::default()
            },
        );
    }

    fn wire_table(self: &Rc<Self>, ctx: &Ctx, tracks: &TracksPage<'_>) {
        tracks.on_resized({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |width| page.update(&ctx, |state| state.set_page_width(width))
        });
        tracks.on_filter_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| page.update(&ctx, |state| state.set_filter_text(text.into()))
        });
        tracks.on_column_sorted({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |heading| {
                page.change_table(&ctx, |state| state.sort_by_heading(row_of(heading)));
            }
        });
        tracks.on_sort_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.offer_sorts(&ctx)
        });
        tracks.on_end_neared({
            let page = self.clone();
            move || {
                let listed = page.order.borrow().len();
                let has_more = page.state.borrow_mut().show_more_rows(listed);
                if has_more {
                    page.append_rows();
                }
            }
        });
        tracks.on_track_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if page.state.borrow().selected().is_empty() {
                    page.play_from(&ctx, row_of(row));
                } else if let Some(id) = page.id_of_row(row_of(row)) {
                    page.update(&ctx, |state| state.toggle_selected(id));
                }
            }
        });
        tracks.on_rated({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row, stars| {
                let song = page.id_of_row(row_of(row)).and_then(|id| page.song(&id));
                if let Some(song) = song {
                    page.set_stars(&ctx, song, stars);
                }
            }
        });
        tracks.on_selection_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open_selection_menu(&ctx)
        });
        tracks.on_selection_cleared({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.update(&ctx, |state| {
                    state.close_overlay();
                })
            }
        });
        tracks.on_play_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.play_from(&ctx, 0)
        });
        tracks.on_play_more_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || song_menu::play_ways(&ctx, "Play", page.listed())
        });
        tracks.on_heart_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(id) = page.id_of_row(row_of(row)) {
                    page.toggle_loved(&ctx, id);
                }
            }
        });
        tracks.on_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(id) = page.id_of_row(row_of(row)) {
                    page.update(&ctx, |state| state.open_song_menu(id));
                }
            }
        });
    }

    fn wire_filters(self: &Rc<Self>, ctx: &Ctx, tracks: &TracksPage<'_>) {
        tracks.on_filters_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.filters.open();
                page.refresh(&ctx);
            }
        });
        tracks.on_filter_removed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |chip| {
                page.filters.remove_chip(row_of(chip));
                page.refresh(&ctx);
            }
        });
        tracks.on_smart_playlist_offered({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || match page.filters.smart_rules() {
                Ok(rules) => {
                    page.smart_start.put(rules);
                    ctx.nav.open(&ctx, Place::of(Route::SmartPlaylist));
                }
                Err(why) => ctx.show_error(&why),
            }
        });
        tracks.on_filters_cleared({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.filters.clear();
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
            Rc::new(move |lend| lend(&items.songs.borrow())),
            move || redraw.refresh(&redraw_ctx),
        );
    }

    fn wire_menus(self: &Rc<Self>, ctx: &Ctx, tracks: &TracksPage<'_>) {
        let plain = |change: fn(&mut State)| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, change)
        };
        tracks.on_columns_clicked(plain(State::open_columns));
        tracks.on_columns_done(plain(State::close_menu));
        tracks.on_menu_dismissed(plain(State::close_menu));
        tracks.on_details_clicked(plain(State::open_details));
        tracks.on_details_closed(plain(State::close_details));
        tracks.on_column_toggled({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice, shown| {
                page.change_table(&ctx, |state| state.show_column(row_of(choice), shown));
            }
        });
        tracks.on_detail_field_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |field| {
                let place = page
                    .field_places
                    .borrow()
                    .get(row_of(field))
                    .cloned()
                    .flatten();
                if let Some(place) = place {
                    ctx.nav.open(&ctx, place);
                }
            }
        });
    }

    fn wire_song_menu(self: &Rc<Self>, ctx: &Ctx, tracks: &TracksPage<'_>) {
        tracks.on_play_from_here_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let row = page.menu_song().and_then(|song| page.row_of_song(&song.id));
                page.update(&ctx, State::close_menu);
                if let Some(row) = row {
                    page.play_from(&ctx, row);
                }
            }
        });
        tracks.on_play_next_clicked(self.adder(ctx, QueuePlace::Next));
        tracks.on_add_to_queue_clicked(self.adder(ctx, QueuePlace::Last));
        tracks.on_love_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.update(&ctx, State::close_menu);
                if let Some(song) = song {
                    page.toggle_loved(&ctx, song.id);
                }
            }
        });
        tracks.on_start_radio_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.update(&ctx, State::close_menu);
                if let Some(song) = song {
                    ctx.player.start_radio(format!("song:{}", song.id));
                }
            }
        });
        tracks.on_rate_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, State::open_rating)
        });
        tracks.on_rating_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |stars| page.rate(&ctx, stars)
        });
        tracks.on_add_to_playlist_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.offer_playlists(&ctx)
        });
        tracks.on_choice_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| page.add_to_playlist(&ctx, row_of(choice))
        });
        tracks.on_download_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.keep(&ctx)
        });
        tracks.on_select_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Some(song) = page.menu_song() {
                    page.update(&ctx, |state| {
                        state.close_menu();
                        state.toggle_selected(song.id);
                    });
                }
            }
        });
        tracks.on_tags_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.update(&ctx, State::close_menu);
                if let Some(song) = song {
                    song_menu::tags(&ctx, vec![song], false);
                }
            }
        });
        tracks.on_go_to_album_clicked(self.goer(ctx, tracks::album_place));
        tracks.on_go_to_artist_clicked(self.goer(ctx, tracks::artist_place));
    }

    /// What pressing "Play next" or "Add to queue" does with the song of the open menu.
    fn adder(self: &Rc<Self>, ctx: &Ctx, place: QueuePlace) -> impl Fn() + 'static {
        let (page, ctx) = (self.clone(), ctx.clone());
        move || {
            let song = page.menu_song();
            page.update(&ctx, State::close_menu);
            if let Some(song) = song {
                ctx.player.add_songs(vec![song], place);
                ctx.show_done("Added to the queue");
            }
        }
    }

    /// What pressing "Go to album" or "Go to artist" does with the song of the open menu.
    fn goer(
        self: &Rc<Self>,
        ctx: &Ctx,
        place_of: fn(&Child) -> Option<Place>,
    ) -> impl Fn() + 'static {
        let (page, ctx) = (self.clone(), ctx.clone());
        move || {
            if let Some(place) = page.menu_song().as_ref().and_then(place_of) {
                ctx.nav.open(&ctx, place);
            }
        }
    }

    fn offer_playlists(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = playlist_targets(&ctx).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(playlists) => {
                    let (ids, names): (Vec<_>, Vec<_>) = playlists
                        .into_iter()
                        .map(|playlist| (playlist.id, SharedString::from(playlist.name)))
                        .unzip();
                    *page.targets.borrow_mut() = ids;
                    if let Some(ui) = ctx.ui() {
                        ui.global::<TracksPage>()
                            .set_choices(model_of(names.into_iter()));
                    }
                    page.update(&ctx, State::open_playlists);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn add_to_playlist(self: &Rc<Self>, ctx: &Ctx, choice: usize) {
        let id = self.targets.borrow().get(choice).cloned();
        let (Some(id), Some(song)) = (id, self.menu_song()) else {
            return;
        };
        self.update(ctx, State::close_menu);
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.add_to_playlist(&id, vec![song]).await {
                Ok(()) => ctx.show_done("Added to the playlist"),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    /// Keeps the song of the open menu on this device.
    fn keep(self: &Rc<Self>, ctx: &Ctx) {
        let Some(song) = self.menu_song() else { return };
        self.update(ctx, State::close_menu);
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.add_download(Item::Song(Box::new(song))).await {
                Ok(()) => ctx.show_done("Kept on this device"),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn song(&self, id: &str) -> Option<Child> {
        self.songs
            .borrow()
            .iter()
            .find(|song| song.id == id)
            .cloned()
    }

    fn open_selection_menu(self: &Rc<Self>, ctx: &Ctx) {
        let songs: Vec<Child> = {
            let state = self.state.borrow();
            let all = self.songs.borrow();
            // In the table's order, which is the order the person sees them in.
            self.order
                .borrow()
                .iter()
                .map(|&at| &all[at])
                .filter(|song| state.selected().contains(&song.id))
                .cloned()
                .collect()
        };
        let page = self.clone();
        song_menu::open(
            ctx,
            About {
                songs,
                offers_play: true,
                changed: Some(Rc::new(move |ctx| page.load(ctx))),
                ..About::default()
            },
        );
    }

    fn id_of_row(&self, row: usize) -> Option<String> {
        let order = self.order.borrow();
        let song = *order.get(row)?;
        Some(self.songs.borrow()[song].id.clone())
    }

    fn row_of_song(&self, id: &str) -> Option<usize> {
        let songs = self.songs.borrow();
        self.order
            .borrow()
            .iter()
            .position(|&song| songs[song].id == id)
    }

    /// The song whose menu is open.
    fn menu_song(&self) -> Option<Child> {
        let (Menu::Song(id) | Menu::Playlists(id)) = self.state.borrow().menu().clone() else {
            return None;
        };
        self.songs
            .borrow()
            .iter()
            .find(|song| song.id == id)
            .cloned()
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        // A list of the last visit stays until the new one comes.
        page.set_loading(&ctx, page.songs.borrow().is_empty());
        slint::spawn_local(async move {
            // A first visit shows each part as it comes.
            let is_first = page.songs.borrow().is_empty();
            let mut all = Vec::new();
            loop {
                let answer = ctx.source.tracks_from(all.len()).await;
                if page.generation.get() != generation {
                    return;
                }
                let part = match answer {
                    Ok(part) => part,
                    Err(error) => {
                        page.set_loading(&ctx, false);
                        return ctx.show_error(&error.to_string());
                    }
                };
                if part.is_empty() {
                    break;
                }
                all.extend(part);
                if is_first {
                    page.songs.borrow_mut().clone_from(&all);
                    page.set_loading(&ctx, false);
                    page.refresh(&ctx);
                }
            }
            page.set_loading(&ctx, false);
            *page.songs.borrow_mut() = all;
            page.refresh(&ctx);
        })
        .expect("the event loop is running when tracks are asked for");
    }

    fn set_loading(&self, ctx: &Ctx, is_loading: bool) {
        if let Some(ui) = ctx.ui() {
            ui.global::<TracksPage>().set_loading(is_loading);
        }
    }

    /// The songs as the rows list them.
    fn listed(&self) -> Vec<Child> {
        let songs = self.songs.borrow();
        self.order
            .borrow()
            .iter()
            .map(|&song| songs[song].clone())
            .collect()
    }

    /// Plays the rows as they are listed, starting with the one at `row`.
    fn play_from(&self, ctx: &Ctx, row: usize) {
        let listed = self.listed();
        if row < listed.len() {
            ctx.player.play_songs(listed, row);
        }
    }

    /// Rates the song of the open menu; the star it already has takes the rating back.
    fn rate(self: &Rc<Self>, ctx: &Ctx, pressed: i32) {
        let song = match self.state.borrow().menu() {
            Menu::Rating(id) => self
                .songs
                .borrow()
                .iter()
                .find(|song| song.id == *id)
                .cloned(),
            _ => None,
        };
        self.update(ctx, State::close_menu);
        if let Some(song) = song {
            self.set_stars(ctx, song, pressed);
        }
    }

    fn set_stars(self: &Rc<Self>, ctx: &Ctx, song: Child, pressed: i32) {
        let stars = after_press(stars_of(song.user_rating), pressed);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_rating(&song.id, stars).await {
                ctx.show_error(&error.to_string());
            }
            page.load(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn toggle_loved(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let loved = self
            .songs
            .borrow()
            .iter()
            .find(|song| song.id == id)
            .map(|song| song.starred.is_none());
        let Some(loved) = loved else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_track_loved(&id, loved).await {
                ctx.show_error(&error.to_string());
            }
            page.load(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn refresh(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else {
            return;
        };
        self.state
            .borrow_mut()
            .set_allowed(self.filters.allowed(&self.songs.borrow()));
        let state = self.state.borrow();
        let view = tracks::build(&self.songs.borrow(), &state);
        let page = ui.global::<TracksPage>();
        let shown = self.filters.show(ctx, &self.songs.borrow());
        page.set_filters(model_of(
            shown.chips.iter().map(|chip| chip.as_str().into()),
        ));
        let can_offer = self.offers_smart_playlists.get() && self.filters.is_narrowing();
        page.set_smart_playlist_offer(if can_offer { SMART_PLAYLIST_OFFER } else { "" }.into());

        self.rows.set_vec(
            view.rows
                .iter()
                .map(|row| self.entry(row))
                .collect::<Vec<_>>(),
        );
        *self.order.borrow_mut() = view.order;
        *self.field_places.borrow_mut() = view
            .details
            .iter()
            .flat_map(|details| details.details.iter().chain(&details.facts))
            .map(|field| field.place.clone())
            .collect();
        page.set_track_count(view.count.into());
        page.set_filter_text(state.filter_text().into());
        page.set_sort_label(view.sort_label.into());
        page.set_columns(model_of(view.headings.iter().map(column)));
        page.set_column_choices(model_of(view.column_choices.iter().map(|choice| {
            ColumnChoice {
                label: choice.label.into(),
                shown: choice.is_shown,
            }
        })));
        page.set_rating_column(view.rating_column.map_or(-1, |column| column as i32));
        let selected = state.selected().len();
        page.set_selected_count(
            if selected == 0 {
                String::new()
            } else {
                format!("{selected} selected")
            }
            .into(),
        );
        page.set_menu(match view.menu {
            Menu::Nothing => TracksMenu::None,
            Menu::Song(_) => TracksMenu::Track,
            Menu::Playlists(_) => TracksMenu::Playlists,
            Menu::Rating(_) => TracksMenu::Rating,
            Menu::Columns => TracksMenu::Columns,
        });
        page.set_menu_track(
            view.menu_row
                .as_ref()
                .map(|row| self.entry(row))
                .unwrap_or_default(),
        );
        page.set_menu_rating(view.menu_rating);
        page.set_details_open(state.details_are_open());
        page.set_details(view.details.as_ref().map(track_details).unwrap_or_default());
    }

    /// Adds the rows after those drawn, which stay as they are: drawing them all anew at each
    /// step would make a long scroll slower and slower.
    fn append_rows(&self) {
        let view = tracks::build(&self.songs.borrow(), &self.state.borrow());
        for row in view.rows.iter().skip(self.rows.row_count()) {
            self.rows.push(self.entry(row));
        }
    }

    fn entry(&self, row: &Row) -> TrackEntry {
        TrackEntry {
            id: row.id.as_str().into(),
            rating: row.rating,
            title: row.title.as_str().into(),
            cover: self.covers.image(Path::new(&row.cover)),
            state: if row.is_selected {
                RowState::Selected
            } else {
                RowState::Default
            },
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
}

fn column(heading: &tracks::Heading) -> TrackColumn {
    TrackColumn {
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
