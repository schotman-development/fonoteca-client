//! Search: what the library, the playlists, the stations and the radio directory hold for the words
//! typed, as they are typed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::InternetRadioStation;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode};

use crate::browse::TYPING_PAUSE;
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::menu::{Line, Menu};
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::song_menu::{self, About};
use crate::next::source::SourceError;
use crate::next::ui::{
    AppWindow, CompositionResult, PickList, Route, SearchPage, SearchSection, SharedChrome,
    TileSummary, TrackResult,
};
use crate::next::view::radio::{self, ShownStation, Stations};
use crate::next::view::search::{self, Found, Shown};
use crate::radio::Station as Tuned;

pub struct Search {
    page: Rc<Page>,
}

impl Search {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// What the source has answered for the words, kept so a press can find what it was on.
#[derive(Default)]
struct Results {
    found: Found,
    shown: Shown,
    saved: Vec<ShownStation>,
    directory: Vec<ShownStation>,
}

#[derive(Default)]
struct Page {
    query: RefCell<String>,
    results: RefCell<Results>,
    covers: Covers,
    /// Asks the source once typing pauses.
    typing: Timer,
    /// Counts searches and departures, so the answers to an earlier one are dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for Search {
    fn routes(&self) -> &'static [Route] {
        &[Route::Search]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<SearchPage>();
        global.on_query_edited({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |typed| page.search(&ctx, typed.as_str())
        });
        global.on_tile_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section, index| page.press_tile(&ctx, section, row_of(index))
        });
        global.on_tile_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section, index| {
                let is_albums = section == SearchSection::Albums;
                let id = {
                    let shown = &page.results.borrow().shown;
                    let tiles = if is_albums {
                        &shown.albums
                    } else {
                        &shown.artists
                    };
                    tiles.get(row_of(index)).map(|tile| tile.id.clone())
                };
                match id {
                    Some(id) if is_albums => song_menu::album_tile(&ctx, id),
                    Some(id) => song_menu::artist_tile(&ctx, id),
                    None => {}
                }
            }
        });
        global.on_track_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| page.play_from(&ctx, row_of(index))
        });
        global.on_track_loved_toggled({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| page.toggle_track_loved(&ctx, row_of(index))
        });
        global.on_track_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let song = page
                    .results
                    .borrow()
                    .found
                    .server
                    .as_ref()
                    .and_then(|server| server.song.get(row_of(index)).cloned());
                if let Some(song) = song {
                    song_menu::open(
                        &ctx,
                        About {
                            songs: vec![song],
                            ..About::default()
                        },
                    );
                }
            }
        });
        global.on_composition_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let work = page
                    .results
                    .borrow()
                    .shown
                    .compositions
                    .get(row_of(index))
                    .map(|work| (work.id.clone(), work.is_loved));
                let Some((id, is_loved)) = work else { return };
                let page = page.clone();
                let open = Line::new("Open", move |ctx| {
                    ctx.nav
                        .open(ctx, Place::about(Route::Composition, id.clone()));
                });
                let love = Line::new(if is_loved { "Unlove" } else { "Love" }, move |ctx| {
                    page.toggle_composition_loved(ctx, row_of(index));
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
        global.on_composition_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let id = page
                    .results
                    .borrow()
                    .shown
                    .compositions
                    .get(row_of(index))
                    .map(|work| work.id.clone());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Composition, id));
                }
            }
        });
        global.on_composition_loved_toggled({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| page.toggle_composition_loved(&ctx, row_of(index))
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        let Some(ui) = ctx.ui() else { return };
        let typed = ui.global::<SharedChrome>().get_query();
        self.page.search(ctx, typed.as_str());
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn leave(&self, _ctx: &Ctx, _route: Route) {
        self.page.typing.stop();
        self.page.generation.set(self.page.generation.get() + 1);
    }
}

impl Page {
    fn search(self: &Rc<Self>, ctx: &Ctx, typed: &str) {
        let query = typed.trim().to_owned();
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        // What was found for other words stays until the answers for these come.
        let is_asking = !query.is_empty();
        *self.query.borrow_mut() = query.clone();
        self.set_loading(ctx, is_asking);
        if !is_asking {
            self.typing.stop();
            *self.results.borrow_mut() = Results::default();
            self.show(ctx);
            return;
        }
        let (page, ctx) = (self.clone(), ctx.clone());
        self.typing
            .start(TimerMode::SingleShot, TYPING_PAUSE, move || {
                page.ask(&ctx, query.clone(), generation);
            });
    }

    fn ask(self: &Rc<Self>, ctx: &Ctx, query: String, generation: u64) {
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let library = fetch_library(&ctx, &query).await;
            if page.generation.get() != generation {
                return;
            }
            let saved = match library {
                Ok((found, saved)) => {
                    page.keep_library(found, &saved, &query);
                    page.show(&ctx);
                    saved
                }
                Err(error) => {
                    page.set_loading(&ctx, false);
                    return ctx.show_error(&error.to_string());
                }
            };
            // The directory answers slowest, so the library's answers are shown before it.
            let directory = fetch_directory(&ctx, &query, saved).await;
            if page.generation.get() != generation {
                return;
            }
            page.set_loading(&ctx, false);
            match directory {
                Ok(directory) => {
                    page.results.borrow_mut().directory = directory;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when words are typed");
    }

    fn set_loading(&self, ctx: &Ctx, is_loading: bool) {
        if let Some(ui) = ctx.ui() {
            ui.global::<SearchPage>().set_loading(is_loading);
        }
    }

    fn keep_library(&self, found: Found, saved: &[InternetRadioStation], query: &str) {
        let own = radio::own_stations(saved);
        let places = search::named(&own, query, |station| station.name.clone());
        let mut results = self.results.borrow_mut();
        results.found = found;
        results.saved = places.into_iter().map(|at| own[at].clone()).collect();
        results.directory.clear();
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<SearchPage>();
        let mut results = self.results.borrow_mut();
        results.shown = search::build(&results.found, &self.query.borrow());
        let shown = &results.shown;
        let covers = &self.covers;
        let tiles = |section, tiles, pick| {
            covers.picked(ctx, (PickList::SearchTiles, section), tiles, pick)
        };
        page.set_artists(tiles(0, &shown.artists, Pick::Artist));
        page.set_albums(tiles(1, &shown.albums, Pick::Album));
        page.set_composers(tiles(2, &shown.composers, Pick::Composer));
        page.set_playlist_results(tiles(3, &shown.playlists, Pick::Playlist));
        let songs = results
            .found
            .server
            .as_ref()
            .map_or(&[][..], |server| &server.song[..]);
        let picks = songs
            .iter()
            .take(shown.tracks.len())
            .map(|song| vec![Pick::song(song)])
            .collect();
        let works = shown
            .compositions
            .iter()
            .map(|work| vec![Pick::Work(work.id.clone())])
            .collect();
        let (track_marks, work_marks) = {
            let mut selection = ctx.selection.borrow_mut();
            (
                selection.marks(PickList::SearchTracks, 0, picks),
                selection.marks(PickList::SearchCompositions, 0, works),
            )
        };
        // A track the server's answer no longer holds is drawn, but not marked.
        let track_marks = track_marks.into_iter().chain(std::iter::repeat(false));
        page.set_tracks(model_of(shown.tracks.iter().zip(track_marks).map(
            |(track, selected)| TrackResult {
                selected,
                title: track.title.as_str().into(),
                artists: track.artists.as_str().into(),
                length: track.length.as_str().into(),
                cover: self.covers.image(track.cover.as_ref()),
                loved: track.is_loved,
            },
        )));
        page.set_compositions(model_of(shown.compositions.iter().zip(work_marks).map(
            |(work, selected)| CompositionResult {
                selected,
                title: work.title.as_str().into(),
                detail: work.detail.as_str().into(),
                cover: self.covers.image(work.cover.as_ref()),
                loved: work.is_loved,
            },
        )));
        page.set_saved_stations(self.station_tiles(&results.saved));
        page.set_radio_directory(self.station_tiles(&results.directory));
    }

    fn station_tiles(&self, stations: &[ShownStation]) -> ModelRc<TileSummary> {
        model_of(stations.iter().map(|station| {
            self.covers
                .tile(&station.name, &station.detail, station.cover.as_ref())
        }))
    }

    fn press_tile(&self, ctx: &Ctx, section: SearchSection, index: usize) {
        let results = self.results.borrow();
        let (tiles, route) = match section {
            SearchSection::Artists => (&results.shown.artists, Route::Artist),
            SearchSection::Albums => (&results.shown.albums, Route::Album),
            SearchSection::Composers => (&results.shown.composers, Route::Composer),
            SearchSection::Playlists => (&results.shown.playlists, Route::Playlist),
            SearchSection::SavedStations => return play(ctx, results.saved.get(index)),
            SearchSection::RadioDirectory => return play(ctx, results.directory.get(index)),
        };
        let id = tiles.get(index).map(|tile| tile.id.clone());
        drop(results);
        if let Some(id) = id {
            ctx.nav.open(ctx, Place::about(route, id));
        }
    }

    fn play_from(&self, ctx: &Ctx, index: usize) {
        let songs = self
            .results
            .borrow()
            .found
            .server
            .as_ref()
            .map(|server| server.song.clone())
            .unwrap_or_default();
        if index < songs.len() {
            ctx.player.play_songs(songs, index);
        }
    }

    fn toggle_track_loved(self: &Rc<Self>, ctx: &Ctx, index: usize) {
        let song = self
            .results
            .borrow()
            .found
            .server
            .as_ref()
            .and_then(|server| server.song.get(index))
            .map(|song| (song.id.clone(), song.starred.is_none()));
        let Some((id, is_loved)) = song else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_track_loved(&id, is_loved).await {
                return ctx.show_error(&error.to_string());
            }
            if let Some(server) = &mut page.results.borrow_mut().found.server
                && let Some(song) = server.song.iter_mut().find(|song| song.id == id)
            {
                // Only whether there is a date is read before the next search brings the real one.
                song.starred = is_loved.then(String::new);
            }
            page.show(&ctx);
        })
        .expect("the event loop is running when a heart is pressed");
    }

    fn toggle_composition_loved(self: &Rc<Self>, ctx: &Ctx, index: usize) {
        let work = self
            .results
            .borrow()
            .shown
            .compositions
            .get(index)
            .map(|work| (work.id.clone(), !work.is_loved));
        let Some((id, is_loved)) = work else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_composition_loved(&id, is_loved).await {
                return ctx.show_error(&error.to_string());
            }
            if let Some(piece) = page
                .results
                .borrow_mut()
                .found
                .compositions
                .iter_mut()
                .find(|piece| piece.id == id)
            {
                piece.starred = is_loved.then(String::new);
            }
            page.show(&ctx);
        })
        .expect("the event loop is running when a heart is pressed");
    }
}

fn play(ctx: &Ctx, station: Option<&ShownStation>) {
    if let Some(station) = station {
        ctx.player.play_station(&Tuned {
            name: station.name.clone(),
            stream: station.stream.clone(),
        });
    }
}

async fn fetch_library(
    ctx: &Ctx,
    query: &str,
) -> Result<(Found, Vec<InternetRadioStation>), SourceError> {
    let found = Found {
        server: Some(ctx.source.search(query).await?),
        composers: ctx.source.composers().await?,
        compositions: ctx.source.compositions(None).await?,
        playlists: ctx.source.playlist_summaries().await?,
    };
    Ok((found, ctx.source.saved_stations().await?))
}

async fn fetch_directory(
    ctx: &Ctx,
    query: &str,
    saved: Vec<InternetRadioStation>,
) -> Result<Vec<ShownStation>, SourceError> {
    let countries = ctx.source.directory_countries().await?;
    let stations = Stations {
        saved,
        countries: countries
            .into_iter()
            .map(|country| (country.iso_3166_1, country.name))
            .collect(),
        ..Stations::default()
    };
    let found = ctx.source.stations_named(query).await?;
    Ok(radio::page_stations(&stations, &found))
}
