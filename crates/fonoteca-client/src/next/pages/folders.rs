//! Folders: the library as the folders it is stored in, down to the songs of an album's folder.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, SharedString};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::songs::{Songs, table_column, toggle_loved, track_line};
use crate::next::pages::shared::tile::Covers;
use crate::next::pages::shared::{model_of, row_state};
use crate::next::route::{Place, title};
use crate::next::selection::Pick;
use crate::next::song_menu::{self, About};
use crate::next::source::folders::{Listing, MusicFolder};
use crate::next::ui::{AppWindow, FolderLine, FoldersPage, PickList, Route, SharedChrome};
use crate::next::view::folders;

pub struct Folders {
    page: Rc<Page>,
}

impl Folders {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    listing: RefCell<Listing>,
    /// The id of the folder open; empty at the root.
    folder: RefCell<String>,
    shown: RefCell<Vec<MusicFolder>>,
    songs: Songs,
    filter: RefCell<String>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for Folders {
    fn routes(&self) -> &'static [Route] {
        &[Route::Folders]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<FoldersPage>();
        self.page.wire_table(ctx, &global);
        global.on_folder_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let folder = page.shown.borrow().get(row_of(row)).cloned();
                if let Some(folder) = folder {
                    ctx.nav.open(&ctx, Place::about(Route::Folders, folder.id));
                }
            }
        });
        global.on_play_more_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || {
                page.with_folder_songs(&ctx, None, |ctx, songs| {
                    song_menu::play_ways(ctx, "Play", songs);
                })
            }
        });
        global.on_folder_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                let Some(folder) = page.shown.borrow().get(row_of(row)).cloned() else {
                    return;
                };
                page.with_folder_songs(&ctx, Some(folder.id), move |ctx, songs| {
                    song_menu::open(
                        ctx,
                        About {
                            songs,
                            title: folder.name,
                            offers_play: true,
                            ..About::default()
                        },
                    );
                });
            }
        });
        global.on_track_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |row| {
                if let Some(song) = page.songs.song_at(row_of(row)) {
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
        global.on_columns_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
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
        global.on_play_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.play_all(&ctx)
        });
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        *self.page.folder.borrow_mut() = place.subject.clone().unwrap_or_default();
        self.page.load(ctx);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.filter.borrow_mut().clear();
        self.page.songs.table.borrow_mut().unsort();
        self.page.songs.set(Vec::new());
        self.page.listing.take();
        self.page.show(ctx);
    }

    fn crumb_place(&self, index: usize) -> Option<Place> {
        Some(match index.checked_sub(1) {
            None => Place::of(Route::Folders),
            Some(at) => {
                let folder = self.page.listing.borrow().path.get(at)?.id.clone();
                Place::about(Route::Folders, folder)
            }
        })
    }
}

impl Page {
    fn wire_table(self: &Rc<Self>, ctx: &Ctx, global: &FoldersPage<'_>) {
        global.on_resized({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |width| {
                page.songs.table.borrow_mut().set_page_width(width);
                page.show(&ctx);
            }
        });
        global.on_filter_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| {
                *page.filter.borrow_mut() = text.into();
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
        global.on_track_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| page.songs.play_from(&ctx, row_of(row))
        });
        global.on_heart_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(song) = page.songs.song_at(row_of(row)) {
                    let page = page.clone();
                    toggle_loved(&ctx, song, move |ctx| page.load(ctx));
                }
            }
        });
    }

    /// Plays everything under the folder that is open.
    fn play_all(self: &Rc<Self>, ctx: &Ctx) {
        self.with_folder_songs(ctx, None, |ctx, songs| ctx.player.play_songs(songs, 0));
    }

    /// Hands `act` every song under the folder with `id`, or under the one that is open.
    fn with_folder_songs(
        self: &Rc<Self>,
        ctx: &Ctx,
        id: Option<String>,
        act: impl FnOnce(&Ctx, Vec<Child>) + 'static,
    ) {
        let folder = id.unwrap_or_else(|| self.folder.borrow().clone());
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.folder_songs(&folder).await {
                Ok(songs) => act(&ctx, songs),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let folder = page.folder.borrow().clone();
            let answer = ctx.source.folder(&folder).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(listing) => {
                    page.songs.set(listing.songs.clone());
                    *page.listing.borrow_mut() = listing;
                    page.show(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a folder is asked for");
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<FoldersPage>();
        let listing = self.listing.borrow();
        let filter = self.filter.borrow();
        let shown = folders::passing(&listing.folders, &filter);
        let picks = shown
            .iter()
            .map(|folder| vec![Pick::Folder(folder.id.clone())])
            .collect();
        let marks = ctx
            .selection
            .borrow_mut()
            .marks(PickList::Folders, 0, picks);
        global.set_folders(model_of(shown.iter().zip(marks).enumerate().map(
            |(place, (folder, selected))| FolderLine {
                name: folder.name.as_str().into(),
                state: row_state(selected),
                striped: place % 2 == 1,
            },
        )));
        *self.shown.borrow_mut() = shown;
        let listed = self.songs.list(&filter);
        let marks = self.songs.marks(ctx, PickList::FolderTracks, &listed);
        global.set_showing_tracks(!listing.songs.is_empty());
        global.set_columns(model_of(listed.headings.iter().map(table_column)));
        global.set_tracks(model_of(
            listed
                .rows
                .iter()
                .zip(marks)
                .map(|(row, selected)| track_line(row, &self.covers, selected)),
        ));
        global.set_filter_text(filter.as_str().into());
        let names = listing.path.iter().map(|folder| folder.name.as_str());
        let name = names.clone().next_back();
        global.set_title(name.unwrap_or(title(Route::Folders)).into());
        // The root has only the first crumb to show, as the design draws it.
        let crumbs: Vec<SharedString> = if listing.path.is_empty() {
            Vec::new()
        } else {
            [title(Route::Folders)]
                .into_iter()
                .chain(names)
                .map(SharedString::from)
                .collect()
        };
        ui.global::<SharedChrome>()
            .set_crumbs(model_of(crumbs.into_iter()));
    }
}
