//! Playlists: the playlists and folders of one level as tiles, with their menus and dialogs.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, SharedString};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::QueuePlace;
use crate::next::route::{Place, title};
use crate::next::source::playlists::Organization;
use crate::next::source::{Reply, SourceError};
use crate::next::ui::{
    AppWindow, PlaylistDialog, PlaylistsMenu, PlaylistsPage, Route, SharedChrome, TileSummary,
};
use crate::next::view::playlists::{self, Entry};

/// The lines of the menus that open a submenu, counted from 0.
const FOLDER_MOVE_LINE: i32 = 4;
const TILE_MOVE_LINE: i32 = 3;

pub struct Playlists {
    page: Rc<Page>,
}

impl Playlists {
    pub fn new(sidebar: Rc<Sidebar>) -> Self {
        Self {
            page: Rc::new(Page {
                sidebar,
                organization: RefCell::default(),
                folder: RefCell::default(),
                entries: RefCell::default(),
                menu: RefCell::default(),
                targets: RefCell::default(),
                covers: Covers::default(),
                generation: Cell::default(),
            }),
        }
    }
}

#[derive(Clone, PartialEq, Default)]
enum Overlay {
    #[default]
    Nothing,
    /// The menu of the title's button.
    Title {
        is_moving: bool,
    },
    /// The menu of the tile at a place on the window.
    Tile {
        entry: usize,
        x: f32,
        y: f32,
        is_moving: bool,
    },
    NewPlaylist,
    DeleteFolder,
}

impl Overlay {
    /// What closing the topmost popup leaves.
    fn closed(&self) -> Self {
        match *self {
            Overlay::Title { is_moving: true } => Overlay::Title { is_moving: false },
            Overlay::Tile {
                entry,
                x,
                y,
                is_moving: true,
            } => Overlay::Tile {
                entry,
                x,
                y,
                is_moving: false,
            },
            _ => Overlay::Nothing,
        }
    }

    /// What pressing a line with a submenu leaves.
    fn moving(&self) -> Self {
        match *self {
            Overlay::Title { .. } => Overlay::Title { is_moving: true },
            Overlay::Tile { entry, x, y, .. } => Overlay::Tile {
                entry,
                x,
                y,
                is_moving: true,
            },
            _ => Overlay::Nothing,
        }
    }
}

struct Page {
    sidebar: Rc<Sidebar>,
    organization: RefCell<Organization>,
    /// The folder that is open; none at the top.
    folder: RefCell<Option<String>>,
    entries: RefCell<Vec<Entry>>,
    menu: RefCell<Overlay>,
    /// Where each choice of the open submenu leads.
    targets: RefCell<Vec<Option<String>>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for Playlists {
    fn routes(&self) -> &'static [Route] {
        &[Route::Playlists]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<PlaylistsPage>();
        self.page.wire_tiles(ctx, &global);
        self.page.wire_menu(ctx, &global);
        self.page.wire_changes(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        *self.page.folder.borrow_mut() = place.subject.clone();
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.show_overlay(ctx, Overlay::Nothing);
    }

    fn crumb_place(&self, index: usize) -> Option<Place> {
        let organization = self.page.organization.borrow();
        let folder = self.page.folder.borrow();
        let path = playlists::path(&organization.folders, folder.as_deref()?);
        Some(match index.checked_sub(1) {
            None => Place::of(Route::Playlists),
            Some(at) => Place::about(Route::Playlists, path.get(at)?.id.clone()),
        })
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let overlay = self.page.menu.borrow().clone();
        if overlay == Overlay::Nothing {
            return false;
        }
        self.page.show_overlay(ctx, overlay.closed());
        true
    }
}

impl Page {
    fn wire_tiles(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistsPage<'_>) {
        global.on_entry_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index| {
                let entry = page.entries.borrow().get(row_of(index)).map(|entry| {
                    let route = if entry.is_folder {
                        Route::Playlists
                    } else {
                        Route::Playlist
                    };
                    Place::about(route, entry.id.clone())
                });
                if let Some(place) = entry {
                    ctx.nav.open(&ctx, place);
                }
            }
        });
        global.on_entry_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index, x, y| {
                let overlay = Overlay::Tile {
                    entry: row_of(index),
                    x,
                    y,
                    is_moving: false,
                };
                page.show_overlay(&ctx, overlay);
            }
        });
        global.on_more_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let next = match *page.menu.borrow() {
                    Overlay::Title { .. } => Overlay::Nothing,
                    _ => Overlay::Title { is_moving: false },
                };
                page.show_overlay(&ctx, next);
            }
        });
    }

    fn wire_menu(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistsPage<'_>) {
        let steps = |next: fn(&Overlay) -> Overlay| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let overlay = next(&page.menu.borrow());
                page.show_overlay(&ctx, overlay);
            }
        };
        global.on_menu_dismissed(steps(|_| Overlay::Nothing));
        global.on_dialog_cancelled(steps(|_| Overlay::Nothing));
        global.on_submenu_closed(steps(Overlay::closed));
        let submenu = steps(Overlay::moving);
        global.on_submenu_clicked(move |_line| submenu());
        global.on_new_playlist_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Some(ui) = ctx.ui() {
                    ui.global::<PlaylistsPage>().set_dialog_name("".into());
                }
                page.show_overlay(&ctx, Overlay::NewPlaylist);
            }
        });
        global.on_delete_clicked(steps(|_| Overlay::DeleteFolder));
        global.on_new_smart_playlist_clicked({
            let ctx = ctx.clone();
            move || ctx.nav.open(&ctx, Place::of(Route::SmartPlaylist))
        });
    }

    fn wire_changes(self: &Rc<Self>, ctx: &Ctx, global: &PlaylistsPage<'_>) {
        let plays = |place: Option<QueuePlace>| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.play_tile(&ctx, place)
        };
        global.on_play_now_clicked(plays(None));
        global.on_play_next_clicked(plays(Some(QueuePlace::Next)));
        global.on_add_to_queue_clicked(plays(Some(QueuePlace::Last)));
        global.on_submenu_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| page.move_to(&ctx, row_of(choice))
        });
        global.on_dialog_confirmed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.confirm(&ctx)
        });
    }

    /// The entry whose menu is open.
    fn menu_entry(&self) -> Option<(String, bool)> {
        let Overlay::Tile { entry, .. } = *self.menu.borrow() else {
            return None;
        };
        let entries = self.entries.borrow();
        entries
            .get(entry)
            .map(|entry| (entry.id.clone(), entry.is_folder))
    }

    /// Plays the playlist of the open menu, or every playlist of its folder, in place of the queue
    /// when no `place` in it is given.
    fn play_tile(self: &Rc<Self>, ctx: &Ctx, place: Option<QueuePlace>) {
        let Some((id, is_folder)) = self.menu_entry() else {
            return;
        };
        self.show_overlay(ctx, Overlay::Nothing);
        let ids: Vec<String> = if is_folder {
            let organization = self.organization.borrow();
            organization
                .playlists
                .iter()
                .filter(|p| playlists::is_below(p, &organization.folders, &id))
                .map(|p| p.id.clone())
                .collect()
        } else {
            vec![id]
        };
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match songs_of(&ctx, &ids).await {
                Ok(songs) => match place {
                    None => ctx.player.play_songs(songs, 0),
                    Some(place) => {
                        ctx.player.add_songs(songs, place);
                        ctx.show_done("Added to the queue");
                    }
                },
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a menu line is pressed");
    }

    /// Moves what the open menu is about to the folder chosen in its submenu.
    fn move_to(self: &Rc<Self>, ctx: &Ctx, choice: usize) {
        let Some(target) = self.targets.borrow().get(choice).cloned() else {
            return;
        };
        let moved = match *self.menu.borrow() {
            Overlay::Title { .. } => self.folder.borrow().clone().map(|id| (id, true)),
            _ => self.menu_entry(),
        };
        let Some((id, is_folder)) = moved else { return };
        self.change(ctx, move |ctx| {
            Box::pin(async move {
                let target = target.as_deref();
                if is_folder {
                    ctx.source.move_playlist_folder(&id, target).await
                } else {
                    ctx.source.move_playlist(&id, target).await
                }
            })
        });
    }

    fn confirm(self: &Rc<Self>, ctx: &Ctx) {
        let overlay = self.menu.borrow().clone();
        let folder = self.folder.borrow().clone();
        match overlay {
            Overlay::NewPlaylist => {
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<PlaylistsPage>().get_dialog_name();
                if name.trim().is_empty() {
                    return;
                }
                self.change(ctx, move |ctx| {
                    Box::pin(async move {
                        ctx.source
                            .create_playlist(name.trim(), folder.as_deref(), Vec::new())
                            .await
                    })
                });
            }
            Overlay::DeleteFolder => {
                let Some(folder) = folder else { return };
                self.change(ctx, move |ctx| {
                    Box::pin(async move {
                        ctx.source.delete_playlist_folder(&folder).await?;
                        ctx.nav.open(&ctx, Place::of(Route::Playlists));
                        Ok(())
                    })
                });
            }
            Overlay::Nothing | Overlay::Title { .. } | Overlay::Tile { .. } => {}
        }
    }

    /// Asks the source for a change, closes what asked for it and shows the playlists as they now
    /// are, here and in the sidebar.
    fn change(self: &Rc<Self>, ctx: &Ctx, ask: impl FnOnce(Ctx) -> Reply<'static, ()> + 'static) {
        self.show_overlay(ctx, Overlay::Nothing);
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
            let answer = ctx.source.playlist_organization().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(organization) => {
                    *page.organization.borrow_mut() = organization;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when playlists are asked for");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<PlaylistsPage>();
        let organization = self.organization.borrow();
        let folder = self.folder.borrow();
        let folder = folder.as_deref();

        let entries = playlists::entries(&organization.playlists, &organization.folders, folder);
        global.set_entries(model_of(entries.iter().map(|entry| self.tile(entry))));
        *self.entries.borrow_mut() = entries;

        let path = folder
            .map(|id| playlists::path(&organization.folders, id))
            .unwrap_or_default();
        let names = path.iter().map(|folder| folder.name.as_str());
        let name = names.clone().next_back();
        global.set_title(name.unwrap_or(title(Route::Playlists)).into());
        let crumbs = [title(Route::Playlists)]
            .into_iter()
            .chain(names)
            .map(SharedString::from);
        ui.global::<SharedChrome>().set_crumbs(model_of(crumbs));
    }

    fn tile(&self, entry: &Entry) -> TileSummary {
        TileSummary {
            is_folder: entry.is_folder,
            title: entry.title.as_str().into(),
            detail: entry.detail.as_str().into(),
            cover: self.covers.image(Path::new(&entry.cover)),
            ..Default::default()
        }
    }

    fn show_overlay(&self, ctx: &Ctx, overlay: Overlay) {
        *self.menu.borrow_mut() = overlay.clone();
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<PlaylistsPage>();
        let organization = self.organization.borrow();
        let folder = self.folder.borrow();

        global.set_dialog(match overlay {
            Overlay::NewPlaylist => PlaylistDialog::New,
            Overlay::DeleteFolder => PlaylistDialog::Delete,
            _ => PlaylistDialog::None,
        });
        let folder_name = folder
            .as_deref()
            .and_then(|id| organization.folders.iter().find(|f| f.id == id))
            .map(|folder| folder.name.as_str())
            .unwrap_or_default();
        global.set_dialog_subject(folder_name.into());
        global.set_menu(match overlay {
            Overlay::Title { .. } if folder.is_some() => PlaylistsMenu::Folder,
            Overlay::Title { .. } => PlaylistsMenu::New,
            Overlay::Tile { .. } => PlaylistsMenu::Tile,
            _ => PlaylistsMenu::None,
        });
        let (line, moved) = match overlay {
            Overlay::Title { is_moving: true } => (FOLDER_MOVE_LINE, folder.clone()),
            Overlay::Tile {
                entry,
                is_moving: true,
                ..
            } => {
                let entries = self.entries.borrow();
                let folder = entries.get(entry).filter(|entry| entry.is_folder);
                (TILE_MOVE_LINE, folder.map(|entry| entry.id.clone()))
            }
            _ => (-1, None),
        };
        global.set_submenu_line(line);
        let (targets, labels): (Vec<_>, Vec<_>) =
            playlists::move_targets(&organization.folders, moved.as_deref())
                .into_iter()
                .map(|(target, label)| (target, SharedString::from(label)))
                .unzip();
        *self.targets.borrow_mut() = targets;
        global.set_submenu_choices(model_of(labels.into_iter()));
        match overlay {
            Overlay::Tile { entry, x, y, .. } => {
                global.set_menu_x(x);
                global.set_menu_y(y);
                if let Some(entry) = self.entries.borrow().get(entry) {
                    global.set_menu_tile(self.tile(entry));
                }
            }
            // Below zero: the title's button says nothing about where it is.
            _ => global.set_menu_x(-1.0),
        }
    }
}

/// The songs of the playlists, one after the other.
async fn songs_of(ctx: &Ctx, ids: &[String]) -> Result<Vec<Child>, SourceError> {
    let mut songs = Vec::new();
    for id in ids {
        songs.extend(ctx.source.playlist(id).await?.entry);
    }
    Ok(songs)
}
