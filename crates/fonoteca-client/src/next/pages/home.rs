//! Home: what the library holds, the shelves of what was added and played, the listening
//! rankings, the playlists made for the person and their stations.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::song_menu;
use crate::next::source::SourceError;
use crate::next::source::home::{CreatedPlaylist, Kind, Listening, Period, Ranked};
use crate::next::ui::{
    AppWindow, BannerEntry, BannerTint, HomePage, HomeShelf, LibraryFigures, PickList,
    RankingEntry, Route,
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
    username: String,
    /// Each figure is blank until it is counted.
    figures: LibraryFigures,
    recently_added: Vec<Tile>,
    played: Vec<Tile>,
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
        global.on_tile_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |shelf, index| {
                let at = row_of(index);
                if shelf == HomeShelf::SavedStations {
                    let station = page.shown.borrow().stations.get(at).cloned();
                    if let Some(station) = station {
                        let tuned = Tuned {
                            name: station.name,
                            stream: station.stream,
                        };
                        song_menu::station_tile(&ctx, tuned, false);
                    }
                    return;
                }
                let (id, is_artist) = {
                    let shown = page.shown.borrow();
                    let (tiles, is_artist) = match shelf {
                        HomeShelf::RecentlyAdded => (&shown.recently_added, false),
                        HomeShelf::LastPlayedAlbums => (&shown.played, false),
                        HomeShelf::LastListenedArtists => (&shown.artists, true),
                        _ => return,
                    };
                    (tiles.get(at).map(|tile| tile.id.clone()), is_artist)
                };
                match id {
                    Some(id) if is_artist => song_menu::artist_tile(&ctx, id),
                    Some(id) => song_menu::album_tile(&ctx, id),
                    None => {}
                }
            }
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

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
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
            if let Err(error) = page.fill(&ctx, generation).await
                && page.generation.get() == generation
            {
                ctx.show_error(&error.to_string());
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    /// Shows each part as it comes, the quick ones first: counting the songs of a big library
    /// takes long.
    async fn fill(&self, ctx: &Ctx, generation: u64) -> Result<(), SourceError> {
        let username = ctx.source.account().await?.user.username;
        let albums = ctx.source.albums().await?;
        let artists = ctx.source.artists().await?;
        self.apply(ctx, generation, |shown| {
            shown.username = username;
            shown.figures.albums = grouped(albums.len()).into();
            shown.figures.artists = grouped(artists.len()).into();
            shown.recently_added = home::recently_added(&albums);
        });
        let played = ctx.source.played_albums().await?;
        let stations = ctx.source.saved_stations().await?;
        self.apply(ctx, generation, |shown| {
            shown.played = home::album_tiles(&played);
            shown.artists = home::last_listened_artists(&played, &artists);
            shown.stations = own_stations(&stations);
        });
        let listening = ctx.source.listening(self.period.get()).await?;
        self.apply(ctx, generation, |shown| shown.listening = listening);
        let created = ctx.source.created_for_you().await?;
        self.apply(ctx, generation, |shown| shown.created = created);
        let tracks = ctx.source.tracks().await?.len();
        self.apply(ctx, generation, |shown| {
            shown.figures.tracks = grouped(tracks).into();
        });
        let composers = ctx.source.composers().await?.len();
        let compositions = ctx.source.compositions(None).await?.len();
        self.apply(ctx, generation, |shown| {
            shown.figures.composers = grouped(composers).into();
            shown.figures.compositions = grouped(compositions).into();
        });
        Ok(())
    }

    fn apply(&self, ctx: &Ctx, generation: u64, change: impl FnOnce(&mut Shown)) {
        if self.generation.get() == generation {
            change(&mut self.shown.borrow_mut());
            self.show(ctx);
        }
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<HomePage>();
        let shown = self.shown.borrow();
        page.set_title(format!("Welcome, {}", shown.username).into());
        page.set_figures(shown.figures.clone());
        let covers = &self.covers;
        page.set_recently_added(covers.picked(
            ctx,
            (PickList::HomeRecentlyAdded, 0),
            &shown.recently_added,
            Pick::Album,
        ));
        page.set_last_played_albums(covers.picked(
            ctx,
            (PickList::HomeLastPlayed, 0),
            &shown.played,
            Pick::Album,
        ));
        page.set_last_listened_artists(covers.picked(
            ctx,
            (PickList::HomeLastListened, 0),
            &shown.artists,
            Pick::Artist,
        ));
        page.set_saved_stations(model_of(shown.stations.iter().map(|station| {
            self.covers
                .tile(&station.name, &station.detail, station.cover.as_ref())
        })));
        let selected = PERIODS
            .iter()
            .position(|&(period, _)| period == self.period.get());
        page.set_period_index(selected.map_or(-1, |index| index as i32));
        let listening = &shown.listening;
        let albums = ranked(ctx, PickList::HomeTopAlbums, &listening.albums, Pick::Album);
        page.set_top_albums(self.ranking(&listening.albums, albums));
        let artists = ranked(
            ctx,
            PickList::HomeTopArtists,
            &listening.artists,
            Pick::Artist,
        );
        page.set_top_artists(self.ranking(&listening.artists, artists));
        // Genres are not picked.
        let genres = vec![false; listening.genres.len()];
        page.set_top_genres(self.ranking(&listening.genres, genres));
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

    fn ranking(&self, entries: &[Ranked], marks: Vec<bool>) -> ModelRc<RankingEntry> {
        model_of(
            entries
                .iter()
                .zip(marks)
                .map(|(entry, selected)| RankingEntry {
                    selected,
                    title: entry.title.as_str().into(),
                    detail: entry.detail.as_str().into(),
                    plays: count(entry.plays as usize, "play", "plays").into(),
                    cover: self.covers.image(&entry.cover),
                }),
        )
    }
}

/// Publishes what each row of a ranking stands for, and tells which are picked.
fn ranked(ctx: &Ctx, list: PickList, entries: &[Ranked], pick: fn(String) -> Pick) -> Vec<bool> {
    let picks = entries
        .iter()
        .map(|entry| vec![pick(entry.id.clone())])
        .collect();
    ctx.selection.borrow_mut().marks(list, 0, picks)
}
