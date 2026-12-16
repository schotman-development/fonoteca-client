//! Drives the artists list and an artist's page in a real window, by pointer and by their
//! callbacks, and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, ArtistPage, ArtistTab, ArtistsPage, Chrome, Route, SharedChrome, SidebarPage,
};

const DESKTOP: (u32, u32) = (1440, 1300);
const TABLET: (u32, u32) = (900, 1300);
const PHONE: (u32, u32) = (412, 1500);
const SAMPLE_ARTISTS: i32 = 9;
const SAMPLE_ALBUMS: usize = 31;
const INES: &str = "Ines Valcourt";
const INES_ID: &str = "sample-artist-ines-valcourt";
const INES_PARAGRAPHS: usize = 3;
const TOP_SONGS: usize = 10;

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

fn photograph(ui: &AppWindow, name: &str) {
    let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    for (form_name, size) in [("desktop", DESKTOP), ("tablet", TABLET), ("phone", PHONE)] {
        resize(ui, size);
        let pixels = ui.window().take_snapshot().unwrap();
        image::RgbaImage::from_raw(size.0, size.1, pixels.as_bytes().to_vec())
            .unwrap()
            .save(directory.join(format!("{name}-{form_name}.png")))
            .unwrap();
    }
    resize(ui, DESKTOP);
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

fn open_artists() -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Artists);
    settle();
    ui
}

#[test]
#[ignore = "needs a display"]
fn the_artists_list_narrows_by_what_is_typed_and_opens_a_page() {
    let ui = open_artists();
    let chrome = ui.global::<Chrome>();
    let artists = ui.global::<ArtistsPage>();
    assert_eq!(chrome.get_route(), Route::Artists);
    assert_eq!(artists.get_artists().row_count() as i32, SAMPLE_ARTISTS);
    assert_eq!(
        artists.get_artist_count(),
        SAMPLE_ARTISTS.to_string().as_str()
    );
    let albums: usize = artists
        .get_artists()
        .iter()
        .map(|artist| {
            artist
                .detail
                .split(' ')
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        })
        .sum();
    assert_eq!(albums, SAMPLE_ALBUMS, "the artists hold every album");
    assert_eq!(
        artists.get_artists().row_data(0).unwrap().title,
        "Ferro & Vale"
    );
    photograph(&ui, "artists");

    artists.set_filter_text("ma ek".into());
    settle();
    assert_eq!(artists.get_artist_count(), "1");
    assert_eq!(
        artists.get_artists().row_data(0).unwrap().title,
        "Mara Eklund"
    );
    photograph(&ui, "artists-filtered");
    artists.set_filter_text("zzzz".into());
    settle();
    assert_eq!(artists.get_artists().row_count(), 0);
    photograph(&ui, "artists-empty");
    artists.set_filter_text("".into());
    settle();

    click_on(&ui, INES);
    assert_eq!(chrome.get_route(), Route::Artist);
    assert_eq!(chrome.get_subject(), INES_ID);
    assert_eq!(ui.global::<ArtistPage>().get_name(), INES);

    ui.global::<SharedChrome>().invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::Artists);
    assert_eq!(artists.get_artists().row_count() as i32, SAMPLE_ARTISTS);
}

#[test]
#[ignore = "needs a display"]
fn an_artists_page_shows_tabs_plays_rates_and_leads_on() {
    let ui = open_artists();
    let chrome = ui.global::<Chrome>();
    let page = ui.global::<ArtistPage>();
    click_on(&ui, INES);
    assert_eq!(page.get_tab(), ArtistTab::Overview);
    assert_eq!(page.get_biography().row_count(), INES_PARAGRAPHS);
    assert_eq!(page.get_top_tracks().row_count(), TOP_SONGS);
    assert_eq!(page.get_album_count(), "4 albums");
    assert!(page.get_facts().row_count() >= 3);
    photograph(&ui, "artist-overview");

    click_on(&ui, "About");
    assert_eq!(page.get_tab(), ArtistTab::About);
    photograph(&ui, "artist-about");
    click_on(&ui, "Releases");
    assert_eq!(page.get_tab(), ArtistTab::Releases);
    assert!(page.get_release_sections().row_count() >= 2);
    photograph(&ui, "artist-releases");
    click_on(&ui, "Overview");
    page.invoke_read_more_clicked();
    settle();
    assert_eq!(page.get_tab(), ArtistTab::About);
    page.invoke_tab_selected(ArtistTab::Overview);
    settle();

    let first_song = page.get_top_tracks().row_data(0).unwrap();
    page.invoke_track_heart_clicked(0);
    settle();
    assert_eq!(
        page.get_top_tracks().row_data(0).unwrap().loved,
        !first_song.loved
    );

    page.invoke_track_clicked(2);
    settle();
    assert_eq!(
        chrome.get_playing_track().title,
        page.get_top_tracks().row_data(2).unwrap().title
    );
    page.invoke_play_clicked();
    settle();
    assert_eq!(
        chrome.get_playing_track().title,
        "Soft Landing",
        "the oldest album that is theirs starts"
    );

    page.invoke_more_clicked();
    assert!(page.get_more_open());
    photograph(&ui, "artist-more");
    page.invoke_rated(4);
    settle();
    assert_eq!(page.get_rating(), 4);
    page.invoke_rated(4);
    settle();
    assert_eq!(page.get_rating(), 0);
    chrome.invoke_escape();
    assert!(!page.get_more_open());
    assert_eq!(chrome.get_route(), Route::Artist);

    page.invoke_show_more_clicked();
    assert!(page.get_top_tracks_expanded());
    page.invoke_overview_see_all_clicked(0);
    settle();
    assert_eq!(page.get_tab(), ArtistTab::Releases);

    page.invoke_release_menu_clicked(0, 0);
    settle();
    let menu = ui.global::<crate::next::ui::ActionMenu>();
    assert_eq!(menu.get_shape(), crate::next::ui::ActionShape::Menu);
    chrome.invoke_escape();
    page.invoke_release_clicked(0, 0);
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
    ui.global::<SharedChrome>().invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::Artist);
    assert_eq!(
        page.get_tab(),
        ArtistTab::Overview,
        "a visit starts on the overview"
    );

    page.invoke_tab_selected(ArtistTab::About);
    settle();
    page.invoke_about_tile_clicked(0, 0);
    settle();
    assert_eq!(
        page.get_name(),
        INES,
        "a member the library lacks has no page"
    );
    // The similar artists, under the members.
    page.invoke_about_tile_clicked(1, 0);
    settle();
    assert_eq!(chrome.get_route(), Route::Artist);
    assert_ne!(page.get_name(), INES);
    assert_eq!(
        page.get_tab(),
        ArtistTab::Overview,
        "another artist opens on its overview"
    );
}
