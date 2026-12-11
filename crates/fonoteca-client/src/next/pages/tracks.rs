//! Tracks: every song of the library as a table of the columns the person picked, with the filter,
//! the Columns menu, the menu of one song and its details.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::QueuePlace;
use crate::next::route::Place;
use crate::next::ui::{
    AppWindow, ColumnAlign, ColumnChoice, DetailStyle, Route, RowState, SortDirection, TrackColumn,
    TrackDetails, TrackEntry, TrackField, TracksMenu, TracksPage,
};
use crate::next::view::tracks::{self, FieldStyle, Menu, Row, Sorted, State};

pub struct Tracks {
    page: Rc<Page>,
}

impl Tracks {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    state: RefCell<State>,
    songs: RefCell<Vec<Child>>,
    /// The song each row shows, as an index into `songs`.
    order: RefCell<Vec<usize>>,
    /// Where each field of the details leads when it is pressed.
    field_places: RefCell<Vec<Option<Place>>>,
    rows: Rc<VecModel<TrackEntry>>,
    covers: Covers,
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
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.load(ctx);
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
            move |heading| page.update(&ctx, |state| state.sort_by_heading(row_of(heading)))
        });
        tracks.on_track_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| page.play_from(&ctx, row_of(row))
        });
        tracks.on_play_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.play_from(&ctx, 0)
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
            move |choice, shown| page.update(&ctx, |state| state.show_column(row_of(choice), shown))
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
        let Menu::Song(id) = self.state.borrow().menu().clone() else {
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
        slint::spawn_local(async move {
            let answer = ctx.source.tracks().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(songs) => {
                    *page.songs.borrow_mut() = songs;
                    page.refresh(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when tracks are asked for");
    }

    /// Plays the rows as they are listed, starting with the one at `row`.
    fn play_from(&self, ctx: &Ctx, row: usize) {
        let songs = self.songs.borrow();
        let listed: Vec<Child> = self
            .order
            .borrow()
            .iter()
            .map(|&song| songs[song].clone())
            .collect();
        if row < listed.len() {
            ctx.player.play_songs(listed, row);
        }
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
        let state = self.state.borrow();
        let view = tracks::build(&self.songs.borrow(), &state);
        let page = ui.global::<TracksPage>();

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
        page.set_menu(match view.menu {
            Menu::Nothing => TracksMenu::None,
            Menu::Song(_) => TracksMenu::Track,
            Menu::Columns => TracksMenu::Columns,
        });
        page.set_menu_track(
            view.menu_row
                .as_ref()
                .map(|row| self.entry(row))
                .unwrap_or_default(),
        );
        page.set_details_open(state.details_are_open());
        page.set_details(view.details.as_ref().map(details).unwrap_or_default());
    }

    fn entry(&self, row: &Row) -> TrackEntry {
        TrackEntry {
            title: row.title.as_str().into(),
            cover: self.covers.image(Path::new(&row.cover)),
            state: RowState::Default,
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

fn details(details: &tracks::Details) -> TrackDetails {
    let field = |field: &tracks::Field| TrackField {
        name: field.name.into(),
        value: field.value.as_str().into(),
        style: match field.style {
            FieldStyle::Detail => DetailStyle::Detail,
            FieldStyle::Link => DetailStyle::Link,
            FieldStyle::Fact => DetailStyle::Fact,
        },
    };
    TrackDetails {
        title: details.title.as_str().into(),
        note: details.note.as_str().into(),
        first_column: model_of(details.details.iter().map(field)),
        second_column: model_of(details.facts.iter().map(field)),
    }
}

fn model_of<Row: Clone + 'static>(rows: impl Iterator<Item = Row>) -> ModelRc<Row> {
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}
