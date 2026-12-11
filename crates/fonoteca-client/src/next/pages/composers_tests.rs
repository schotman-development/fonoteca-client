//! Drives the composers, a composer's page, the compositions table and a composition's page in a
//! real window, by pointer and by their callbacks, and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, Chrome, ComposerPage, ComposersPage, CompositionPage, CompositionsPage, Route,
    SharedChrome, SidebarPage, SortDirection,
};

const DESKTOP: (u32, u32) = (1440, 1100);
const TABLET: (u32, u32) = (900, 1100);
const PHONE: (u32, u32) = (412, 1400);
const SAMPLE_COMPOSERS: usize = 6;
const SAMPLE_COMPOSITIONS: usize = 15;
const BEETHOVEN: &str = "Ludwig van Beethoven";
const BEETHOVEN_ID: &str = "sample-artist-ludwig-van-beethoven";
const BEETHOVEN_WORKS: usize = 4;
const SYMPHONY_SEVEN: &str = "Symphony No. 7 in A major, Op. 92";
const SYMPHONY_SEVEN_RECORDINGS: usize = 2;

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

fn open(sidebar: SidebarPage) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    ui.global::<SharedChrome>().invoke_page_selected(sidebar);
    settle();
    ui
}

fn go_back(ui: &AppWindow) {
    ui.global::<SharedChrome>().invoke_back();
    settle();
}

#[test]
#[ignore = "needs a display"]
fn composers_narrow_by_what_is_typed_and_lead_to_their_works() {
    let ui = open(SidebarPage::Composers);
    let chrome = ui.global::<Chrome>();
    let composers = ui.global::<ComposersPage>();
    assert_eq!(chrome.get_route(), Route::Composers);
    assert_eq!(composers.get_composers().row_count(), SAMPLE_COMPOSERS);
    assert_eq!(
        composers.get_composers().row_data(0).unwrap().title,
        "Johann Sebastian Bach"
    );
    assert_eq!(
        composers.get_composers().row_data(1).unwrap().detail,
        "4 compositions"
    );
    photograph(&ui, "composers");

    composers.set_filter_text("van beet".into());
    settle();
    assert_eq!(composers.get_composer_count(), "1");
    photograph(&ui, "composers-filtered");
    composers.set_filter_text("zzzz".into());
    settle();
    assert_eq!(composers.get_composers().row_count(), 0);
    photograph(&ui, "composers-empty");
    composers.set_filter_text("".into());
    settle();

    click_on(&ui, BEETHOVEN);
    assert_eq!(chrome.get_route(), Route::Composer);
    assert_eq!(chrome.get_subject(), BEETHOVEN_ID);
    let page = ui.global::<ComposerPage>();
    assert_eq!(page.get_name(), BEETHOVEN);
    assert_eq!(page.get_facts(), "4 compositions");
    assert_eq!(page.get_works().row_count(), BEETHOVEN_WORKS);
    assert_eq!(page.get_works().row_data(2).unwrap().years, "1804 – 1808");
    photograph(&ui, "composer");

    click_on(&ui, SYMPHONY_SEVEN);
    assert_eq!(chrome.get_route(), Route::Composition);
    go_back(&ui);
    assert_eq!(chrome.get_route(), Route::Composer);
    go_back(&ui);
    assert_eq!(chrome.get_route(), Route::Composers);
    assert_eq!(
        composers.get_composers().row_count(),
        SAMPLE_COMPOSERS,
        "the list is whole again"
    );
}

#[test]
#[ignore = "needs a display"]
fn a_phone_opens_a_composers_work_by_touch() {
    let ui = open(SidebarPage::Composers);
    resize(&ui, PHONE);
    click_on(&ui, BEETHOVEN);
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Composer);
    click_on(&ui, SYMPHONY_SEVEN);
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Composition);
    assert_eq!(ui.global::<CompositionPage>().get_title(), SYMPHONY_SEVEN);
}

#[test]
#[ignore = "needs a display"]
fn compositions_sort_filter_love_and_lead_to_a_composition() {
    let ui = open(SidebarPage::Compositions);
    let chrome = ui.global::<Chrome>();
    let page = ui.global::<CompositionsPage>();
    assert_eq!(chrome.get_route(), Route::Compositions);
    assert_eq!(page.get_compositions().row_count(), SAMPLE_COMPOSITIONS);
    assert_eq!(page.get_composition_count(), "15 compositions");
    assert_eq!(page.get_columns().row_count(), 6);
    let first = page.get_compositions().row_data(0).unwrap();
    assert_eq!(first.title, "Boléro");
    photograph(&ui, "compositions");

    click_on(&ui, "Date");
    assert_eq!(
        page.get_columns().row_data(2).unwrap().sort,
        SortDirection::Ascending
    );
    assert_eq!(
        page.get_compositions().row_data(0).unwrap().title,
        "Brandenburg Concerto No. 3",
        "the oldest comes first"
    );
    click_on(&ui, "Date");
    assert_eq!(
        page.get_columns().row_data(2).unwrap().sort,
        SortDirection::Descending
    );
    assert_eq!(
        page.get_compositions().row_data(0).unwrap().title,
        "Piano Concerto in G major",
        "the newest comes first"
    );
    photograph(&ui, "compositions-sorted");

    page.set_filter_text("sibelius".into());
    settle();
    assert_eq!(page.get_composition_count(), "2 compositions");
    page.set_filter_text("".into());
    settle();

    let loved_before = page.get_compositions().row_data(0).unwrap().loved;
    page.invoke_heart_clicked(0);
    settle();
    assert_eq!(
        page.get_compositions().row_data(0).unwrap().loved,
        !loved_before
    );

    click_on(&ui, "Boléro");
    assert_eq!(chrome.get_route(), Route::Composition);
    assert_eq!(ui.global::<CompositionPage>().get_title(), "Boléro");
    go_back(&ui);
    assert_eq!(chrome.get_route(), Route::Compositions);
}

#[test]
#[ignore = "needs a display"]
fn a_composition_shows_its_performances_and_leads_to_its_composer_and_albums() {
    let ui = open(SidebarPage::Composers);
    let chrome = ui.global::<Chrome>();
    click_on(&ui, BEETHOVEN);
    click_on(&ui, SYMPHONY_SEVEN);
    let page = ui.global::<CompositionPage>();
    assert_eq!(page.get_title(), SYMPHONY_SEVEN);
    assert_eq!(page.get_composer(), BEETHOVEN);
    assert_eq!(
        page.get_facts(),
        "1811 – 1812 · 4 movements · 2 performances"
    );
    assert_eq!(
        page.get_performances().row_count(),
        SYMPHONY_SEVEN_RECORDINGS
    );
    assert!(page.get_performances().row_data(0).unwrap().recording_known);
    assert!(!page.get_performances().row_data(1).unwrap().recording_known);
    photograph(&ui, "composition");

    click_on(&ui, BEETHOVEN);
    assert_eq!(chrome.get_route(), Route::Composer);
    go_back(&ui);
    assert_eq!(chrome.get_route(), Route::Composition);

    page.invoke_performance_clicked(0);
    settle();
    assert_eq!(chrome.get_route(), Route::ClassicalAlbum);
    go_back(&ui);
    assert_eq!(chrome.get_route(), Route::Composition);
    assert_eq!(page.get_title(), SYMPHONY_SEVEN);
}
