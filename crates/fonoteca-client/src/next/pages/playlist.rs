//! One playlist's page: its songs as a table, their menu and selection, the playlist's own menus
//! and dialogs. A playlist made for the person has the same page with a banner and a way to keep it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use opensubsonic::{Child, PlaylistWithSongs};
use slint::{ComponentHandle, SharedString};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::pages::shared::songs::{Songs, column_align, sort_direction, toggle_loved};
use crate::next::pages::shared::tile::Covers;
use crate::next::player::QueuePlace;
use crate::next::route::{Place, title};
use crate::next::song_menu::{self, About};
use crate::next::source::playlists::Organization;
use crate::next::source::{Reply, SourceError};
use crate::next::ui::{
    AppWindow, PlaylistColumn, PlaylistDialog, PlaylistMenu, PlaylistPage, PlaylistSong, Route,
    RowState, SharedChrome,
};
use crate::next::view::playlists::{self, Line};
use crate::next::view::table::Heading;
use crate::next::view::tracks::{Row, album_place, artist_place};
use crate::offline::Item;

/// The lines of the menus that open a submenu, counted from 0.
const MOVE_LINE: i32 = 1;
const SONG_ADD_LINE: i32 = 9;
const SELECTION_ADD_LINE: i32 = 3;

pub struct PlaylistDetail {
    page: Rc<Page>,
}

impl PlaylistDetail {
    pub fn new(sidebar: Rc<Sidebar>) -> Self {
        Self {
            page: Rc::new(Page {
                sidebar,
                ..Page::default()
            }),
        }
    }
}

/// What the page is about.
#[derive(Clone, PartialEq, Default)]
enum Subject {
    #[default]
    Nothing,
    /// The playlist with this id.
    Playlist(String),
    /// The playlist made for the person with this title.
    Created(String),
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Menu {
    #[default]
    Nothing,
    Play,
    More,
    /// The menu of the song in this row.
    Song(usize),
    Selection,
}

#[derive(Clone, Copy, PartialEq, Default)]
struct Overlay {
    menu: Menu,
    /// The line of the menu whose submenu shows.
    submenu: Option<i32>,
    dialog: PlaylistDialog,
}

#[derive(Default)]
struct Page {
    sidebar: Rc<Sidebar>,
    subject: RefCell<Subject>,
    playlist: RefCell<Option<PlaylistWithSongs>>,
    organization: RefCell<Organization>,
    songs: Songs,
    /// The song row each line stands for: a work's heading stands for its first movement.
    lines: RefCell<Vec<usize>>,
    /// The selected songs, as indexes into the playlist.
    selected: RefCell<BTreeSet<usize>>,
    overlay: Cell<Overlay>,
    /// Where each choice of the open submenu leads.
    targets: RefCell<Vec<Option<String>>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

/// Keeps one song of a playlist on this device.
fn keep_song(ctx: &Ctx, song: Child) {
    let ctx = ctx.clone();
    slint::spawn_local(async move {
        match ctx.source.add_download(Item::Song(Box::new(song))).await {
            Ok(()) => ctx.show_done("Kept on this device"),
            Err(error) => ctx.show_error(&error.to_string()),
        }
    })
    .expect("the event loop is running when a button is pressed");
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for PlaylistDetail {
    fn routes(&self) -> &'static [Route] {
        &[Route::Playlist, Route::CreatedForYou]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        self.page.sidebar.wire(ctx, ui);
        self.page.sidebar.refresh(ctx);
        let global = ui.global::<PlaylistPage>();
        self.page.wire_table(ctx, &global);
        self.page.wire_playlist_menus(ctx, &global);
        self.page.wire_song_menu(ctx, &global);
        self.page.wire_selection(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        let about = place.subject.clone().unwrap_or_default();
        let subject = if place.route == Route::CreatedForYou {
            Subject::Created(about)
        } else {
            self.page.sidebar.show(ctx, Some(about.clone()));
            Subject::Playlist(about)
        };
        *self.page.subject.borrow_mut() = subject;
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.sidebar.show(ctx, None);
        self.page.songs.table.borrow_mut().unsort();
        self.page.songs.set(Vec::new());
        self.page.playlist.take();
        self.page.selected.borrow_mut().clear();
        self.page.show_overlay(ctx, Overlay::default());
        self.page.show(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let mut overlay = self.page.overlay.get();
        if overlay.dialog != PlaylistDialog::None {
            overlay.dialog = PlaylistDialog::None;
        } else if overlay.submenu.is_some() {
            overlay.submenu = None;
        } else if overlay.menu != Menu::Nothing {
            overlay.menu = Menu::Nothing;
        } else if !self.page.selected.borrow().is_empty() {
            self.page.selected.borrow_mut().clear();
            self.page.show(ctx);
        } else {
            return false;
        }
        self.page.show_overlay(ctx, overlay);
        true
    }
}

impl Page {
    fn wire_table(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistPage<'_>) {
        global.on_resized({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |width| {
                page.songs.table.borrow_mut().set_page_width(width);
                page.show(&ctx);
            }
        });
        global.on_column_sorted({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |heading| {
                page.songs
                    .table
                    .borrow_mut()
                    .sort_by_heading(row_of(heading));
                page.show(&ctx);
            }
        });
        global.on_song_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |line| {
                let row = page.song_row(line);
                if page.selected.borrow().is_empty() {
                    page.songs.play_from(&ctx, row);
                } else {
                    page.toggle_selected(&ctx, row);
                }
            }
        });
        global.on_song_heart_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |line| {
                if let Some(song) = page.songs.song_at(page.song_row(line)) {
                    let page = page.clone();
                    toggle_loved(&ctx, song, move |ctx| page.load(ctx));
                }
            }
        });
        global.on_song_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |line| {
                let row = page.song_row(line);
                // A playlist made for the person has no menu of its own.
                if !matches!(*page.subject.borrow(), Subject::Created(_)) {
                    return page.open_menu(&ctx, Menu::Song(row));
                }
                if let Some(song) = page.songs.song_at(row) {
                    let page = page.clone();
                    song_menu::open(
                        &ctx,
                        About {
                            songs: vec![song],
                            changed: Some(Rc::new(move |ctx| page.load(ctx))),
                            ..About::default()
                        },
                    );
                }
            }
        });
    }

    fn wire_playlist_menus(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistPage<'_>) {
        let opens = |menu: Menu| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open_menu(&ctx, menu)
        };
        global.on_play_options_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if matches!(*page.subject.borrow(), Subject::Created(_)) {
                    song_menu::play_ways(&ctx, "Play", page.songs.listed());
                } else {
                    page.open_menu(&ctx, Menu::Play);
                }
            }
        });
        global.on_columns_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let choices = page.songs.table.borrow().column_choices();
                let page = page.clone();
                song_menu::columns_menu(
                    &ctx,
                    choices,
                    Rc::new(move |ctx, choice| {
                        page.songs.table.borrow_mut().toggle_column(choice);
                        page.show(ctx);
                    }),
                );
            }
        });
        global.on_more_clicked(opens(Menu::More));
        global.on_menu_dismissed(opens(Menu::Nothing));
        global.on_dialog_cancelled(opens(Menu::Nothing));
        global.on_submenu_closed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let overlay = Overlay {
                    submenu: None,
                    ..page.overlay.get()
                };
                page.show_overlay(&ctx, overlay);
            }
        });
        global.on_submenu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |line| {
                let overlay = Overlay {
                    submenu: Some(line),
                    ..page.overlay.get()
                };
                page.show_overlay(&ctx, overlay);
            }
        });
        global.on_submenu_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| page.pick_target(&ctx, row_of(choice))
        });
        let asks = |dialog: PlaylistDialog| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.ask(&ctx, dialog)
        };
        global.on_rename_clicked(asks(PlaylistDialog::Rename));
        global.on_delete_clicked(asks(PlaylistDialog::Delete));
        global.on_dialog_confirmed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.confirm(&ctx)
        });
        global.on_download_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.keep(&ctx)
        });
        global.on_play_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.songs.play_from(&ctx, 0)
        });
        let shuffles = |place: Option<QueuePlace>| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let songs = playlists::shuffled(page.songs.listed(), seed());
                page.send(&ctx, songs, place);
            }
        };
        global.on_shuffle_now_clicked(shuffles(None));
        global.on_shuffle_next_clicked(shuffles(Some(QueuePlace::Next)));
        global.on_shuffle_last_clicked(shuffles(Some(QueuePlace::Last)));
        global.on_edit_rules_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let Subject::Playlist(id) = page.subject.borrow().clone() else {
                    return;
                };
                ctx.nav.open(&ctx, Place::about(Route::SmartPlaylist, id));
            }
        });
        global.on_save_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.save(&ctx)
        });
    }

    /// Keeps the playlist's songs on this device.
    fn keep(&self, ctx: &Ctx) {
        let Some(playlist) = self.playlist.borrow().clone() else {
            return;
        };
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.add_download(Item::Playlist(playlist)).await {
                Ok(()) => ctx.show_done("Kept on this device"),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn wire_song_menu(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistPage<'_>) {
        let sends = |place: Option<QueuePlace>| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let songs = page.chosen_songs();
                page.send(&ctx, songs, place);
            }
        };
        global.on_play_now_clicked(sends(None));
        global.on_play_next_clicked(sends(Some(QueuePlace::Next)));
        global.on_add_to_queue_clicked(sends(Some(QueuePlace::Last)));
        global.on_play_from_here_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Menu::Song(row) = page.overlay.get().menu {
                    page.open_menu(&ctx, Menu::Nothing);
                    page.songs.play_from(&ctx, row);
                }
            }
        });
        global.on_download_song_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.open_menu(&ctx, Menu::Nothing);
                if let Some(song) = song {
                    keep_song(&ctx, song);
                }
            }
        });
        global.on_start_radio_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.open_menu(&ctx, Menu::Nothing);
                if let Some(song) = song {
                    ctx.player.start_radio(format!("song:{}", song.id));
                }
            }
        });
        global.on_love_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.open_menu(&ctx, Menu::Nothing);
                if let Some(song) = song {
                    let page = page.clone();
                    toggle_loved(&ctx, song, move |ctx| page.load(ctx));
                }
            }
        });
        let goes = |place_of: fn(&Child) -> Option<Place>| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Some(place) = page.menu_song().as_ref().and_then(place_of) {
                    ctx.nav.open(&ctx, place);
                }
            }
        };
        global.on_details_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.open_menu(&ctx, Menu::Nothing);
                if let Some(song) = song {
                    ctx.menus.details(&ctx, &song);
                }
            }
        });
        global.on_rate_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let song = page.menu_song();
                page.open_menu(&ctx, Menu::Nothing);
                if let Some(song) = song {
                    let page = page.clone();
                    song_menu::rate_one(&ctx, song, move |ctx| page.load(ctx));
                }
            }
        });
        global.on_tags_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let songs = page.chosen_songs();
                page.open_menu(&ctx, Menu::Nothing);
                song_menu::tags(&ctx, songs, false);
            }
        });
        global.on_go_to_album_clicked(goes(album_place));
        global.on_go_to_artist_clicked(goes(artist_place));
        global.on_remove_from_playlist_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.remove(&ctx)
        });
    }

    fn wire_selection(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistPage<'_>) {
        global.on_select_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Menu::Song(row) = page.overlay.get().menu {
                    page.open_menu(&ctx, Menu::Nothing);
                    page.toggle_selected(&ctx, row);
                }
            }
        });
        global.on_selection_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open_menu(&ctx, Menu::Selection)
        });
        global.on_selection_cleared({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.selected.borrow_mut().clear();
                page.open_menu(&ctx, Menu::Nothing);
                page.show(&ctx);
            }
        });
    }

    /// Opens a menu, or closes it when it is the one open.
    fn open_menu(&self, ctx: &Ctx, menu: Menu) {
        let menu = if self.overlay.get().menu == menu {
            Menu::Nothing
        } else {
            menu
        };
        self.show_overlay(
            ctx,
            Overlay {
                menu,
                ..Overlay::default()
            },
        );
    }

    fn ask(&self, ctx: &Ctx, dialog: PlaylistDialog) {
        if let (Some(ui), Some(playlist)) = (ctx.ui(), self.playlist.borrow().as_ref()) {
            ui.global::<PlaylistPage>()
                .set_dialog_name(playlist.playlist.name.as_str().into());
        }
        self.show_overlay(
            ctx,
            Overlay {
                dialog,
                ..Overlay::default()
            },
        );
    }

    fn toggle_selected(&self, ctx: &Ctx, row: usize) {
        if let Some(song) = self.songs.index_of(row) {
            let mut selected = self.selected.borrow_mut();
            if !selected.remove(&song) {
                selected.insert(song);
            }
        }
        self.show(ctx);
    }

    /// The song row a pressed line stands for.
    fn song_row(&self, line: i32) -> usize {
        let line = row_of(line);
        self.lines.borrow().get(line).copied().unwrap_or(usize::MAX)
    }

    fn menu_song(&self) -> Option<Child> {
        match self.overlay.get().menu {
            Menu::Song(row) => self.songs.song_at(row),
            _ => None,
        }
    }

    /// The songs the open menu is about: one song's, or the selected ones.
    fn chosen_songs(&self) -> Vec<Child> {
        if self.overlay.get().menu != Menu::Selection {
            return match self.overlay.get().menu {
                Menu::Play => self.songs.listed(),
                _ => self.menu_song().into_iter().collect(),
            };
        }
        let selected = self.selected.borrow();
        let playlist = self.playlist.borrow();
        let Some(playlist) = playlist.as_ref() else {
            return Vec::new();
        };
        selected
            .iter()
            .filter_map(|&at| playlist.entry.get(at).cloned())
            .collect()
    }

    /// Plays the songs in place of the queue, or puts them at `place` in it.
    fn send(&self, ctx: &Ctx, songs: Vec<Child>, place: Option<QueuePlace>) {
        self.open_menu(ctx, Menu::Nothing);
        match place {
            None => ctx.player.play_songs(songs, 0),
            Some(place) => {
                ctx.player.add_songs(songs, place);
                ctx.show_done("Added to the queue");
            }
        }
    }

    /// Moves the playlist, or adds the chosen songs to another, as the open submenu says.
    fn pick_target(self: &Rc<Self>, ctx: &Ctx, choice: usize) {
        let Some(target) = self.targets.borrow().get(choice).cloned() else {
            return;
        };
        if self.overlay.get().menu == Menu::More {
            let Subject::Playlist(id) = self.subject.borrow().clone() else {
                return;
            };
            self.change(ctx, move |ctx| {
                Box::pin(async move { ctx.source.move_playlist(&id, target.as_deref()).await })
            });
            return;
        }
        let songs = self.chosen_songs();
        let Some(id) = target else { return };
        self.change(ctx, move |ctx| {
            Box::pin(async move {
                ctx.source.add_to_playlist(&id, songs).await?;
                ctx.show_done("Added to the playlist");
                Ok(())
            })
        });
    }

    fn remove(self: &Rc<Self>, ctx: &Ctx) {
        let Menu::Song(row) = self.overlay.get().menu else {
            return;
        };
        let Subject::Playlist(id) = self.subject.borrow().clone() else {
            return;
        };
        let Some(at) = self.songs.index_of(row) else {
            return;
        };
        // The places of the songs after it move up.
        self.selected.borrow_mut().clear();
        self.change(ctx, move |ctx| {
            Box::pin(async move { ctx.source.remove_from_playlist(&id, at).await })
        });
    }

    fn confirm(self: &Rc<Self>, ctx: &Ctx) {
        let Subject::Playlist(id) = self.subject.borrow().clone() else {
            return;
        };
        match self.overlay.get().dialog {
            PlaylistDialog::Rename => {
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<PlaylistPage>().get_dialog_name();
                if name.trim().is_empty() {
                    return;
                }
                self.change(ctx, move |ctx| {
                    Box::pin(async move { ctx.source.rename_playlist(&id, name.trim()).await })
                });
            }
            PlaylistDialog::Delete => self.change(ctx, move |ctx| {
                Box::pin(async move {
                    ctx.source.delete_playlist(&id).await?;
                    ctx.nav.open(&ctx, Place::of(Route::Playlists));
                    Ok(())
                })
            }),
            PlaylistDialog::None | PlaylistDialog::New => {}
        }
    }

    /// Keeps a playlist made for the person in the library, once.
    fn save(self: &Rc<Self>, ctx: &Ctx) {
        let Subject::Created(name) = self.subject.borrow().clone() else {
            return;
        };
        if self.is_kept(&name) {
            return;
        }
        let songs = self.songs.listed();
        self.change(ctx, move |ctx| {
            Box::pin(async move { ctx.source.create_playlist(&name, None, songs).await })
        });
    }

    fn is_kept(&self, name: &str) -> bool {
        let organization = self.organization.borrow();
        organization.playlists.iter().any(|p| p.name == name)
    }

    /// Asks the source for a change, closes what asked for it and shows the playlist as it now is,
    /// here and in the sidebar.
    fn change(self: &Rc<Self>, ctx: &Ctx, ask: impl FnOnce(Ctx) -> Reply<'static, ()> + 'static) {
        self.show_overlay(ctx, Overlay::default());
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ask(ctx.clone()).await {
                ctx.show_error(&error.to_string());
            }
            page.sidebar.refresh(&ctx);
            page.load(&ctx);
        })
        .expect("the event loop is running when a menu line is pressed");
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let subject = page.subject.borrow().clone();
            let answer = fetch(&ctx, &subject).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((organization, playlist, songs)) => {
                    *page.organization.borrow_mut() = organization;
                    *page.playlist.borrow_mut() = playlist;
                    page.songs.set(songs);
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a playlist is asked for");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<PlaylistPage>();
        let playlist = self.playlist.borrow();
        let listed = self.songs.list("");
        let songs = self.songs.listed();
        let name = match &*self.subject.borrow() {
            Subject::Created(name) => {
                global.set_saved(self.is_kept(name));
                let banner = songs.first().and_then(|song| song.cover_art.as_deref());
                global.set_banner_art(self.covers.image(Path::new(banner.unwrap_or_default())));
                ui.global::<SharedChrome>()
                    .set_crumbs(model_of([SharedString::from(name)].into_iter()));
                name.clone()
            }
            Subject::Playlist(_) => {
                let name = playlist
                    .as_ref()
                    .map(|p| p.playlist.name.clone())
                    .unwrap_or_default();
                if !name.is_empty() {
                    let crumbs = [title(Route::Playlists), &name].map(SharedString::from);
                    ui.global::<SharedChrome>()
                        .set_crumbs(model_of(crumbs.into_iter()));
                }
                name
            }
            Subject::Nothing => String::new(),
        };
        global.set_title(name.into());
        global.set_facts(playlists::facts(&songs).into());
        global.set_covers(model_of(
            playlists::covers(&songs)
                .into_iter()
                .map(|cover| self.covers.image(Path::new(cover))),
        ));
        // Read-only is not enough: a server's playlist files are, and have no rules to edit.
        global.set_smart(
            playlist.as_ref().is_some_and(|p| {
                p.playlist.smart == Some(true) && p.playlist.smart_rules.is_some()
            }),
        );
        // As the old app: a server's playlist files are read only; a smart one is renamed and
        // deleted all the same, but its songs are picked by its rules.
        let is_smart = playlist
            .as_ref()
            .is_some_and(|p| p.playlist.smart == Some(true));
        let is_readonly = playlist
            .as_ref()
            .is_some_and(|p| p.playlist.readonly == Some(true));
        global.set_read_only(is_readonly && !is_smart);
        global.set_fixed(is_readonly || is_smart);
        global.set_columns(model_of(listed.headings.iter().map(column)));
        let selected = self.selected.borrow();
        // Works are headed only while the songs stand in the playlist's own order.
        let lines = if self.songs.table.borrow().is_sorted() {
            (0..listed.rows.len())
                .map(|row| Line::Song {
                    row,
                    movement: None,
                })
                .collect()
        } else {
            playlists::grouped(&songs)
        };
        *self.lines.borrow_mut() = lines
            .iter()
            .map(|line| match line {
                Line::Work { first, .. } => *first,
                Line::Song { row, .. } => *row,
            })
            .collect();
        global.set_songs(model_of(lines.iter().map(|line| match line {
            Line::Work {
                work,
                years,
                credits,
                performed,
                length,
                ..
            } => PlaylistSong {
                is_work: true,
                work: work.as_str().into(),
                years: years.as_str().into(),
                credits: credits.as_str().into(),
                performed: performed.as_str().into(),
                length: length.as_str().into(),
                ..Default::default()
            },
            Line::Song { row, movement } => {
                let is_selected = self
                    .songs
                    .index_of(*row)
                    .is_some_and(|at| selected.contains(&at));
                let mut line = self.line(&listed.rows[*row], is_selected);
                if let Some(movement) = movement {
                    line.title = movement.as_str().into();
                }
                line
            }
        })));
        global.set_selecting(!selected.is_empty());
        global.set_selected_count(format!("{} selected", selected.len()).into());
    }

    fn line(&self, row: &Row, is_selected: bool) -> PlaylistSong {
        PlaylistSong {
            state: if is_selected {
                RowState::Selected
            } else {
                RowState::Default
            },
            striped: row.is_striped,
            title: row.title.as_str().into(),
            cover: self.covers.image(Path::new(&row.cover)),
            loved: row.is_loved,
            cells: model_of(
                row.cells
                    .iter()
                    .map(|cell| SharedString::from(cell.as_str())),
            ),
            detail: row.detail.as_str().into(),
            length: row.length.as_str().into(),
            ..Default::default()
        }
    }

    fn show_overlay(&self, ctx: &Ctx, overlay: Overlay) {
        let menu_song = match overlay.menu {
            Menu::Song(row) => self.songs.list("").rows.into_iter().nth(row),
            _ => None,
        };
        self.overlay.set(overlay);
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<PlaylistPage>();
        if let Some(row) = menu_song {
            global.set_menu_song(self.line(&row, false));
        }
        let organization = self.organization.borrow();
        let (targets, labels): (Vec<_>, Vec<_>) = match overlay.submenu {
            Some(MOVE_LINE) if overlay.menu == Menu::More => {
                playlists::move_targets(&organization.folders, None)
            }
            Some(SONG_ADD_LINE | SELECTION_ADD_LINE) => organization
                .playlists
                .iter()
                .filter(|p| p.readonly != Some(true))
                .map(|p| (Some(p.id.clone()), p.name.clone()))
                .collect(),
            _ => Vec::new(),
        }
        .into_iter()
        .map(|(target, label)| (target, SharedString::from(label)))
        .unzip();
        *self.targets.borrow_mut() = targets;
        global.set_submenu_choices(model_of(labels.into_iter()));
        global.set_submenu_line(overlay.submenu.unwrap_or(-1));
        global.set_menu(match overlay.menu {
            Menu::Nothing => PlaylistMenu::None,
            Menu::Play => PlaylistMenu::Play,
            Menu::More => PlaylistMenu::More,
            Menu::Song(_) => PlaylistMenu::Song,
            Menu::Selection => PlaylistMenu::Selection,
        });
        global.set_dialog(overlay.dialog);
    }
}

type Fetched = (Organization, Option<PlaylistWithSongs>, Vec<Child>);

async fn fetch(ctx: &Ctx, subject: &Subject) -> Result<Fetched, SourceError> {
    let organization = ctx.source.playlist_organization().await?;
    let (playlist, songs) = match subject {
        Subject::Playlist(id) => {
            let playlist = ctx.source.playlist(id).await?;
            let songs = playlist.entry.clone();
            (Some(playlist), songs)
        }
        Subject::Created(name) => (None, ctx.source.created_songs(name).await?),
        Subject::Nothing => (None, Vec::new()),
    };
    Ok((organization, playlist, songs))
}

fn column(heading: &Heading) -> PlaylistColumn {
    PlaylistColumn {
        label: heading.label.into(),
        sort: sort_direction(heading.sorted),
        align: column_align(heading),
        width: heading.width,
    }
}

/// What shuffling is settled by.
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |since| since.as_nanos() as u64)
}
