//! Album and classical album: one album's songs or works, playing them, rating it, keeping it on
//! this device, and who is credited on it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use opensubsonic::{AlbumID3WithSongs, Child};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::motion::MotionCover;
use crate::next::pages::shared::playlist_targets::playlist_targets;
use crate::next::pages::shared::tile::Covers;
use crate::next::pages::shared::{model_of, row_state};
use crate::next::player::QueuePlace;
use crate::next::route::Place;
use crate::next::selection::{Pick, Rows};
use crate::next::song_menu::{self, About};
use crate::next::source::Album;
use crate::next::source::album::AlbumNotes;
use crate::next::ui::{
    AlbumCredit, AlbumEntry, AlbumMenu, AlbumPage, AppWindow, Chrome, PickList, Route, TileSummary,
};
use crate::next::view::album::{self, Entry, Line, Shown};
use crate::next::view::booklet;
use crate::offline::Item;

const ARTIST_LINK: &str = "artist:";

pub struct AlbumDetail {
    page: Rc<Page>,
}

impl AlbumDetail {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

/// What the page was told by the source, kept so a press can find what it was on.
#[derive(Default)]
struct Loaded {
    album: Option<AlbumID3WithSongs>,
    notes: AlbumNotes,
    similar: Vec<Album>,
    is_kept: bool,
    shown: Option<Shown>,
}

#[derive(Default)]
struct Page {
    loaded: RefCell<Loaded>,
    is_about_expanded: Cell<bool>,
    menu: Cell<AlbumMenu>,
    /// The ids of the playlists the open menu offers, in its order.
    targets: RefCell<Vec<String>>,
    entries: Rc<VecModel<AlbumEntry>>,
    credits: Rc<VecModel<AlbumCredit>>,
    similar: Rc<VecModel<TileSummary>>,
    covers: Covers,
    motion: Rc<MotionCover>,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for AlbumDetail {
    fn routes(&self) -> &'static [Route] {
        &[Route::Album, Route::ClassicalAlbum]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<AlbumPage>();
        global.set_entries(ModelRc::from(self.page.entries.clone()));
        global.set_credits(ModelRc::from(self.page.credits.clone()));
        global.set_similar(ModelRc::from(self.page.similar.clone()));
        self.wire_playing(ctx, &global);
        self.wire_menus(ctx, &global);
        self.wire_album(ctx, &global);
        self.wire_rows(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        let Some(id) = place.subject.clone() else {
            ctx.show_error("No album was chosen.");
            return;
        };
        self.page.load(ctx, id);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.is_about_expanded.set(false);
        self.page.menu.set(AlbumMenu::None);
        self.page.motion.play(ctx, None, 0.0, show_motion);
        *self.page.loaded.borrow_mut() = Loaded::default();
        self.page.show(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let is_open = self.page.menu.get() != AlbumMenu::None;
        if is_open {
            self.page.open_menu(ctx, AlbumMenu::None);
        }
        is_open
    }
}

/// What each line of the album stands for: its song, and a work's heading the movements under it.
fn entry_picks(entries: &[Entry], songs: &[Child]) -> Rows {
    let song = |entry: &Entry| songs.get(entry.song).map(Pick::song);
    entries
        .iter()
        .enumerate()
        .map(|(at, entry)| match entry.line {
            Line::Heading => entries[at + 1..]
                .iter()
                .take_while(|entry| entry.line == Line::Movement)
                .filter_map(song)
                .collect(),
            _ => song(entry).into_iter().collect(),
        })
        .collect()
}

fn show_motion(ui: &AppWindow, frame: slint::Image) {
    ui.global::<AlbumPage>().set_motion(frame);
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// A seed for a shuffle, which differs from press to press.
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |since| since.as_nanos() as u64)
}

impl AlbumDetail {
    fn wire_playing(&self, ctx: &Ctx, global: &AlbumPage<'_>) {
        global.on_play_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.play(&ctx, page.songs(), 0)
        });
        global.on_entry_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let from = page
                    .loaded
                    .borrow()
                    .shown
                    .as_ref()
                    .and_then(|shown| shown.entries.get(row_of(row)))
                    .map(|entry| entry.song);
                if let Some(from) = from {
                    page.play(&ctx, page.songs(), from);
                }
            }
        });
        global.on_play_next_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.queue(&ctx, page.songs(), QueuePlace::Next, "Playing next")
        });
        global.on_add_to_queue_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.queue(&ctx, page.songs(), QueuePlace::Last, "Added to the queue")
        });
        global.on_shuffle_now_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.play(&ctx, album::shuffled(page.songs(), seed()), 0)
        });
        global.on_shuffle_next_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let songs = album::shuffled(page.songs(), seed());
                page.queue(&ctx, songs, QueuePlace::Next, "Shuffled, playing next");
            }
        });
        global.on_shuffle_last_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let songs = album::shuffled(page.songs(), seed());
                page.queue(&ctx, songs, QueuePlace::Last, "Shuffled into the queue");
            }
        });
    }

    fn wire_menus(&self, ctx: &Ctx, global: &AlbumPage<'_>) {
        let opens = |menu: AlbumMenu| {
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.open_menu(&ctx, menu)
        };
        global.on_play_options_clicked(opens(AlbumMenu::Play));
        global.on_more_clicked(opens(AlbumMenu::More));
        global.on_menu_dismissed(opens(AlbumMenu::None));
        global.on_add_to_playlist_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.offer_playlists(&ctx)
        });
        global.on_choice_picked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |choice| match page.menu.get() {
                AlbumMenu::Booklets => page.open_booklet(&ctx, row_of(choice)),
                _ => page.add_to_playlist(&ctx, row_of(choice)),
            }
        });
    }

    fn wire_album(&self, ctx: &Ctx, global: &AlbumPage<'_>) {
        global.on_rated({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |stars| page.rate(&ctx, stars)
        });
        global.on_start_radio_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.open_menu(&ctx, AlbumMenu::None);
                if let Some(id) = page.id() {
                    ctx.player.start_radio(format!("album:{id}"));
                }
            }
        });
        global.on_download_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.keep(&ctx)
        });
        global.on_about_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.is_about_expanded.set(true);
                page.show(&ctx);
            }
        });
        global.on_booklet_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                let booklets = page.booklets();
                if booklets.len() < 2 {
                    return page.open_booklet(&ctx, 0);
                }
                if let Some(ui) = ctx.ui() {
                    ui.global::<AlbumPage>()
                        .set_choices(model_of(booklets.into_iter().map(SharedString::from)));
                }
                page.open_menu(&ctx, AlbumMenu::Booklets);
            }
        });
    }

    fn wire_rows(&self, ctx: &Ctx, global: &AlbumPage<'_>) {
        global.on_tags_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.open_menu(&ctx, AlbumMenu::None);
                song_menu::tags(&ctx, page.songs(), false);
            }
        });
        global.on_entry_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                if let Some(song) = page.song_of_row(row_of(row)) {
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
        global.on_entry_heart_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| page.toggle_loved(&ctx, row_of(row))
        });
        global.on_names_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                if let Some(artist) = page.first_credited_artist() {
                    ctx.nav.open(&ctx, Place::about(Route::Artist, artist));
                }
            }
        });
        global.on_credit_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                if let Some(artist) = page.credited_artist(row_of(row)) {
                    ctx.nav.open(&ctx, Place::about(Route::Artist, artist));
                }
            }
        });
        global.on_credit_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let artist = page.credited_artist(row_of(row));
                if let Some(artist) = artist {
                    song_menu::artist_tile(&ctx, artist);
                }
            }
        });
        global.on_similar_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = page
                    .loaded
                    .borrow()
                    .similar
                    .get(row_of(row))
                    .map(|album| album.id.clone());
                if let Some(id) = id {
                    song_menu::album_tile(&ctx, id);
                }
            }
        });
        global.on_similar_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let id = page
                    .loaded
                    .borrow()
                    .similar
                    .get(row_of(row))
                    .map(|album| album.id.clone());
                if let Some(id) = id {
                    ctx.nav.open(&ctx, Place::about(Route::Album, id));
                }
            }
        });
    }
}

impl Page {
    fn id(&self) -> Option<String> {
        self.loaded
            .borrow()
            .album
            .as_ref()
            .map(|album| album.album.id.clone())
    }

    /// The artist the credit at `row` leads to, where it leads to one.
    fn credited_artist(&self, row: usize) -> Option<String> {
        let loaded = self.loaded.borrow();
        let credit = loaded.shown.as_ref()?.credits.get(row)?;
        credit.link.strip_prefix(ARTIST_LINK).map(str::to_owned)
    }

    /// The first artist the album credits, whom its name line leads to.
    fn first_credited_artist(&self) -> Option<String> {
        let loaded = self.loaded.borrow();
        let credits = &loaded.shown.as_ref()?.credits;
        credits
            .iter()
            .find_map(|credit| credit.link.strip_prefix(ARTIST_LINK).map(str::to_owned))
    }

    fn booklets(&self) -> Vec<String> {
        let loaded = self.loaded.borrow();
        loaded
            .shown
            .as_ref()
            .map(|shown| shown.booklets.clone())
            .unwrap_or_default()
    }

    fn open_booklet(&self, ctx: &Ctx, entry: usize) {
        self.open_menu(ctx, AlbumMenu::None);
        if let Some(id) = self.id() {
            let subject = booklet::subject(entry, &id);
            ctx.nav.open(ctx, Place::about(Route::Booklet, subject));
        }
    }

    fn songs(&self) -> Vec<Child> {
        self.loaded
            .borrow()
            .album
            .as_ref()
            .map(|album| album.song.clone())
            .unwrap_or_default()
    }

    /// Shows the songs as soon as they are here. What is said about the album, what is kept and
    /// what is like it are slower to come and are added when each arrives.
    fn load(self: &Rc<Self>, ctx: &Ctx, id: String) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.album(&id).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(album) => {
                    let kept = match page.is_kept(&ctx, &album).await {
                        Ok(kept) => kept,
                        Err(error) => return ctx.show_error(&error.to_string()),
                    };
                    if page.generation.get() != generation {
                        return;
                    }
                    *page.loaded.borrow_mut() = Loaded {
                        album: Some(album),
                        is_kept: kept,
                        ..Loaded::default()
                    };
                    page.show(&ctx);
                    page.motion
                        .play(&ctx, page.id(), crate::browse::HEADER_SIZE, show_motion);
                    page.load_notes(&ctx, id.clone(), generation);
                    page.load_similar(&ctx, id, generation);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    async fn is_kept(
        &self,
        ctx: &Ctx,
        album: &AlbumID3WithSongs,
    ) -> Result<bool, crate::next::source::SourceError> {
        let link = Item::Album(album.clone()).link();
        let kept = ctx.source.downloads().await?;
        Ok(kept.iter().any(|item| item.link() == link))
    }

    fn load_notes(self: &Rc<Self>, ctx: &Ctx, id: String, generation: u64) {
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.album_notes(&id).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(notes) => {
                    page.loaded.borrow_mut().notes = notes;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    fn load_similar(self: &Rc<Self>, ctx: &Ctx, id: String, generation: u64) {
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.similar_albums(&id).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(similar) => {
                    page.loaded.borrow_mut().similar = similar;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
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
            match &loaded.album {
                Some(album) => album::build(
                    album,
                    &loaded.notes,
                    &loaded.similar,
                    loaded.is_kept,
                    self.is_about_expanded.get(),
                ),
                None => album::build(&empty_album(), &AlbumNotes::default(), &[], false, false),
            }
        };
        let songs = self.songs();
        let similar = shown
            .similar
            .iter()
            .map(|album| vec![Pick::Album(album.id.clone())])
            .collect();
        let credited = shown
            .credits
            .iter()
            .map(|credit| {
                let artist = credit.link.strip_prefix(ARTIST_LINK);
                artist
                    .map(|id| Pick::Artist(id.to_owned()))
                    .into_iter()
                    .collect()
            })
            .collect();
        let (entry_marks, credit_marks, similar_marks) = {
            let mut selection = ctx.selection.borrow_mut();
            (
                selection.marks(
                    PickList::AlbumEntries,
                    0,
                    entry_picks(&shown.entries, &songs),
                ),
                selection.marks(PickList::AlbumCredits, 0, credited),
                selection.marks(PickList::AlbumSimilar, 0, similar),
            )
        };
        self.entries.set_vec(
            shown
                .entries
                .iter()
                .zip(entry_marks)
                .map(|(entry, selected)| AlbumEntry {
                    state: row_state(selected),
                    is_work: entry.line.is_work(),
                    striped: entry.is_striped,
                    position: entry.position.as_str().into(),
                    title: entry.title.as_str().into(),
                    length: entry.length.as_str().into(),
                    loved: entry.is_loved,
                    work: entry.work.as_str().into(),
                    years: entry.years.as_str().into(),
                    credits: entry.credits.as_str().into(),
                    performed: entry.performed.as_str().into(),
                })
                .collect::<Vec<_>>(),
        );
        self.credits.set_vec(
            shown
                .credits
                .iter()
                .zip(credit_marks)
                .map(|(credit, selected)| AlbumCredit {
                    selected,
                    name: credit.name.as_str().into(),
                    role: credit.role.as_str().into(),
                    initials: credit.initials.as_str().into(),
                    picture: Default::default(),
                })
                .collect::<Vec<_>>(),
        );
        self.similar.set_vec(
            shown
                .similar
                .iter()
                .zip(similar_marks)
                .map(|(tile, selected)| TileSummary {
                    selected,
                    ..self.covers.tile(&tile.title, &tile.detail, &tile.cover)
                })
                .collect::<Vec<_>>(),
        );
        let global = ui.global::<AlbumPage>();
        global.set_kind(shown.kind.as_str().into());
        global.set_title(shown.title.as_str().into());
        global.set_names(shown.names.as_str().into());
        global.set_facts(shown.facts.as_str().into());
        global.set_art(self.covers.image(&shown.cover));
        global.set_about(shown.about.as_str().into());
        global.set_source_name(shown.source.as_str().into());
        global.set_has_booklet(!shown.booklets.is_empty());
        global.set_rating(shown.rating);
        global.set_download_icon(if shown.is_kept { "check" } else { "download" }.into());
        global.set_menu(self.menu.get());
        let is_classical = shown.is_classical;
        self.loaded.borrow_mut().shown = Some(shown);
        // The screen is chosen by what the album holds, which is known only once it is here.
        let chrome = ui.global::<Chrome>();
        let screen = if is_classical {
            Route::ClassicalAlbum
        } else {
            Route::Album
        };
        let is_album = |route| matches!(route, Route::Album | Route::ClassicalAlbum);
        if is_album(chrome.get_route()) {
            chrome.set_route(screen);
        } else if is_album(chrome.get_under()) {
            chrome.set_under(screen);
        }
    }

    fn open_menu(&self, ctx: &Ctx, menu: AlbumMenu) {
        self.menu.set(menu);
        if let Some(ui) = ctx.ui() {
            ui.global::<AlbumPage>().set_menu(menu);
        }
    }

    fn play(&self, ctx: &Ctx, songs: Vec<Child>, from: usize) {
        self.open_menu(ctx, AlbumMenu::None);
        if from < songs.len() {
            ctx.player.play_songs(songs, from);
        }
    }

    fn queue(&self, ctx: &Ctx, songs: Vec<Child>, place: QueuePlace, said: &str) {
        self.open_menu(ctx, AlbumMenu::None);
        if !songs.is_empty() {
            ctx.player.add_songs(songs, place);
            ctx.show_done(said);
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
                        ui.global::<AlbumPage>()
                            .set_choices(model_of(names.into_iter()));
                    }
                    page.open_menu(&ctx, AlbumMenu::Playlists);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn add_to_playlist(&self, ctx: &Ctx, choice: usize) {
        let Some(id) = self.targets.borrow().get(choice).cloned() else {
            return;
        };
        let songs = self.songs();
        self.open_menu(ctx, AlbumMenu::None);
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.add_to_playlist(&id, songs).await {
                Ok(()) => ctx.show_done("Added to the playlist"),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn rate(self: &Rc<Self>, ctx: &Ctx, pressed: i32) {
        let Some(id) = self.id() else { return };
        let current = self
            .loaded
            .borrow()
            .shown
            .as_ref()
            .map_or(0, |shown| shown.rating);
        let stars = album::rating_after(current, pressed);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.set_rating(&id, stars).await {
                ctx.show_error(&error.to_string());
            }
            page.reload(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    /// Keeps the album on this device. One that is kept is let go of on the Downloads screen.
    fn keep(self: &Rc<Self>, ctx: &Ctx) {
        let album = {
            let loaded = self.loaded.borrow();
            loaded.album.clone().filter(|_| !loaded.is_kept)
        };
        let Some(album) = album else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            match ctx.source.add_download(Item::Album(album)).await {
                Ok(()) => ctx.show_done("Kept on this device"),
                Err(error) => ctx.show_error(&error.to_string()),
            }
            page.reload(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn song_of_row(&self, row: usize) -> Option<Child> {
        let loaded = self.loaded.borrow();
        let at = loaded.shown.as_ref()?.entries.get(row)?.song;
        loaded.album.as_ref()?.song.get(at).cloned()
    }

    fn toggle_loved(self: &Rc<Self>, ctx: &Ctx, row: usize) {
        let song = self.song_of_row(row);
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

/// What the page shows between albums: nothing, as a first visit finds it.
fn empty_album() -> AlbumID3WithSongs {
    serde_json::from_value(serde_json::json!({
        "id": "", "name": "", "songCount": 0, "duration": 0, "created": "",
    }))
    .expect("an empty album has what an album needs")
}
