//! Drives the small features that sit across pages: dragging a playlist into a folder, the queue
//! over the page it was opened from, and a long press on a phone's station tile.

use std::time::Duration;

use slint::{ComponentHandle, Model, PhysicalSize, Timer};

use crate::next::ui::{
    ActionMenu, ActionShape, AppWindow, Chrome, PlaylistsPage, RadioPage, Route, SharedChrome,
    SidebarPage,
};

const DESKTOP: PhysicalSize = PhysicalSize {
    width: 1440,
    height: 900,
};
const PHONE: PhysicalSize = PhysicalSize {
    width: 412,
    height: 892,
};

fn settle() {
    Timer::single_shot(Duration::from_millis(600), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn started(size: PhysicalSize) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.window().set_size(size);
    settle();
    ui
}

#[test]
#[ignore = "needs a display"]
fn a_playlist_dropped_on_a_folder_moves_into_it() {
    let ui = started(DESKTOP);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Playlists);
    settle();
    let playlists = ui.global::<PlaylistsPage>();
    let tiles = || playlists.get_entries().iter().collect::<Vec<_>>();
    let before = tiles();
    let folder = before.iter().position(|tile| tile.is_folder).unwrap();
    let loose = before.iter().position(|tile| !tile.is_folder).unwrap();
    let (moved, folder_title) = (before[loose].title.clone(), before[folder].title.clone());
    let detail_before = before[folder].detail.clone();

    // A folder dropped on a playlist, and a playlist on a playlist, move nothing.
    playlists.invoke_entry_dropped(folder as i32, loose as i32);
    settle();
    assert_eq!(tiles().len(), before.len());

    playlists.invoke_entry_dropped(loose as i32, folder as i32);
    settle();
    let after = tiles();
    assert!(
        after.iter().all(|tile| tile.title != moved),
        "{moved} left the top level"
    );
    let folder_now = after
        .iter()
        .find(|tile| tile.title == folder_title)
        .unwrap();
    assert_ne!(folder_now.detail, detail_before, "the folder counts it");
    playlists.invoke_entry_clicked(
        after
            .iter()
            .position(|tile| tile.title == folder_title)
            .unwrap() as i32,
    );
    settle();
    assert!(
        playlists
            .get_entries()
            .iter()
            .any(|tile| tile.title == moved),
        "{moved} is in the folder"
    );
}

#[test]
#[ignore = "needs a display"]
fn the_queue_keeps_the_page_it_was_opened_from_under_it() {
    let ui = started(DESKTOP);
    let (chrome, shared) = (ui.global::<Chrome>(), ui.global::<SharedChrome>());
    shared.invoke_player_opened();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);

    shared.invoke_queue_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::Queue);
    assert_eq!(
        chrome.get_page(),
        Route::NowPlaying,
        "now playing stays under"
    );
    shared.invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    assert_eq!(chrome.get_page(), Route::NowPlaying);

    // Output devices, then the queue in their place, then back to them: now playing stays under.
    shared.invoke_output_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::OutputDevices);
    assert_eq!(chrome.get_page(), Route::NowPlaying);
    shared.invoke_queue_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::Queue);
    assert_eq!(chrome.get_page(), Route::NowPlaying);
    shared.invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::OutputDevices);
    assert_eq!(chrome.get_page(), Route::NowPlaying);
    shared.invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    assert_eq!(chrome.get_page(), Route::NowPlaying);
}

#[test]
#[ignore = "needs a display"]
fn a_long_press_on_a_phones_station_opens_its_menu() {
    *crate::zone::TESTS.lock().unwrap() = "Europe/Amsterdam".into();
    let ui = started(PHONE);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Radio);
    settle();
    // What a held press on a tile sends.
    ui.global::<RadioPage>()
        .invoke_station_menu_clicked(1, 0, 200.0, 300.0);
    settle();
    let menu = ui.global::<ActionMenu>();
    assert_ne!(menu.get_shape(), ActionShape::None);
    assert!(menu.get_lines().iter().any(|line| line.label == "Play"));
    assert!(
        menu.get_lines()
            .iter()
            .any(|line| line.label == "Save to my stations")
    );
    ui.global::<Chrome>().invoke_escape();
    settle();
    assert_eq!(menu.get_shape(), ActionShape::None);
}
