//! One artist: their albums as shelves and releases, what is said about them, their top songs,
//! playing them and rating them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::{ArtistWithAlbumsID3, Child};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::song_menu::{self, About};
use crate::next::source::SourceError;
use crate::next::source::artist::{ArtistNotes, Relations};
use crate::next::ui::{
    AppWindow, ArtistFact, ArtistPage, ArtistTab, PickList, Route, TileArtwork, TileSection,
    TileSummary, TopTrack,
};
use crate::next::view::album::rating_after;
use crate::next::view::artist::{self, Artwork, Section, Shown};

pub struct ArtistDetail {
    page: Rc<Page>,
}

impl ArtistDetail {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// What the page was told by the source, kept so a press can find what it was on.
#[derive(Default)]
struct Loaded {
    artist: Option<ArtistWithAlbumsID3>,
    notes: ArtistNotes,
    relations: Relations,
    top_songs: Vec<Child>,
    shown: Option<Shown>,
}

/// Which row of shelves or sections a press was in.
#[derive(Clone, Copy)]
enum Group {
    Overview,
    About,
    Releases,
}

#[derive(Default)]
struct Page {
    loaded: RefCell<Loaded>,
    tab: Cell<ArtistTab>,
    is_more_open: Cell<bool>,
    is_top_expanded: Cell<bool>,
    top_tracks: Rc<VecModel<TopTrack>>,
    facts: Rc<VecModel<ArtistFact>>,
    biography: Rc<VecModel<slint::SharedString>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for ArtistDetail {
    fn routes(&self) -> &'static [Route] {
        &[Route::Artist]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<ArtistPage>();
        global.set_top_tracks(ModelRc::from(self.page.top_tracks.clone()));
        global.set_facts(ModelRc::from(self.page.facts.clone()));
        global.set_biography(ModelRc::from(self.page.biography.clone()));
        self.wire_header(ctx, &global);
        self.wire_top_songs(ctx, &global);
        self.wire_tiles(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let Some(id) = place.subject.clone() else {
            ctx.show_error("No artist was chosen.");
            return;
        };
        self.page.load(ctx, id);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.tab.set(ArtistTab::Overview);
        self.page.is_more_open.set(false);
        self.page.is_top_expanded.set(false);
        *self.page.loaded.borrow_mut() = Loaded::default();
        self.page.show(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let is_open = self.page.is_more_open.replace(false);
        if is_open {
            self.page.show(ctx);
        }
        is_open
    }
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl ArtistDetail {
    fn wire_header(&self, ctx: &Ctx, global: &ArtistPage<'_>) {
        global.on_tab_selected({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |tab| {
                page.tab.set(tab);
                page.show(&ctx);
            }
        });
        global.on_read_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.tab.set(ArtistTab::About);
                page.show(&ctx);
            }
        });
        global.on_radio_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                if let Some(id) = page.id() {
                    ctx.player.start_radio(format!("artist:{id}"));
                }
            }
        });
        global.on_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.is_more_open.set(!page.is_more_open.get());
                page.show(&ctx);
            }
        });
        global.on_rated({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |stars| page.rate(&ctx, stars)
        });
        global.on_play_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.with_album_songs(&ctx, |ctx, songs| ctx.player.play_songs(songs, 0));
            }
        });
        global.on_play_options_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.with_album_songs(&ctx, |ctx, songs| song_menu::play_ways(ctx, "Play", songs));
            }
        });
    }

    fn wire_top_songs(&self, ctx: &Ctx, global: &ArtistPage<'_>) {
        global.on_track_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let songs = page.loaded.borrow().top_songs.clone();
                if row_of(row) < songs.len() {
                    ctx.player.play_songs(songs, row_of(row));
                }
            }
        });
        global.on_track_heart_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| page.toggle_loved(&ctx, row_of(row))
        });
        global.on_track_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let song = page.loaded.borrow().top_songs.get(row_of(row)).cloned();
                if let Some(song) = song {
                    let page = page.clone();
                    song_menu::open(
                        &ctx,
                        About {
                            songs: vec![song],
                            changed: Some(Rc::new(move |ctx| page.reload(ctx))),
                            ..About::default()
                        },
                    );
                }
            }
        });
        global.on_show_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.is_top_expanded.set(true);
                page.show(&ctx);
            }
        });
    }

    fn wire_tiles(&self, ctx: &Ctx, global: &ArtistPage<'_>) {
        let opens = |group: Group, route: Route| {
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section: i32, row: i32| {
                if let Some(id) = page.tile_id(group, row_of(section), row_of(row)) {
                    ctx.nav.open(&ctx, Place::about(route, id));
                }
            }
        };
        global.on_overview_tile_clicked(opens(Group::Overview, Route::Album));
        global.on_release_clicked(opens(Group::Releases, Route::Album));
        global.on_about_tile_clicked(opens(Group::About, Route::Artist));
        global.on_overview_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section, row| {
                if let Some(id) = page.tile_id(Group::Overview, row_of(section), row_of(row)) {
                    song_menu::album_tile(&ctx, id);
                }
            }
        });
        global.on_release_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section, row| {
                if let Some(id) = page.tile_id(Group::Releases, row_of(section), row_of(row)) {
                    song_menu::album_tile(&ctx, id);
                }
            }
        });
        global.on_about_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |section, row| {
                if let Some(id) = page.tile_id(Group::About, row_of(section), row_of(row)) {
                    song_menu::artist_tile(&ctx, id);
                }
            }
        });
        global.on_overview_see_all_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |_| {
                page.tab.set(ArtistTab::Releases);
                page.show(&ctx);
            }
        });
    }
}

impl Page {
    fn id(&self) -> Option<String> {
        self.loaded
            .borrow()
            .artist
            .as_ref()
            .map(|page| page.artist.id.clone())
    }

    fn tile_id(&self, group: Group, section: usize, row: usize) -> Option<String> {
        let loaded = self.loaded.borrow();
        let shown = loaded.shown.as_ref()?;
        let sections = match group {
            Group::Overview => &shown.overview,
            Group::About => &shown.about,
            Group::Releases => &shown.releases,
        };
        // A member the library lacks has no page to open.
        let tile = sections.get(section)?.tiles.get(row)?;
        Some(tile.id.clone()).filter(|id| !id.is_empty())
    }

    fn load(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let source = &ctx.source;
            let answer = async {
                let artist = source.artist(&id).await?;
                let notes = source.artist_notes(&id).await?;
                let top_songs = source.top_songs(&id).await?;
                Ok::<_, SourceError>(Loaded {
                    artist: Some(artist),
                    notes,
                    relations: Relations::default(),
                    top_songs,
                    shown: None,
                })
            }
            .await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(loaded) => {
                    *page.loaded.borrow_mut() = loaded;
                    page.show(&ctx);
                    page.load_relations(&ctx, &id, generation).await;
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    /// After the page is up, and quietly: a server without them or failing shows none.
    async fn load_relations(&self, ctx: &Ctx, id: &str, generation: u64) {
        let Ok(relations) = ctx.source.artist_relations(id).await else {
            return;
        };
        if self.generation.get() == generation {
            self.loaded.borrow_mut().relations = relations;
            self.show(ctx);
        }
    }

    /// Asks the source again, so the page shows what a change did.
    fn reload(self: &Rc<Self>, ctx: &Ctx) {
        if let Some(id) = self.id() {
            self.load(ctx, id);
        }
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let shown = {
            let loaded = self.loaded.borrow();
            loaded.artist.as_ref().map(|page| {
                let mut shown = artist::build(page, &loaded.notes, &loaded.top_songs);
                artist::add_relations(&mut shown, &loaded.relations);
                shown
            })
        };
        let global = ui.global::<ArtistPage>();
        global.set_tab(self.tab.get());
        global.set_more_open(self.is_more_open.get());
        global.set_top_tracks_expanded(self.is_top_expanded.get());
        let Some(shown) = shown else {
            self.show_nothing(&global);
            return;
        };
        let picks = self
            .loaded
            .borrow()
            .top_songs
            .iter()
            .take(shown.top_songs.len())
            .map(|song| vec![Pick::song(song)])
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::ArtistTopTracks, 0, picks);
        // A song the answer no longer holds is drawn, but not marked.
        let marks = marks.into_iter().chain(std::iter::repeat(false));
        self.top_tracks.set_vec(
            shown
                .top_songs
                .iter()
                .zip(marks)
                .map(|(song, selected)| TopTrack {
                    selected,
                    title: song.title.as_str().into(),
                    album: song.album.as_str().into(),
                    length: song.length.as_str().into(),
                    loved: song.is_loved,
                    cover: self.covers.image(&song.cover),
                })
                .collect::<Vec<_>>(),
        );
        self.facts.set_vec(
            shown
                .facts
                .iter()
                .map(|(name, value)| ArtistFact {
                    name: (*name).into(),
                    value: value.as_str().into(),
                })
                .collect::<Vec<_>>(),
        );
        self.biography.set_vec(
            shown
                .biography
                .iter()
                .map(|text| text.as_str().into())
                .collect::<Vec<_>>(),
        );
        global.set_name(shown.name.as_str().into());
        global.set_album_count(shown.album_count.as_str().into());
        global.set_picture(self.covers.image(&shown.picture));
        global.set_banner(self.covers.image(&self.banner()));
        global.set_rating(shown.rating);
        global.set_source_name(shown.source.as_str().into());
        global.set_source_url(self.loaded.borrow().notes.source_url.as_str().into());
        global.set_overview_shelves(self.sections(
            ctx,
            &shown.overview,
            PickList::ArtistOverview,
            Pick::Album,
        ));
        global.set_about_shelves(self.sections(
            ctx,
            &shown.about,
            PickList::ArtistAbout,
            Pick::Artist,
        ));
        global.set_release_sections(self.sections(
            ctx,
            &shown.releases,
            PickList::ArtistReleases,
            Pick::Album,
        ));
        self.loaded.borrow_mut().shown = Some(shown);
    }

    /// What the page shows between artists: nothing, as a first visit finds it.
    fn show_nothing(&self, global: &ArtistPage<'_>) {
        self.top_tracks.set_vec(Vec::new());
        self.facts.set_vec(Vec::new());
        self.biography.set_vec(Vec::new());
        global.set_name("".into());
        global.set_album_count("".into());
        global.set_picture(Default::default());
        global.set_banner(Default::default());
        global.set_rating(0);
        global.set_source_name("".into());
        global.set_overview_shelves(ModelRc::default());
        global.set_about_shelves(ModelRc::default());
        global.set_release_sections(ModelRc::default());
    }

    fn banner(&self) -> std::path::PathBuf {
        self.loaded
            .borrow()
            .artist
            .as_ref()
            .and_then(|page| page.artist.banner_art.as_deref())
            .unwrap_or_default()
            .into()
    }

    /// The sections of `list`, each tile standing for `pick` of its id and marked when picked.
    fn sections(
        &self,
        ctx: &Ctx,
        sections: &[Section],
        list: PickList,
        pick: fn(String) -> Pick,
    ) -> ModelRc<TileSection> {
        let mut selection = ctx.selection.borrow_mut();
        ModelRc::new(VecModel::from(
            sections
                .iter()
                .enumerate()
                .map(|(at, section)| TileSection {
                    title: section.title.as_ref().into(),
                    artwork: match section.artwork {
                        Artwork::Cover => TileArtwork::Cover,
                        Artwork::Person => TileArtwork::Person,
                    },
                    has_see_all: section.has_see_all,
                    has_arrows: section.has_arrows,
                    tiles: {
                        let picks = section
                            .tiles
                            .iter()
                            .map(|tile| vec![pick(tile.id.clone())])
                            .collect();
                        let marks = selection.marks(list, at, picks);
                        ModelRc::new(VecModel::from(
                            section
                                .tiles
                                .iter()
                                .zip(marks)
                                .map(|(tile, selected)| TileSummary {
                                    selected,
                                    ..self.covers.tile(&tile.title, &tile.detail, &tile.cover)
                                })
                                .collect::<Vec<_>>(),
                        ))
                    },
                })
                .collect::<Vec<_>>(),
        ))
    }

    /// Plays every album of the artist that is theirs, the oldest first.
    fn with_album_songs(self: &Rc<Self>, ctx: &Ctx, act: impl FnOnce(&Ctx, Vec<Child>) + 'static) {
        let ids: Vec<String> = {
            let loaded = self.loaded.borrow();
            let Some(page) = loaded.artist.as_ref() else {
                return;
            };
            artist::own_albums(page)
                .iter()
                .map(|album| album.id.clone())
                .collect()
        };
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let mut songs = Vec::new();
            for id in &ids {
                match ctx.source.album(id).await {
                    Ok(album) => songs.extend(album.song),
                    Err(error) => return ctx.show_error(&error.to_string()),
                }
            }
            if page.generation.get() == generation && !songs.is_empty() {
                act(&ctx, songs);
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn rate(self: &Rc<Self>, ctx: &Ctx, pressed: i32) {
        let Some(id) = self.id() else { return };
        let stars = rating_after(i32::from(self.loaded.borrow().notes.rating), pressed);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.rate_artist(&id, stars).await {
                ctx.show_error(&error.to_string());
            }
            page.reload(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn toggle_loved(self: &Rc<Self>, ctx: &Ctx, row: usize) {
        let song = self.loaded.borrow().top_songs.get(row).cloned();
        let Some(song) = song else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let loved = song.starred.is_none();
            if let Err(error) = ctx.source.set_track_loved(&song.id, loved).await {
                ctx.show_error(&error.to_string());
            }
            page.reload(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }
}
