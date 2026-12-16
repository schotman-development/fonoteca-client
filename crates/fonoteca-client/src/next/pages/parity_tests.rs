//! What the old app can do and the first cut of the new screens could not.

use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    ActionMenu, AlbumMenu, AlbumPage, AlbumsPage, AppWindow, ArtistsPage, Chrome, ComposersPage,
    CompositionsPage, PlaylistPage, Route, SharedChrome, SidebarPage, TracksMenu, TracksPage,
};

const DESKTOP: PhysicalSize = PhysicalSize {
    width: 1440,
    height: 900,
};
/// Longer than the bars wait between two looks at the player.
const SETTLE: Duration = Duration::from_millis(600);

fn settle() {
    Timer::single_shot(SETTLE, || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn open_app() -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.window().set_size(DESKTOP);
    settle();
    ui
}

fn click(ui: &AppWindow, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    let window = ui.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

/// Writes the window as a PNG to $SNAPSHOT_DIR, where one is set.
fn photograph(ui: &AppWindow, name: &str) {
    let Ok(directory) = std::env::var("SNAPSHOT_DIR") else {
        return;
    };
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(DESKTOP.width, DESKTOP.height, pixels.as_bytes().to_vec())
        .unwrap()
        .save(std::path::Path::new(&directory).join(format!("{name}.png")))
        .unwrap();
}

#[test]
#[ignore = "needs a display"]
fn the_volume_slider_sets_the_volume_and_ends_a_mute() {
    let ui = open_app();
    let chrome = ui.global::<Chrome>();
    let shared = ui.global::<SharedChrome>();
    shared.invoke_play_pause();
    shared.invoke_volume_picked(35);
    assert_eq!(chrome.get_playing_track().volume_percent, 35);
    assert_eq!(chrome.get_playing_track().volume_label, "35%");
    settle();
    // The button of the bar opens the slider's panel over it.
    let button = ElementHandle::find_by_accessible_label(&ui, "35%")
        .next()
        .expect("the bar has a volume button");
    let (at, size) = (button.absolute_position(), button.size());
    click(
        &ui,
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
    );
    photograph(&ui, "volume-panel");
    shared.invoke_volume_clicked();
    assert!(chrome.get_playing_track().volume_muted);
    shared.invoke_volume_picked(500);
    assert!(!chrome.get_playing_track().volume_muted);
    assert_eq!(chrome.get_playing_track().volume_percent, 100);
}

#[test]
#[ignore = "needs a display"]
fn an_album_tile_menu_plays_queues_and_starts_a_radio() {
    let ui = open_app();
    let chrome = ui.global::<Chrome>();
    let albums = ui.global::<AlbumsPage>();

    albums.invoke_tile_menu_clicked(0, Default::default(), Default::default());
    assert!(albums.get_tile_menu_open());
    let title = albums.get_tile_menu_title();
    albums.invoke_tile_menu_picked(0);
    settle();
    assert!(!albums.get_tile_menu_open());
    assert_eq!(chrome.get_route(), Route::Albums);
    assert!(chrome.get_playing_track().is_playing);
    assert!(!title.is_empty());

    albums.invoke_tile_menu_clicked(1, Default::default(), Default::default());
    albums.invoke_tile_menu_picked(2);
    settle();
    assert_eq!(chrome.get_toast_message(), "Added to the queue");

    albums.invoke_tile_menu_clicked(1, Default::default(), Default::default());
    albums.invoke_tile_menu_picked(3);
    settle();
    assert_eq!(chrome.get_toast_message(), "Nothing to compare yet.");

    albums.invoke_tile_menu_clicked(1, Default::default(), Default::default());
    chrome.invoke_escape();
    assert!(!albums.get_tile_menu_open());
}

#[test]
#[ignore = "needs a display"]
fn a_song_is_rated_from_its_menu_and_the_same_star_takes_it_back() {
    let ui = open_app();
    let tracks = ui.global::<TracksPage>();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    let open_stars = || {
        tracks.invoke_menu_clicked(0);
        tracks.invoke_rate_clicked();
        assert_eq!(tracks.get_menu(), TracksMenu::Rating);
        tracks.get_menu_rating()
    };

    assert_eq!(open_stars(), 0);
    tracks.invoke_rating_picked(4);
    settle();
    assert_eq!(tracks.get_menu(), TracksMenu::None);
    assert_eq!(open_stars(), 4);
    tracks.invoke_rating_picked(4);
    settle();
    assert_eq!(open_stars(), 0);
}

#[test]
#[ignore = "needs a display"]
fn a_playlists_song_is_downloaded_and_starts_a_radio() {
    let ui = open_app();
    let chrome = ui.global::<Chrome>();
    let playlist = ui.global::<PlaylistPage>();
    ui.global::<SharedChrome>().invoke_playlist_selected(0);
    settle();
    assert_eq!(chrome.get_route(), Route::Playlist);

    playlist.invoke_song_menu_clicked(0);
    playlist.invoke_download_song_clicked();
    settle();
    assert_eq!(chrome.get_toast_message(), "Kept on this device");

    playlist.invoke_song_menu_clicked(0);
    playlist.invoke_start_radio_clicked();
    settle();
    assert_eq!(chrome.get_toast_message(), "Nothing to compare yet.");
}

#[test]
#[ignore = "needs a display"]
fn an_album_with_scans_offers_them_beside_its_booklet() {
    let ui = open_app();
    let chrome = ui.global::<Chrome>();
    let albums = ui.global::<AlbumsPage>();
    let album = ui.global::<AlbumPage>();
    let with_scans = (0..albums.get_albums().row_count()).find(|&row| {
        albums.invoke_album_clicked(row as i32);
        settle();
        album.invoke_booklet_clicked();
        let is_offered = album.get_menu() == AlbumMenu::Booklets;
        if !is_offered {
            chrome.invoke_escape();
            ui.global::<SharedChrome>()
                .invoke_page_selected(SidebarPage::Albums);
            settle();
        }
        is_offered
    });

    assert!(with_scans.is_some(), "the sample has an album with scans");
    assert_eq!(album.get_choices().row_data(1).unwrap(), "Scans · 6 pages");
    album.invoke_choice_picked(1);
    settle();
    assert_eq!(chrome.get_route(), Route::Booklet);
}

fn go_to(ui: &AppWindow, page: SidebarPage) {
    ui.global::<SharedChrome>().invoke_page_selected(page);
    settle();
}

fn pick_line(ui: &AppWindow, label: &str) {
    let menu = ui.global::<ActionMenu>();
    let lines = menu.get_lines();
    let at = (0..lines.row_count())
        .find(|&at| lines.row_data(at).unwrap().label.starts_with(label))
        .unwrap_or_else(|| panic!("no line says {label:?}"));
    menu.invoke_picked(at as i32);
    settle();
}

#[test]
#[ignore = "needs a display"]
fn artists_and_composers_sort_from_their_menus_and_keep_the_choice() {
    let ui = open_app();
    let artists = ui.global::<ArtistsPage>();
    go_to(&ui, SidebarPage::Artists);
    let first = |artists: &ArtistsPage<'_>| artists.get_artists().row_data(0).unwrap().title;
    let by_name = first(&artists);
    artists.invoke_sort_clicked();
    pick_line(&ui, "Name, Z to A");
    assert_eq!(artists.get_sort_label(), "Name, Z to A");
    assert_ne!(first(&artists), by_name);
    artists.invoke_sort_clicked();
    pick_line(&ui, "Most played");
    assert_eq!(artists.get_sort_label(), "Most played");
    photograph(&ui, "artists-most-played");
    go_to(&ui, SidebarPage::Albums);
    go_to(&ui, SidebarPage::Artists);
    assert_eq!(artists.get_sort_label(), "Most played");

    let composers = ui.global::<ComposersPage>();
    go_to(&ui, SidebarPage::Composers);
    composers.invoke_sort_clicked();
    pick_line(&ui, "Name, Z to A");
    assert_eq!(composers.get_sort_label(), "Name, Z to A");
}

#[test]
#[ignore = "needs a display"]
fn tables_keep_their_sort_and_columns() {
    let ui = open_app();
    let compositions = ui.global::<CompositionsPage>();
    go_to(&ui, SidebarPage::Compositions);
    let columns = compositions.get_columns().row_count();
    compositions.invoke_columns_clicked();
    photograph(&ui, "compositions-columns");
    pick_line(&ui, "Composer");
    assert_eq!(compositions.get_columns().row_count(), columns - 1);
    ui.global::<Chrome>().invoke_escape();
    compositions.invoke_sort_clicked();
    pick_line(&ui, "Composition");
    let sorted = compositions.get_sort_label();

    let tracks = ui.global::<TracksPage>();
    go_to(&ui, SidebarPage::Tracks);
    tracks.invoke_sort_clicked();
    pick_line(&ui, "Title");
    assert_eq!(tracks.get_sort_label(), "Title");

    go_to(&ui, SidebarPage::Compositions);
    assert_eq!(compositions.get_columns().row_count(), columns - 1);
    assert_eq!(compositions.get_sort_label(), sorted);
    go_to(&ui, SidebarPage::Tracks);
    assert_eq!(tracks.get_sort_label(), "Title");
}

#[test]
#[ignore = "needs a display"]
fn tracks_draws_more_rows_as_it_is_scrolled_and_the_keys_go_back() {
    let ui = open_app();
    let tracks = ui.global::<TracksPage>();
    go_to(&ui, SidebarPage::Tracks);
    assert_eq!(tracks.get_tracks().row_count(), 200);
    let position = LogicalPosition::new(900.0, 500.0);
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -100_000.0,
    });
    settle();
    assert_eq!(tracks.get_tracks().row_count(), 248);

    let press = |key: slint::platform::Key| {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        settle();
    };
    press(slint::platform::Key::F5);
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Tracks);
    press(slint::platform::Key::Back);
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Albums);
}
