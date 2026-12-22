//! Downloads: what is kept on this device, playing a kept song and letting go of one.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::row_state;
use crate::next::pages::shared::tile::Covers;
use crate::next::route::Place;
use crate::next::selection::Pick;
use crate::next::ui::{AppWindow, DownloadedSong, DownloadsPage, PickList, Route, TileSummary};
use crate::next::view::downloads::{self, Shelves};
use crate::offline::Item;

pub struct Downloads {
    page: Rc<Page>,
}

impl Downloads {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    items: RefCell<Vec<Item>>,
    shelves: RefCell<Shelves>,
    /// The link of what the person is asked about removing, while they are.
    asked: RefCell<Option<String>>,
    tiles: Rc<VecModel<TileSummary>>,
    songs: Rc<VecModel<DownloadedSong>>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Downloads {
    fn routes(&self) -> &'static [Route] {
        &[Route::Downloads]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let downloads = ui.global::<DownloadsPage>();
        downloads.set_albums(ModelRc::from(self.page.tiles.clone()));
        downloads.set_songs(ModelRc::from(self.page.songs.clone()));
        downloads.on_album_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let place = page
                    .shelves
                    .borrow()
                    .tiles
                    .get(row_of(index))
                    .map(|tile| tile.place.clone());
                if let Some(place) = place {
                    ctx.nav.open(&ctx, place);
                }
            }
        });
        downloads.on_song_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| page.play_from(&ctx, row_of(index))
        });
        downloads.on_album_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let link = page
                    .shelves
                    .borrow()
                    .tiles
                    .get(row_of(index))
                    .map(|tile| tile.link.clone());
                if link.is_some() {
                    page.ask(&ctx, link);
                }
            }
        });
        downloads.on_song_heart_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| page.toggle_loved(&ctx, row_of(index))
        });
        downloads.on_song_menu_clicked({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move |index| {
                let link = page
                    .shelves
                    .borrow()
                    .songs
                    .get(row_of(index))
                    .map(|song| song.link.clone());
                if link.is_some() {
                    page.ask(&ctx, link);
                }
            }
        });
        downloads.on_removal_confirmed({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.remove_asked(&ctx)
        });
        downloads.on_removal_cancelled({
            let (page, ctx) = (self.page.clone(), ctx.clone());
            move || page.ask(&ctx, None)
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.ask(ctx, None);
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.draw(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let is_asking = self.page.asked.borrow().is_some();
        if is_asking {
            self.page.ask(ctx, None);
        }
        is_asking
    }
}

/// What a kept tile stands for in the selection: its album or playlist.
fn pick_of(place: &Place) -> Vec<Pick> {
    let Some(id) = place.subject.clone() else {
        return Vec::new();
    };
    match place.route {
        Route::Album | Route::ClassicalAlbum => vec![Pick::Album(id)],
        Route::Playlist => vec![Pick::Playlist(id)],
        _ => Vec::new(),
    }
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Page {
    fn load(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = ctx.source.downloads().await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok(items) => page.show(&ctx, items),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when downloads are asked for");
    }

    fn show(&self, ctx: &Ctx, items: Vec<Item>) {
        *self.shelves.borrow_mut() = downloads::build(&items);
        *self.items.borrow_mut() = items;
        self.draw(ctx);
    }

    fn draw(&self, ctx: &Ctx) {
        let shelves = self.shelves.borrow();
        let albums = shelves
            .tiles
            .iter()
            .map(|tile| pick_of(&tile.place))
            .collect();
        let songs = shelves
            .songs
            .iter()
            .map(|kept| vec![Pick::song(&kept.song)])
            .collect();
        let (album_marks, song_marks) = {
            let mut selection = ctx.selection.borrow_mut();
            (
                selection.marks(PickList::DownloadsAlbums, 0, albums),
                selection.marks(PickList::DownloadsSongs, 0, songs),
            )
        };
        self.tiles.set_vec(
            shelves
                .tiles
                .iter()
                .zip(album_marks)
                .map(|(tile, selected)| TileSummary {
                    selected,
                    ..self
                        .covers
                        .tile(&tile.title, &tile.detail, Path::new(&tile.cover))
                })
                .collect::<Vec<_>>(),
        );
        self.songs.set_vec(
            shelves
                .songs
                .iter()
                .zip(song_marks)
                .map(|(song, selected)| DownloadedSong {
                    state: row_state(selected),
                    title: song.title.as_str().into(),
                    artist: song.artist.as_str().into(),
                    length: song.length.as_str().into(),
                    cover: self.covers.image(Path::new(&song.cover)),
                    loved: song.song.starred.is_some(),
                })
                .collect::<Vec<_>>(),
        );
    }

    /// Plays the kept songs, starting with the one pressed.
    fn play_from(&self, ctx: &Ctx, row: usize) {
        let songs: Vec<_> = self
            .shelves
            .borrow()
            .songs
            .iter()
            .map(|kept| kept.song.clone())
            .collect();
        if row < songs.len() {
            ctx.player.play_songs(songs, row);
        }
    }

    fn toggle_loved(self: &Rc<Self>, ctx: &Ctx, row: usize) {
        let song = self
            .shelves
            .borrow()
            .songs
            .get(row)
            .map(|kept| kept.song.clone());
        let Some(song) = song else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let loved = song.starred.is_none();
            if let Err(error) = ctx.source.set_loved(&song.id, loved).await {
                ctx.show_error(&error.to_string());
            }
            page.load(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }

    /// Asks about removing what is at `link`, or takes the question away.
    fn ask(&self, ctx: &Ctx, link: Option<String>) {
        let question = link.as_ref().and_then(|link| {
            let items = self.items.borrow();
            let item = items.iter().find(|item| item.link() == *link)?;
            Some(downloads::removal_question(item))
        });
        *self.asked.borrow_mut() = link;
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<DownloadsPage>();
        page.set_asking_removal(question.is_some());
        if let Some(question) = question {
            page.set_removal_title(question.title.into());
            page.set_removal_note(question.note.into());
        }
    }

    fn remove_asked(self: &Rc<Self>, ctx: &Ctx) {
        let link = self.asked.borrow().clone();
        self.ask(ctx, None);
        let Some(link) = link else { return };
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ctx.source.remove_download(&link).await {
                ctx.show_error(&format!("Not all of it was removed: {error}"));
            }
            // A removal that failed may still have let go of a part.
            page.load(&ctx);
        })
        .expect("the event loop is running when a button is pressed");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use slint::{Model, PhysicalSize, Timer};

    use super::*;
    use crate::next::ui::{Chrome, SharedChrome, SidebarPage};

    const DESKTOP: (u32, u32) = (1440, 960);
    const PHONE: (u32, u32) = (412, 915);

    fn let_the_window_settle() {
        Timer::single_shot(Duration::from_millis(300), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
    }

    fn photograph(ui: &AppWindow, name: &str) {
        let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
        for (form_name, (width, height)) in [("desktop", DESKTOP), ("phone", PHONE)] {
            ui.window().set_size(PhysicalSize::new(width, height));
            let_the_window_settle();
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(directory.join(format!("{name}-{form_name}.png")))
                .unwrap();
        }
    }

    /// Drives the page through its globals, as the screen would, and photographs each state.
    #[test]
    #[ignore = "needs a display"]
    fn downloads_open_play_and_remove() {
        let ui = AppWindow::new().unwrap();
        crate::next::start(&ui);
        ui.show().unwrap();
        let chrome = ui.global::<Chrome>();
        let downloads = ui.global::<DownloadsPage>();
        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Downloads);
        let_the_window_settle();
        assert_eq!(downloads.get_albums().row_count(), 4);
        assert_eq!(downloads.get_songs().row_count(), 3);
        photograph(&ui, "downloads");

        downloads.invoke_song_clicked(1);
        let_the_window_settle();
        let playing = chrome.get_playing_track();
        assert!(playing.is_playing);
        assert_eq!(
            playing.title,
            downloads.get_songs().row_data(1).unwrap().title
        );

        downloads.invoke_song_heart_clicked(0);
        let_the_window_settle();
        assert!(downloads.get_songs().row_data(0).unwrap().loved);
        downloads.invoke_song_heart_clicked(0);
        let_the_window_settle();
        assert!(!downloads.get_songs().row_data(0).unwrap().loved);

        downloads.invoke_song_menu_clicked(0);
        assert!(downloads.get_asking_removal());
        photograph(&ui, "downloads-remove");
        chrome.invoke_escape();
        assert!(!downloads.get_asking_removal());
        assert_eq!(chrome.get_route(), Route::Downloads);

        downloads.invoke_song_menu_clicked(0);
        downloads.invoke_removal_cancelled();
        downloads.invoke_removal_confirmed();
        let_the_window_settle();
        assert_eq!(downloads.get_songs().row_count(), 3, "nothing was asked");

        downloads.invoke_song_menu_clicked(0);
        downloads.invoke_removal_confirmed();
        let_the_window_settle();
        assert_eq!(downloads.get_songs().row_count(), 2);

        downloads.invoke_song_menu_clicked(0);
        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Albums);
        let_the_window_settle();
        assert!(
            !downloads.get_asking_removal(),
            "leaving takes the question away"
        );

        ui.global::<SharedChrome>().invoke_back();
        let_the_window_settle();
        downloads.invoke_album_clicked(0);
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::Album);
        assert_eq!(chrome.get_subject().as_str(), "sample-0");

        ui.global::<SharedChrome>().invoke_back();
        let_the_window_settle();
        downloads.invoke_album_menu_clicked(0);
        assert!(downloads.get_asking_removal());
        downloads.invoke_removal_confirmed();
        let_the_window_settle();
        assert_eq!(downloads.get_albums().row_count(), 3);

        while downloads.get_songs().row_count() > 0 {
            downloads.invoke_song_menu_clicked(0);
            downloads.invoke_removal_confirmed();
            let_the_window_settle();
        }
        chrome.set_toast_message("Not all of it was removed: the disk is read-only".into());
        chrome.set_toast_meaning(crate::next::ui::ToastMeaning::Error);
        photograph(&ui, "downloads-toast-error");
        chrome.set_toast_meaning(crate::next::ui::ToastMeaning::Done);
        chrome.set_toast_message("Download removed".into());
        photograph(&ui, "downloads-toast-done");
    }

    #[test]
    #[ignore = "needs a display"]
    fn downloads_with_nothing_kept() {
        let ui = AppWindow::new().unwrap();
        crate::next::start(&ui);
        ui.show().unwrap();
        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Downloads);
        let_the_window_settle();
        let empty = ui.global::<DownloadsPage>();
        empty.set_albums(ModelRc::default());
        empty.set_songs(ModelRc::default());
        photograph(&ui, "downloads-empty");
    }
}
