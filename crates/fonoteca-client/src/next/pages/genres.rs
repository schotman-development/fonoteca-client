//! Genres: every genre as a wide picture, and one genre's albums, artists, stations and subgenres.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, SharedString};

use crate::browse::{directory_tag, start_of};
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::{Place, title};
use crate::next::selection::Pick;
use crate::next::song_menu;
use crate::next::source::SourceError;
use crate::next::source::genres::GenreEntry;
use crate::next::ui::{
    AppWindow, GenreSummary, GenresPage, PickList, Route, SharedChrome, TileSummary,
};
use crate::next::view::genres::{self, GenrePage};
use crate::next::view::home::album_tiles;
use crate::next::view::tile::Tile;
use crate::radio::Station;

pub struct Genres {
    page: Rc<Page>,
}

impl Genres {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    shown: RefCell<Shown>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

/// What a press on the page shown leads to.
#[derive(Default)]
struct Shown {
    top: Vec<Tile>,
    parents: Vec<String>,
    albums: Vec<Tile>,
    artists: Vec<Tile>,
    stations: Vec<Station>,
    subgenres: Vec<Tile>,
    /// The genre shown, and its description in full.
    name: String,
    description: String,
}

struct Genre {
    page: GenrePage,
    albums: Vec<Tile>,
    artists: Vec<Tile>,
    stations: Vec<Station>,
}

impl Feature for Genres {
    fn routes(&self) -> &'static [Route] {
        &[Route::Genres, Route::Genre]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<GenresPage>();
        let opens = |route: Route, id_of: fn(&Shown, usize) -> Option<String>| {
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index: i32| {
                let id = usize::try_from(index)
                    .ok()
                    .and_then(|index| id_of(&page.shown.borrow(), index));
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(route, id));
                }
            }
        };
        global.on_genre_clicked(opens(Route::Genre, |shown, at| {
            shown.top.get(at).map(|tile| tile.id.clone())
        }));
        global.on_subgenre_clicked(opens(Route::Genre, |shown, at| {
            shown.subgenres.get(at).map(|tile| tile.id.clone())
        }));
        global.on_parent_clicked(opens(Route::Genre, |shown, at| {
            shown.parents.get(at).cloned()
        }));
        global.on_album_clicked(opens(Route::Album, |shown, at| {
            shown.albums.get(at).map(|tile| tile.id.clone())
        }));
        global.on_artist_clicked(opens(Route::Artist, |shown, at| {
            shown.artists.get(at).map(|tile| tile.id.clone())
        }));
        global.on_album_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|at| Some(page.shown.borrow().albums.get(at)?.id.clone()));
                if let Some(id) = id {
                    song_menu::album_tile(&ctx, id);
                }
            }
        });
        global.on_artist_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = usize::try_from(row)
                    .ok()
                    .and_then(|at| Some(page.shown.borrow().artists.get(at)?.id.clone()));
                if let Some(id) = id {
                    song_menu::artist_tile(&ctx, id);
                }
            }
        });
        global.on_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                if let Some(ui) = ctx.ui() {
                    let global = ui.global::<GenresPage>();
                    global.set_description(page.shown.borrow().description.as_str().into());
                    global.set_has_more(false);
                }
            }
        });
        global.on_albums_see_all_clicked({
            let ctx = ctx.clone();
            move || {
                if let Some(ui) = ctx.ui() {
                    let global = ui.global::<GenresPage>();
                    global.set_all_albums(!global.get_all_albums());
                }
            }
        });
        global.on_artists_see_all_clicked({
            let ctx = ctx.clone();
            move || {
                if let Some(ui) = ctx.ui() {
                    let global = ui.global::<GenresPage>();
                    global.set_all_artists(!global.get_all_artists());
                }
            }
        });
        global.on_stations_see_all_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                // The radio's page of a genre lists more of them, as in the old app.
                let tag = directory_tag(&page.shown.borrow().name);
                ctx.nav.open(&ctx, Place::about(Route::RadioGenre, tag));
            }
        });
        global.on_station_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let station = usize::try_from(index)
                    .ok()
                    .and_then(|index| page.shown.borrow().stations.get(index).cloned());
                if let Some(station) = station {
                    song_menu::station_tile(&ctx, station, true);
                }
            }
        });
        global.on_station_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let station = usize::try_from(index)
                    .ok()
                    .and_then(|index| page.shown.borrow().stations.get(index).cloned());
                if let Some(station) = station {
                    ctx.player.play_station(&station);
                }
            }
        });
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        match (place.route, &place.subject) {
            (Route::Genre, Some(genre)) => self.page.load_genre(ctx, genre.clone()),
            _ => self.page.load_top(ctx),
        }
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show_tiles(ctx);
    }

    fn leave(&self, _ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
    }
}

impl Page {
    fn next_generation(&self) -> u64 {
        self.generation.set(self.generation.get() + 1);
        self.generation.get()
    }

    fn load_top(self: &Rc<Self>, ctx: &Ctx) {
        let generation = self.next_generation();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.genres().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(entries) => page.show_top(&ctx, &entries),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn load_genre(self: &Rc<Self>, ctx: &Ctx, name: String) {
        let generation = self.next_generation();
        if let Some(ui) = ctx.ui() {
            let crumbs: [SharedString; 2] = [title(Route::Genres).into(), name.as_str().into()];
            ui.global::<SharedChrome>()
                .set_crumbs(model_of(crumbs.into_iter()));
        }
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = fetch_genre(&ctx, &name).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(Some(genre)) => page.show_genre(&ctx, &name, genre),
                Ok(None) => ctx.show_error(&format!("There is no genre {name}.")),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn show_top(&self, ctx: &Ctx, entries: &[GenreEntry]) {
        let Some(ui) = ctx.ui() else { return };
        let top = genres::top(entries);
        ui.global::<GenresPage>()
            .set_genres(model_of(top.iter().map(|tile| self.summary(tile))));
        self.shown.borrow_mut().top = top;
    }

    fn show_genre(&self, ctx: &Ctx, name: &str, genre: Genre) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<GenresPage>();
        let Genre {
            page,
            albums,
            artists,
            stations,
        } = genre;
        // A look again at the same genre keeps what was opened up.
        let is_same = self.shown.borrow().name == name;
        if !is_same {
            global.set_all_albums(false);
            global.set_all_artists(false);
        }
        let short = start_of(&page.description);
        let is_cut = short != page.description && !(is_same && !global.get_has_more());
        global.set_title(name.into());
        global.set_cover(
            albums
                .first()
                .map(|tile| self.covers.image(&tile.cover))
                .unwrap_or_default(),
        );
        global.set_parents(model_of(
            page.parents.iter().map(|p| SharedString::from(p.as_str())),
        ));
        global.set_totals(page.totals.into());
        global.set_has_more(is_cut);
        global.set_description(if is_cut {
            short.into()
        } else {
            page.description.as_str().into()
        });
        global.set_source_url(page.source_url.into());
        global.set_source_name(page.source.into());
        global.set_stations(model_of(stations.iter().map(|station| TileSummary {
            title: station.name.as_str().into(),
            ..Default::default()
        })));
        global.set_subgenres(model_of(
            page.subgenres.iter().map(|tile| self.summary(tile)),
        ));
        *self.shown.borrow_mut() = Shown {
            top: Vec::new(),
            parents: page.parents,
            albums,
            artists,
            stations,
            subgenres: page.subgenres,
            name: name.into(),
            description: page.description,
        };
        self.show_tiles(ctx);
    }

    fn show_tiles(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<GenresPage>();
        let shown = self.shown.borrow();
        let covers = &self.covers;
        global.set_albums(covers.picked(
            ctx,
            (PickList::GenreAlbums, 0),
            &shown.albums,
            Pick::Album,
        ));
        global.set_artists(covers.picked(
            ctx,
            (PickList::GenreArtists, 0),
            &shown.artists,
            Pick::Artist,
        ));
    }

    fn summary(&self, tile: &Tile) -> GenreSummary {
        GenreSummary {
            title: tile.title.as_str().into(),
            detail: tile.detail.as_str().into(),
            cover: self.covers.image(&tile.cover),
        }
    }
}

/// None when there is no such genre.
async fn fetch_genre(ctx: &Ctx, name: &str) -> Result<Option<Genre>, SourceError> {
    let entries = ctx.source.genres().await?;
    let albums = ctx.source.genre_albums(name).await?;
    let artists = genres::artists_of(&albums, &ctx.source.artists().await?);
    let Some(page) = genres::page(&entries, name, albums.len(), artists.len()) else {
        return Ok(None);
    };
    Ok(Some(Genre {
        page,
        albums: album_tiles(&albums),
        artists,
        stations: ctx.source.genre_stations(name).await?,
    }))
}
