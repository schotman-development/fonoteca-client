//! Picking in a real window: the gestures on the pages' own rows and tiles, one selection kept
//! across pages, and photographs of it.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::sample::{Sample, SamplePlayer};
use crate::next::ui::{
    ActionMenu, ActionShape, AlbumPage, AlbumsPage, AppWindow, ComposerPage, ComposersPage,
    CompositionsPage, FoldersPage, GenresPage, PickList, Route, SearchPage, Selecting,
    SharedChrome, SidebarPage, TagsPage, Touch, TracksPage,
};

const DESKTOP: (u32, u32) = (1440, 960);
const CLASSICAL_ALBUM: &str = "Overture and Two Symphonies";
const QUEUE: &str = "the queue";
/// Past the 500 ms a press is held to pick.
const HELD_MS: u64 = 700;
/// Clear of the top bar above a page and of the player bar under it.
const TOP_BAR: f32 = 60.0;
const PLAYER_BAR: f32 = 120.0;
/// The rows and tiles tried on a page before it is said to have none that can be picked.
const TRIED: usize = 20;
/// More than the 8 px a finger may slide and still pick.
const SLID: f32 = 30.0;

fn idle(ms: u64) {
    Timer::single_shot(Duration::from_millis(ms), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn settle() {
    idle(300);
}

fn desktop() -> (AppWindow, Ctx) {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    ui.window()
        .set_size(PhysicalSize::new(DESKTOP.0, DESKTOP.1));
    settle();
    (ui, ctx)
}

fn go(ui: &AppWindow, page: SidebarPage) {
    ui.global::<SharedChrome>().invoke_page_selected(page);
    settle();
}

fn open(ctx: &Ctx, place: Place) {
    ctx.nav.open(ctx, place);
    settle();
}

fn count(ui: &AppWindow) -> String {
    ui.global::<Selecting>().get_count().to_string()
}

fn clear(ui: &AppWindow) {
    ui.global::<Selecting>().invoke_cleared();
    settle();
}

/// The rows and tiles of the screen shown that lie clear of the bars, top to bottom as the
/// screen holds them.
fn pickables(ui: &AppWindow) -> Vec<ElementHandle> {
    let bottom = DESKTOP.1 as f32 - PLAYER_BAR;
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_predicate(|element| {
            let is_tile = element.type_name().is_some_and(|name| name == "MediaTile");
            let has_base = element.bases().is_some_and(|mut bases| {
                bases.any(|base| base == "RowBase" || base == "MediaTile")
            });
            is_tile || has_base
        })
        .find_all()
        .into_iter()
        .filter(|element| {
            let (at, size) = (element.absolute_position(), element.size());
            let middle = at.y + size.height / 2.0;
            size.width > 0.0 && size.height > 0.0 && middle > TOP_BAR && middle < bottom
        })
        .collect()
}

/// The queue's rows: the queue is a panel, and the page under it shows rows of its own beside it.
fn queue_rows(ui: &AppWindow) -> Vec<ElementHandle> {
    pickables(ui)
        .into_iter()
        .filter(|element| element.type_name().is_some_and(|name| name == "QueueRow"))
        .collect()
}

/// The rows and tiles a list named `name` by `every_list` shows.
fn rows_of(ui: &AppWindow, name: &str) -> Vec<ElementHandle> {
    if name == QUEUE {
        queue_rows(ui)
    } else {
        pickables(ui)
    }
}

fn middle(element: &ElementHandle) -> LogicalPosition {
    let (at, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn is_marked(element: &ElementHandle) -> bool {
    element.accessible_item_selected() == Some(true) || element.accessible_checked() == Some(true)
}

/// Presses and lets go the right button on the middle of `element`. The testing backend's own
/// click moves Slint's mock clock, which a real window's clock then runs behind.
fn right_click(ui: &AppWindow, element: &ElementHandle) {
    let (window, button, position) = (ui.window(), PointerEventButton::Right, middle(element));
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Right-clicks `candidates` in turn until one is picked, and gives its place among them; None
/// when none is.
fn right_click_the_first_pickable(ui: &AppWindow, candidates: &[ElementHandle]) -> Option<usize> {
    let before = count(ui);
    for (at, element) in candidates.iter().enumerate().take(TRIED) {
        right_click(ui, element);
        settle();
        if count(ui) != before {
            return Some(at);
        }
    }
    None
}

/// Holds a finger down on the middle of `element` for `ms`, sliding it `slide` px to the side.
fn hold(ui: &AppWindow, element: &ElementHandle, ms: u64, slide: f32) {
    let (window, button) = (ui.window(), PointerEventButton::Left);
    let from = middle(element);
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    let to = LogicalPosition::new(from.x + slide, from.y);
    if slide != 0.0 {
        idle(50);
        window.dispatch_event(WindowEvent::PointerMoved { position: to });
    }
    idle(ms);
    window.dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button,
    });
    settle();
}

/// Writes the window as a PNG to $SNAPSHOT_DIR.
fn photograph(ui: &AppWindow, name: &str) {
    let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    let size = ui.window().size();
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(size.width, size.height, pixels.as_bytes().to_vec())
        .unwrap()
        .save(directory.join(format!("{name}.png")))
        .unwrap();
}

fn open_classical_album(ui: &AppWindow) {
    go(ui, SidebarPage::Albums);
    let albums = ui.global::<AlbumsPage>();
    let index = albums
        .get_albums()
        .iter()
        .position(|album| album.title == CLASSICAL_ALBUM)
        .expect("the sample has a classical album");
    albums.invoke_album_clicked(index as i32);
    settle();
}

/// The places each kind of row and tile is on, reached as a person reaches them.
fn every_list(ui: &AppWindow, ctx: &Ctx, visit: &mut dyn FnMut(&str)) {
    for (name, page) in [
        ("Home", SidebarPage::Home),
        ("Albums", SidebarPage::Albums),
        ("Artists", SidebarPage::Artists),
        ("Composers", SidebarPage::Composers),
        ("Compositions", SidebarPage::Compositions),
        ("Tracks", SidebarPage::Tracks),
        ("Playlists", SidebarPage::Playlists),
        ("History", SidebarPage::History),
        ("Downloads", SidebarPage::Downloads),
        ("Folders", SidebarPage::Folders),
    ] {
        go(ui, page);
        visit(name);
    }
    go(ui, SidebarPage::Artists);
    ui.global::<crate::next::ui::ArtistsPage>()
        .invoke_artist_clicked(0);
    settle();
    visit("an artist");
    go(ui, SidebarPage::Composers);
    ui.global::<ComposersPage>().invoke_composer_clicked(0);
    settle();
    visit("a composer");
    ui.global::<ComposerPage>().invoke_work_clicked(0);
    settle();
    visit("a work");
    go(ui, SidebarPage::Compositions);
    ui.global::<CompositionsPage>()
        .invoke_composition_clicked(0);
    settle();
    visit("a work from Compositions");
    open(ctx, Place::about(Route::Album, "sample-0"));
    visit("an album");
    open_classical_album(ui);
    visit("a classical album");
    open(ctx, Place::about(Route::Playlist, "sample-playlist-0"));
    visit("a playlist");
    go(ui, SidebarPage::Genres);
    ui.global::<GenresPage>().invoke_genre_clicked(0);
    settle();
    visit("a genre");
    go(ui, SidebarPage::Tags);
    ui.global::<TagsPage>().invoke_entry_clicked(0);
    settle();
    visit("a tag");
    go(ui, SidebarPage::Folders);
    for _ in 0..5 {
        if ui.global::<FoldersPage>().get_showing_tracks() {
            break;
        }
        ui.global::<FoldersPage>().invoke_folder_clicked(0);
        settle();
    }
    visit("a folder's songs");
    open(ctx, Place::of(Route::Search));
    ui.global::<SearchPage>().invoke_query_edited("a".into());
    idle(800);
    visit("Search");
    open(ctx, Place::of(Route::Queue));
    visit(QUEUE);
}

#[test]
#[ignore = "needs a display"]
fn a_right_click_picks_on_every_list_and_marks_what_it_picked() {
    let (ui, ctx) = desktop();
    let mut missed = Vec::new();
    every_list(&ui, &ctx, &mut |name| {
        let Some(at) = right_click_the_first_pickable(&ui, &rows_of(&ui, name)) else {
            missed.push(format!("{name}: nothing picked"));
            return;
        };
        if count(&ui) != "1 selected" {
            missed.push(format!("{name}: {}", count(&ui)));
        }
        if !rows_of(&ui, name).get(at).is_some_and(is_marked) {
            missed.push(format!("{name}: what was picked is not marked"));
        }
        clear(&ui);
    });
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
#[ignore = "needs a display"]
fn what_is_picked_stays_picked_on_other_pages_and_back() {
    let (ui, _ctx) = desktop();
    go(&ui, SidebarPage::Albums);
    let album = right_click_the_first_pickable(&ui, &pickables(&ui)).expect("an album tile picks");
    go(&ui, SidebarPage::Artists);
    assert_eq!(
        count(&ui),
        "1 selected",
        "the album stays picked on Artists"
    );
    right_click_the_first_pickable(&ui, &pickables(&ui)).expect("an artist tile picks");
    assert_eq!(count(&ui), "2 selected");
    go(&ui, SidebarPage::Albums);
    assert!(
        is_marked(&pickables(&ui)[album]),
        "the album is still marked back on Albums"
    );
    assert_eq!(count(&ui), "2 selected");
    ui.global::<crate::next::ui::Chrome>().invoke_escape();
    settle();
    assert_eq!(count(&ui), "", "Escape lets the whole selection go");
}

#[test]
#[ignore = "needs a display"]
fn a_held_finger_picks_a_row_and_a_tile_and_a_sliding_one_does_not() {
    let (ui, _ctx) = desktop();
    ui.global::<Touch>().set_finger(true);
    go(&ui, SidebarPage::Tracks);
    let row = pickables(&ui)
        .into_iter()
        .find(|element| element.type_name().is_some_and(|name| name == "TableRow"))
        .expect("Tracks lists its songs");
    hold(&ui, &row, HELD_MS, SLID);
    assert_eq!(count(&ui), "", "a finger that slid scrolls instead");
    hold(&ui, &row, HELD_MS, 0.0);
    assert_eq!(count(&ui), "1 selected");
    clear(&ui);

    go(&ui, SidebarPage::Albums);
    let tile = pickables(&ui)
        .into_iter()
        .find(|element| element.type_name().is_some_and(|name| name == "MediaTile"))
        .expect("Albums shows tiles");
    hold(&ui, &tile, HELD_MS, 0.0);
    assert_eq!(count(&ui), "1 selected");
    assert_ne!(
        ui.global::<ActionMenu>().get_shape(),
        ActionShape::Menu,
        "holding a tile that can be picked picks it and opens no menu"
    );
}

#[test]
#[ignore = "needs a display"]
fn the_songs_shown_after_more_were_asked_for_can_be_picked_too() {
    let (ui, _ctx) = desktop();
    go(&ui, SidebarPage::Tracks);
    let tracks = ui.global::<TracksPage>();
    let before = tracks.get_tracks().row_count();
    tracks.invoke_end_neared();
    settle();
    let after = tracks.get_tracks().row_count();
    assert!(after >= before);
    let last = after as i32 - 1;
    let selecting = ui.global::<Selecting>();
    selecting.invoke_picked(PickList::Tracks, 0, last, false);
    settle();
    assert_eq!(count(&ui), "1 selected");
    assert_eq!(
        tracks.get_tracks().row_data(last as usize).unwrap().state,
        crate::next::ui::RowState::Selected
    );
}

#[test]
#[ignore = "needs a display and SNAPSHOT_DIR"]
fn a_selection_is_photographed_on_albums_an_album_tracks_and_the_queue() {
    let (ui, ctx) = desktop();
    let selecting = ui.global::<Selecting>();

    go(&ui, SidebarPage::Albums);
    selecting.invoke_picked(PickList::Albums, 0, 1, false);
    selecting.invoke_picked(PickList::Albums, 0, 3, false);
    settle();
    photograph(&ui, "selection-albums");
    clear(&ui);

    open_classical_album(&ui);
    // A symphony's heading picks its movements; the overture is picked as a track of its own.
    let entries: Vec<_> = ui.global::<AlbumPage>().get_entries().iter().collect();
    let symphony = entries
        .iter()
        .position(|entry| entry.work.starts_with("Symphony"))
        .expect("the album holds a symphony");
    selecting.invoke_picked(PickList::AlbumEntries, 0, symphony as i32, false);
    selecting.invoke_picked(PickList::AlbumEntries, 0, 0, false);
    settle();
    photograph(&ui, "selection-album-page");
    clear(&ui);

    go(&ui, SidebarPage::Tracks);
    selecting.invoke_picked(PickList::Tracks, 0, 1, false);
    selecting.invoke_picked(PickList::Tracks, 0, 4, true);
    settle();
    photograph(&ui, "selection-tracks");
    clear(&ui);

    open(&ctx, Place::of(Route::Queue));
    let first = right_click_the_first_pickable(&ui, &queue_rows(&ui)).expect("a queue row picks");
    settle();
    let rows = queue_rows(&ui);
    let second = rows
        .iter()
        .skip(first + 2)
        .find(|row| !is_marked(row))
        .expect("the queue has more rows");
    right_click(&ui, second);
    settle();
    assert_eq!(count(&ui), "2 selected");
    photograph(&ui, "selection-queue");
}
