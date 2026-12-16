//! Drives the tracks page in a real window, by pointer and by its callbacks, and photographs it.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, Chrome, CompositionsPage, Route, SharedChrome, SidebarPage, SortDirection,
    TracksMenu, TracksPage,
};

const DESKTOP: (u32, u32) = (1440, 960);
const TABLET: (u32, u32) = (900, 960);
const PHONE: (u32, u32) = (412, 915);
const LAPTOP: (u32, u32) = (1280, 800);
/// `Theme.phone-breakpoint`.
const NARROWEST_DESKTOP: u32 = 700;
/// `Theme.compact-actions-breakpoint`.
const COMPACT_ACTIONS_BELOW: u32 = 1100;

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

fn first_titles(tracks: &TracksPage<'_>, count: usize) -> Vec<String> {
    (0..count)
        .map(|row| tracks.get_tracks().row_data(row).unwrap().title.to_string())
        .collect()
}

#[test]
#[ignore = "needs a display"]
fn tracks_sort_filter_play_and_menus() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let tracks = ui.global::<TracksPage>();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    assert_eq!(chrome.get_route(), Route::Tracks);
    // The rest of the 248 come as the page is scrolled.
    assert_eq!(tracks.get_tracks().row_count(), 200);
    assert_eq!(tracks.get_track_count(), "248 tracks");
    photograph(&ui, "tracks");

    click_on(&ui, "Title");
    let ascending = first_titles(&tracks, 3);
    assert!(
        ascending.windows(2).all(|pair| pair[0] <= pair[1]),
        "{ascending:?}"
    );
    assert_eq!(
        tracks.get_columns().row_data(0).unwrap().sort,
        SortDirection::Ascending
    );
    click_on(&ui, "Title");
    assert_eq!(
        tracks.get_columns().row_data(0).unwrap().sort,
        SortDirection::Descending
    );
    let descending = first_titles(&tracks, 3);
    assert!(
        descending.windows(2).all(|pair| pair[0] >= pair[1]),
        "{descending:?}"
    );
    photograph(&ui, "tracks-sorted");

    let first = first_titles(&tracks, 1).remove(0);
    click_on(&ui, &first);
    assert_eq!(chrome.get_playing_track().title, first.as_str());

    tracks.set_filter_text("ines val".into());
    settle();
    assert_eq!(tracks.get_track_count(), "32 tracks");
    photograph(&ui, "tracks-filtered");
    tracks.set_filter_text("zzzz".into());
    settle();
    assert_eq!(tracks.get_tracks().row_count(), 0);
    photograph(&ui, "tracks-empty");
    tracks.set_filter_text("".into());
    settle();

    tracks.invoke_columns_clicked();
    assert_eq!(tracks.get_menu(), TracksMenu::Columns);
    let columns_before = tracks.get_columns().row_count();
    let year = (0..tracks.get_column_choices().row_count())
        .find(|&choice| tracks.get_column_choices().row_data(choice).unwrap().label == "Year")
        .unwrap();
    tracks.invoke_column_toggled(year as i32, true);
    settle();
    assert_eq!(tracks.get_columns().row_count(), columns_before + 1);
    photograph(&ui, "tracks-columns");
    chrome.invoke_escape();
    assert_eq!(tracks.get_menu(), TracksMenu::None);
    assert_eq!(chrome.get_route(), Route::Tracks);

    let loved_first = tracks.get_tracks().row_data(0).unwrap().loved;
    tracks.invoke_heart_clicked(0);
    settle();
    assert_eq!(tracks.get_tracks().row_data(0).unwrap().loved, !loved_first);

    tracks.invoke_menu_clicked(1);
    assert_eq!(tracks.get_menu(), TracksMenu::Track);
    assert_eq!(
        tracks.get_menu_track().title,
        tracks.get_tracks().row_data(1).unwrap().title
    );
    photograph(&ui, "tracks-menu");
    tracks.invoke_add_to_queue_clicked();
    assert_eq!(tracks.get_menu(), TracksMenu::None);
    assert_eq!(chrome.get_toast_message(), "Added to the queue");

    tracks.invoke_menu_clicked(1);
    tracks.invoke_details_clicked();
    assert!(tracks.get_details_open());
    assert_eq!(tracks.get_menu(), TracksMenu::None);
    photograph(&ui, "tracks-details");
    chrome.invoke_escape();
    assert!(!tracks.get_details_open());

    tracks.invoke_menu_clicked(1);
    tracks.invoke_details_clicked();
    tracks.invoke_detail_field_clicked(2);
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
    assert!(!tracks.get_details_open(), "leaving closes the details");
    ui.global::<SharedChrome>().invoke_back();
    settle();
    assert_eq!(chrome.get_route(), Route::Tracks);

    tracks.invoke_menu_clicked(0);
    tracks.invoke_go_to_artist_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::Artist);
}

#[test]
#[ignore = "needs a display"]
fn a_phones_durations_end_in_one_column() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, PHONE);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    // A detail line takes the room it is given, a duration only its own.
    let durations: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "RowNote")
        .filter(|note| note.size().width < 100.0)
        .collect();
    assert!(durations.len() > 5);
    let left_edges: BTreeSet<i32> = durations
        .iter()
        .map(|note| note.absolute_position().x.round() as i32)
        .collect();
    assert_eq!(left_edges.len(), 1, "{left_edges:?}");
}

/// Panics unless the open page's title bar holds its words and controls side by side. Returns the
/// width of every control but the filter box, in the order they are found.
fn title_bar_widths(ui: &AppWindow, title: &str, count: &str, play_buttons: usize) -> Vec<f32> {
    let width = ui.window().size().width;
    let bar = ElementHandle::find_by_element_type_name(ui, "PageTitle")
        .next()
        .expect("the page has a title bar");
    let (left, top) = (bar.absolute_position().x, bar.absolute_position().y);
    let (right, bottom) = (left + bar.size().width, top + bar.size().height);
    // The title and count, then the controls, each as its place and size.
    let mut edges = Vec::new();
    for label in [title, count] {
        let text = ElementHandle::find_by_accessible_label(ui, label)
            .find(|text| (top..bottom).contains(&text.absolute_position().y))
            .unwrap_or_else(|| panic!("the bar says {label}"));
        edges.push((label, text.absolute_position(), text.size()));
    }
    let mut widths = Vec::new();
    for (kind, expected) in [
        ("FilterField", 1),
        ("Button", 2),
        ("PlaySplitButton", play_buttons),
    ] {
        let inside: Vec<_> = ElementHandle::find_by_element_type_name(ui, kind)
            .filter(|control| {
                let at = control.absolute_position();
                at.x >= left && (top..bottom).contains(&at.y)
            })
            .collect();
        assert_eq!(inside.len(), expected, "{title}: {kind} at {width}");
        for control in inside {
            let (at, area) = (control.absolute_position(), control.size());
            assert!(
                at.y >= top && at.y + area.height <= bottom,
                "{title}: {kind} sticks out of the bar at {width}"
            );
            if kind == "Button" {
                let compact = width < COMPACT_ACTIONS_BELOW;
                assert_eq!(area.width == area.height, compact, "{title} at {width}");
            }
            if kind != "FilterField" {
                widths.push(area.width);
            }
            edges.push((kind, at, area));
        }
    }
    for (index, &(_, at, size)) in edges.iter().enumerate() {
        assert!(at.x + size.width <= right, "{title} at {width}: {edges:?}");
        for &(_, other, other_size) in &edges[index + 1..] {
            let apart = at.x + size.width <= other.x
                || other.x + other_size.width <= at.x
                || at.y + size.height <= other.y
                || other.y + other_size.height <= at.y;
            assert!(apart, "{title}: overlap at {width}: {edges:?}");
        }
    }
    widths
}

#[test]
#[ignore = "needs a display"]
fn the_title_bars_controls_keep_apart_inside_it() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let pages = [
        (SidebarPage::Tracks, "Tracks", 1),
        (SidebarPage::Compositions, "Compositions", 0),
    ];
    for (page, title, play_buttons) in pages {
        resize(&ui, DESKTOP);
        ui.global::<SharedChrome>().invoke_page_selected(page);
        settle();
        let count = match page {
            SidebarPage::Tracks => ui.global::<TracksPage>().get_track_count(),
            _ => ui.global::<CompositionsPage>().get_composition_count(),
        };
        let labelled = title_bar_widths(&ui, title, &count, play_buttons);
        let around_the_breakpoint = [COMPACT_ACTIONS_BELOW - 1, COMPACT_ACTIONS_BELOW];
        for width in (NARROWEST_DESKTOP..=DESKTOP.0)
            .step_by(15)
            .chain(around_the_breakpoint)
        {
            resize(&ui, (width, LAPTOP.1));
            let widths = title_bar_widths(&ui, title, &count, play_buttons);
            // A squeezed button keeps its edges but draws its words over its neighbour.
            if width >= COMPACT_ACTIONS_BELOW {
                assert_eq!(widths, labelled, "{title} at {width}");
            }
            // The words are still what the buttons are called.
            for label in ["Filters", "Columns"] {
                assert!(
                    ElementHandle::find_by_accessible_label(&ui, label)
                        .next()
                        .is_some(),
                    "{label} at {width}"
                );
            }
        }
    }
}

#[test]
#[ignore = "needs a display"]
fn a_phones_list_first_shows_its_heading() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, PHONE);
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    // A heading scrolled out of the page is not among its elements.
    assert!(
        ElementHandle::find_by_element_type_name(&ui, "PageTitle")
            .next()
            .is_some()
    );
}
