//! Types in the search box of a real window and presses what is found, and photographs it.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString, Timer};

use crate::next::ui::{AppWindow, Chrome, Route, SearchPage, SharedChrome, SidebarPage};

const DESKTOP: (u32, u32) = (1440, 1700);
const TABLET: (u32, u32) = (900, 1700);
const PHONE: (u32, u32) = (412, 1900);
/// The middle of the box in the desktop's top bar and of the phone's field under its top bar.
const DESKTOP_BOX: (f32, f32) = (550.0, 32.0);
const PHONE_FIELD: (f32, f32) = (150.0, 84.0);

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

fn click_at(ui: &AppWindow, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn click_on(ui: &AppWindow, label: &str) {
    let element = ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label}"));
    let (at, size) = (element.absolute_position(), element.size());
    click_at(ui, (at.x + size.width / 2.0, at.y + size.height / 2.0));
}

fn press(ui: &AppWindow, text: SharedString) {
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

fn type_words(ui: &AppWindow, words: &str) {
    for letter in words.chars() {
        press(ui, letter.to_string().into());
    }
}

fn open_albums(size: (u32, u32)) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, size);
    ui
}

#[test]
#[ignore = "needs a display"]
fn typing_in_the_top_bar_opens_search_and_goes_on_there() {
    let ui = open_albums(DESKTOP);
    let chrome = ui.global::<Chrome>();
    let shared = ui.global::<SharedChrome>();
    let search = ui.global::<SearchPage>();

    click_at(&ui, DESKTOP_BOX);
    // "b" still names a command, "be" names none.
    type_words(&ui, "beet");
    assert_eq!(chrome.get_route(), Route::Search);
    assert_eq!(
        shared.get_query(),
        "beet",
        "the new page's box takes the rest"
    );
    assert!(!shared.get_commands_open());
    assert_eq!(search.get_composers().row_count(), 1);
    assert_eq!(search.get_compositions().row_count(), 4);
    photograph(
        &ui,
        "search-composer",
        &[("desktop", DESKTOP), ("tablet", TABLET)],
    );
    resize(&ui, DESKTOP);

    let work = search.get_compositions().row_data(0).unwrap();
    search.invoke_composition_loved_toggled(0);
    settle();
    assert_eq!(
        search.get_compositions().row_data(0).unwrap().loved,
        !work.loved
    );

    press(&ui, Key::Escape.into());
    assert_eq!(chrome.get_route(), Route::Albums);
    ui.global::<SharedChrome>().invoke_forward();
    settle();
    assert_eq!(
        search.get_composers().row_count(),
        1,
        "the words are searched again"
    );

    click_on(&ui, "Ludwig van Beethoven");
    assert_eq!(chrome.get_route(), Route::Composer);
}

#[test]
#[ignore = "needs a display"]
fn enter_searches_for_the_words_that_name_a_command() {
    let ui = open_albums(DESKTOP);
    let chrome = ui.global::<Chrome>();
    let shared = ui.global::<SharedChrome>();
    let search = ui.global::<SearchPage>();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Genres);
    settle();

    click_at(&ui, DESKTOP_BOX);
    type_words(&ui, "radio");
    assert_eq!(chrome.get_route(), Route::Genres);
    assert!(shared.get_commands_open());
    press(&ui, Key::Return.into());
    assert_eq!(chrome.get_route(), Route::Search);
    assert!(!shared.get_commands_open());
    assert_eq!(search.get_saved_stations().row_count(), 1);
    assert!(search.get_radio_directory().row_count() >= 1);
    photograph(&ui, "search-radio", &[("desktop", DESKTOP)]);

    let station = search.get_saved_stations().row_data(0).unwrap().title;
    click_on(&ui, &station);
    assert_eq!(chrome.get_playing_track().title, station);

    click_at(&ui, DESKTOP_BOX);
    press(&ui, Key::End.into());
    type_words(&ui, "zzzz");
    assert_eq!(search.get_saved_stations().row_count(), 0);
    assert_eq!(search.get_radio_directory().row_count(), 0);
    photograph(&ui, "search-nothing", &[("desktop", DESKTOP)]);
}

#[test]
#[ignore = "needs a display"]
fn a_phone_searches_in_its_own_field_and_opens_what_it_finds() {
    let ui = open_albums(PHONE);
    let chrome = ui.global::<Chrome>();
    let search = ui.global::<SearchPage>();
    ui.global::<SharedChrome>().invoke_search();
    settle();
    assert_eq!(chrome.get_route(), Route::Search);
    assert_eq!(search.get_albums().row_count(), 0);
    photograph(&ui, "search-start", &[("phone", PHONE)]);

    click_at(&ui, PHONE_FIELD);
    type_words(&ui, "salt");
    assert_eq!(ui.global::<SharedChrome>().get_query(), "salt");
    assert!(search.get_albums().row_count() >= 1);
    assert!(search.get_tracks().row_count() >= 1);
    photograph(&ui, "search-salt", &[("phone", PHONE)]);

    let track = search.get_tracks().row_data(0).unwrap();
    search.invoke_track_loved_toggled(0);
    settle();
    assert_eq!(search.get_tracks().row_data(0).unwrap().loved, !track.loved);
    search.invoke_track_clicked(0);
    settle();
    assert_eq!(chrome.get_playing_track().title, track.title);

    click_on(&ui, "Salt Meridian");
    assert_eq!(chrome.get_route(), Route::Album);

    ui.global::<SharedChrome>().invoke_back();
    settle();
    ui.global::<SharedChrome>().set_query("morning".into());
    settle();
    assert_eq!(search.get_playlist_results().row_count(), 1);
    photograph(&ui, "search-playlist", &[("phone", PHONE)]);
    click_on(&ui, "Morning coffee");
    assert_eq!(chrome.get_route(), Route::Playlist);
}

#[test]
#[ignore = "needs a display"]
fn the_source_is_asked_once_typing_pauses() {
    let ui = open_albums(DESKTOP);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Home);
    ui.global::<SharedChrome>().invoke_search();
    settle();
    let page = ui.global::<SearchPage>();
    let pass = |milliseconds| {
        Timer::single_shot(Duration::from_millis(milliseconds), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
    };
    page.invoke_query_edited("sa".into());
    pass(120);
    page.invoke_query_edited("sal".into());
    pass(120);
    assert_eq!(page.get_tracks().row_count(), 0, "still typing");
    pass(300);
    assert!(page.get_tracks().row_count() > 0);
}
