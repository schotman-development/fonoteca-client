//! Presses what Home, Browse and Library show in a real window, and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, BottomBarPage, Chrome, HomePage, HubsPage, Route, SharedChrome, SidebarPage,
};

const DESKTOP: (u32, u32) = (1440, 2700);
const TABLET: (u32, u32) = (900, 2700);
const PHONE: (u32, u32) = (412, 3200);
const SAMPLE_ALBUMS: &str = "31";
const NEWEST_ALBUM: &str = "Overture and Two Symphonies";
const RANKING_LENGTH: usize = 10;

fn settle() {
    Timer::single_shot(Duration::from_millis(300), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn resize(ui: &AppWindow, (width, height): (u32, u32)) {
    ui.window().set_size(PhysicalSize::new(width, height));
    settle();
}

fn photograph(ui: &AppWindow, name: &str, sizes: &[(&str, (u32, u32))]) {
    let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    for &(form_name, size) in sizes {
        resize(ui, size);
        let pixels = ui.window().take_snapshot().unwrap();
        image::RgbaImage::from_raw(size.0, size.1, pixels.as_bytes().to_vec())
            .unwrap()
            .save(directory.join(format!("{name}-{form_name}.png")))
            .unwrap();
    }
}

fn click_on(ui: &AppWindow, label: &str) {
    let element = ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label}"));
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn go_back(ui: &AppWindow) {
    ui.global::<SharedChrome>().invoke_back();
    settle();
}

fn open_home(size: (u32, u32)) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, size);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Home);
    settle();
    ui
}

#[test]
#[ignore = "needs a display"]
fn home_shows_its_sections_and_leads_on_from_each() {
    let ui = open_home(DESKTOP);
    let chrome = ui.global::<Chrome>();
    let home = ui.global::<HomePage>();
    assert_eq!(chrome.get_route(), Route::Home);
    assert_eq!(home.get_title(), "Welcome, sample");
    assert_eq!(home.get_figures().albums, SAMPLE_ALBUMS);
    assert_eq!(home.get_top_albums().row_count(), RANKING_LENGTH);
    assert!(home.get_top_rated_albums().row_count() > 0);
    assert!(home.get_last_listened_artists().row_count() > 0);
    assert_eq!(home.get_created_for_you().row_count(), 3);
    photograph(
        &ui,
        "home",
        &[("desktop", DESKTOP), ("tablet", TABLET), ("phone", PHONE)],
    );
    resize(&ui, DESKTOP);

    // The newest album of the sample is the one that holds works.
    click_on(&ui, NEWEST_ALBUM);
    assert_eq!(chrome.get_route(), Route::ClassicalAlbum);
    go_back(&ui);

    let year = home.get_top_albums().row_data(0).unwrap().plays;
    click_on(&ui, "This week");
    assert_eq!(home.get_period_index(), 0);
    assert_ne!(home.get_top_albums().row_data(0).unwrap().plays, year);

    let genre = home.get_top_genres().row_data(0).unwrap().title;
    click_on(&ui, &genre);
    assert_eq!(chrome.get_route(), Route::Genre);
    assert_eq!(chrome.get_subject(), genre);
    go_back(&ui);

    click_on(&ui, "Weekly Jams");
    assert_eq!(chrome.get_route(), Route::CreatedForYou);
    go_back(&ui);

    let station = home.get_saved_stations().row_data(1).unwrap().title;
    click_on(&ui, &station);
    assert_eq!(chrome.get_playing_track().title, station);
    click_on(&ui, "See all");
    assert_eq!(chrome.get_route(), Route::Radio);
}

#[test]
#[ignore = "needs a display"]
fn the_phones_hub_pages_count_their_places_and_open_them() {
    let ui = open_home(PHONE);
    let chrome = ui.global::<Chrome>();
    let hubs = ui.global::<HubsPage>();
    let shared = ui.global::<SharedChrome>();

    shared.invoke_tab_selected(BottomBarPage::Library);
    settle();
    assert_eq!(chrome.get_route(), Route::Library);
    assert_eq!(hubs.get_library_counts().albums, SAMPLE_ALBUMS);
    assert_eq!(hubs.get_library_counts().playlists, "5");
    photograph(&ui, "library", &[("phone", PHONE)]);
    click_on(&ui, "Composers");
    assert_eq!(chrome.get_route(), Route::Composers);

    shared.invoke_tab_selected(BottomBarPage::Browse);
    settle();
    assert_eq!(hubs.get_browse_counts().radio, "2");
    photograph(&ui, "browse", &[("phone", PHONE)]);
    click_on(&ui, "Radio");
    assert_eq!(chrome.get_route(), Route::Radio);
}
