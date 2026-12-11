//! Home: what the library holds, the shelves of what was added, played and rated, the listening
//! rankings, the playlists made for the person and their stations.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::counts::{Counted, count_library};
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::source::home::{CreatedPlaylist, Kind, Listening, Period, Ranked};
use crate::next::ui::{
    AppWindow, BannerEntry, BannerTint, HomePage, HomeShelf, LibraryFigures, RankingEntry, Route,
    TileSummary,
};
use crate::next::view::home::{self, PERIODS, grouped};
use crate::next::view::radio::{ShownStation, own_stations};
use crate::next::view::tile::Tile;
use crate::{browse::count, radio::Station as Tuned};

pub struct Home {
    page: Rc<Page>,
}

impl Home {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// What the page shows, kept so a press can find what it was on.
#[derive(Default)]
struct Shown {
    recently_added: Vec<Tile>,
    played: Vec<Tile>,
    top_rated: Vec<Tile>,
    artists: Vec<Tile>,
    stations: Vec<ShownStation>,
    listening: Listening,
    created: Vec<CreatedPlaylist>,
}

#[derive(Default)]
struct Page {
    shown: RefCell<Shown>,
    period: Cell<Period>,
    covers: Covers,
    /// Counts arrivals, departures and reloads, so an answer that comes too late is dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for Home {
    fn routes(&self) -> &'static [Route] {
        &[Route::Home]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<HomePage>();
        global.set_periods(model_of(PERIODS.iter().map(|&(_, label)| label.into())));
        global.on_tile_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |shelf, index| page.press_tile(&ctx, shelf, row_of(index))
        });
        global.on_see_all_clicked({
            let ctx = ctx.clone();
            move |shelf| {
                if shelf == HomeShelf::SavedStations {
                    ctx.nav.open(&ctx, Place::of(Route::Radio));
                }
            }
        });
        global.on_refresh_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |_| page.load(&ctx)
        });
        global.on_period_selected({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                if let Some(&(period, _)) = PERIODS.get(row_of(index)) {
                    page.period.set(period);
                    page.load(&ctx);
                }
            }
        });
        global.on_ranking_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |ranking, index| page.press_ranking(&ctx, row_of(ranking), row_of(index))
        });
        global.on_banner_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let title = page
                    .shown
                    .borrow()
                    .created
                    .get(row_of(index))
                    .map(|playlist| playlist.title.clone());
                if let Some(title) = title {
                    ctx.nav
                        .open(&ctx, Place::about(Route::CreatedForYou, title));
                }
            }
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        if let Some(ui) = ctx.ui() {
            ui.global::<HomePage>().set_ranking_page(0);
        }
    }
}

impl Page {
    fn press_tile(&self, ctx: &Ctx, shelf: HomeShelf, index: usize) {
        if shelf == HomeShelf::SavedStations {
            let station = self.shown.borrow().stations.get(index).cloned();
            if let Some(station) = station {
                ctx.player.play_station(&Tuned {
                    name: station.name,
                    stream: station.stream,
                });
            }
            return;
        }
        let shown = self.shown.borrow();
        let (tiles, route) = match shelf {
            HomeShelf::RecentlyAdded => (&shown.recently_added, Route::Album),
            HomeShelf::LastPlayedAlbums => (&shown.played, Route::Album),
            HomeShelf::TopRatedAlbums => (&shown.top_rated, Route::Album),
            HomeShelf::LastListenedArtists => (&shown.artists, Route::Artist),
            // Stations are played above; the other two are not shelves of tiles.
            HomeShelf::SavedStations | HomeShelf::CreatedForYou | HomeShelf::YourListening => {
                return;
            }
        };
        let id = tiles.get(index).map(|tile| tile.id.clone());
        drop(shown);
        if let Some(id) = id {
            ctx.nav.open(ctx, Place::about(route, id));
        }
    }

    /// `ranking` is the column: albums, artists, genres.
    fn press_ranking(&self, ctx: &Ctx, ranking: usize, index: usize) {
        let shown = self.shown.borrow();
        let listening = &shown.listening;
        let (entries, route) = match ranking {
            0 => (&listening.albums, Route::Album),
            1 => (&listening.artists, Route::Artist),
            2 => (&listening.genres, Route::Genre),
            _ => return,
        };
        let id = entries.get(index).map(|entry| entry.id.clone());
        drop(shown);
        if let Some(id) = id {
            ctx.nav.open(ctx, Place::about(route, id));
        }
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = page.fetch(&ctx).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((username, library, shown)) => {
                    *page.shown.borrow_mut() = shown;
                    page.show(&ctx, &username, &library);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    async fn fetch(&self, ctx: &Ctx) -> Result<(String, Counted, Shown), SourceError> {
        let username = ctx.source.account().await?.user.username;
        let library = count_library(ctx).await?;
        let played = ctx.source.played_albums().await?;
        let shown = Shown {
            recently_added: home::recently_added(&library.albums),
            played: home::album_tiles(&played),
            top_rated: home::album_tiles(&ctx.source.top_rated_albums().await?),
            artists: home::last_listened_artists(&played, &library.artists),
            stations: own_stations(&ctx.source.saved_stations().await?),
            listening: ctx.source.listening(self.period.get()).await?,
            created: ctx.source.created_for_you().await?,
        };
        Ok((username, library, shown))
    }

    fn show(&self, ctx: &Ctx, username: &str, library: &Counted) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<HomePage>();
        let shown = self.shown.borrow();
        page.set_title(format!("Welcome, {username}").into());
        page.set_figures(LibraryFigures {
            artists: grouped(library.artists.len()).into(),
            albums: grouped(library.albums.len()).into(),
            tracks: grouped(library.tracks).into(),
            composers: grouped(library.composers).into(),
            compositions: grouped(library.compositions).into(),
        });
        page.set_recently_added(self.tiles(&shown.recently_added));
        page.set_last_played_albums(self.tiles(&shown.played));
        page.set_top_rated_albums(self.tiles(&shown.top_rated));
        page.set_last_listened_artists(self.tiles(&shown.artists));
        page.set_saved_stations(model_of(shown.stations.iter().map(|station| {
            self.covers
                .tile(&station.name, &station.detail, station.cover.as_ref())
        })));
        let selected = PERIODS
            .iter()
            .position(|&(period, _)| period == self.period.get());
        page.set_period_index(selected.map_or(-1, |index| index as i32));
        page.set_top_albums(self.ranking(&shown.listening.albums));
        page.set_top_artists(self.ranking(&shown.listening.artists));
        page.set_top_genres(self.ranking(&shown.listening.genres));
        page.set_created_for_you(model_of(shown.created.iter().map(|playlist| BannerEntry {
            title: playlist.title.as_str().into(),
            detail: playlist.detail.as_str().into(),
            cover: self.covers.image(&playlist.cover),
            tint: match playlist.kind {
                Kind::WeeklyJams => BannerTint::Green,
                Kind::WeeklyExploration => BannerTint::Blue,
                Kind::DailyJams => BannerTint::Red,
            },
        })));
    }

    fn tiles(&self, tiles: &[Tile]) -> ModelRc<TileSummary> {
        model_of(tiles.iter().map(|tile| self.covers.summary(tile)))
    }

    fn ranking(&self, entries: &[Ranked]) -> ModelRc<RankingEntry> {
        model_of(entries.iter().map(|entry| RankingEntry {
            title: entry.title.as_str().into(),
            detail: entry.detail.as_str().into(),
            plays: count(entry.plays as usize, "play", "plays").into(),
            cover: self.covers.image(&entry.cover),
        }))
    }
}
