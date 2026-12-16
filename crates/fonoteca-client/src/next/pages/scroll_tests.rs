//! Wheels over every long page in a short window: a page that cannot scroll hides its last rows.

use std::time::Duration;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, BottomBarPage, FoldersPage, GenresPage, HomePage, SharedChrome, SidebarPage,
    TagsPage,
};

const SHORT_DESKTOP: (u32, u32) = (1280, 500);
const SHORT_PHONE: (u32, u32) = (412, 500);
const WHEEL_STEP: f32 = -300.0;
const PAGES: [SidebarPage; 13] = [
    SidebarPage::Home,
    SidebarPage::Genres,
    SidebarPage::Tags,
    SidebarPage::Folders,
    SidebarPage::Playlists,
    SidebarPage::History,
    SidebarPage::Radio,
    SidebarPage::Downloads,
    SidebarPage::Albums,
    SidebarPage::Artists,
    SidebarPage::Tracks,
    SidebarPage::Composers,
    SidebarPage::Compositions,
];

fn settle() {
    Timer::single_shot(Duration::from_millis(300), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn pixels(ui: &AppWindow) -> Vec<u8> {
    ui.window().take_snapshot().unwrap().as_bytes().to_vec()
}

/// What is done to a page to make it scroll.
#[derive(Clone, Copy)]
enum Nudge {
    Wheel,
    Key(Key),
}

/// Whether the nudge changes what is drawn. The pointer is taken away for both pictures, or a tile
/// lighting up under it would pass for scrolling.
fn scrolls_by(ui: &AppWindow, (width, height): (u32, u32), nudge: Nudge) -> bool {
    let position = LogicalPosition::new(width as f32 * 0.6, height as f32 * 0.5);
    // A page fills with its rows after it opens; wait for that, or it counts as scrolling.
    settle();
    ui.window().dispatch_event(WindowEvent::PointerExited);
    settle();
    let before = pixels(ui);
    match nudge {
        Nudge::Wheel => {
            ui.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position,
                delta_x: 0.0,
                delta_y: WHEEL_STEP,
            });
        }
        Nudge::Key(key) => ui
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() }),
    }
    ui.window().dispatch_event(WindowEvent::PointerExited);
    settle();
    before != pixels(ui)
}

fn show(ui: &AppWindow, page: SidebarPage) {
    ui.global::<SharedChrome>().invoke_page_selected(page);
    settle();
}

type DetailPage = (&'static str, fn(&AppWindow));

/// The long pages that are reached from a list.
const DETAIL_PAGES: [DetailPage; 5] = [
    ("Genre", |ui| {
        show(ui, SidebarPage::Genres);
        ui.global::<GenresPage>().invoke_genre_clicked(0);
    }),
    ("Tag", |ui| {
        show(ui, SidebarPage::Tags);
        // By name, the third tile is "Duets".
        ui.global::<TagsPage>().invoke_entry_clicked(2);
    }),
    ("Folder of an album", |ui| {
        show(ui, SidebarPage::Folders);
        ui.global::<FoldersPage>().invoke_folder_clicked(0);
        settle();
        ui.global::<FoldersPage>().invoke_folder_clicked(0);
    }),
    ("Playlist", |ui| {
        ui.global::<SharedChrome>().invoke_playlist_selected(0);
    }),
    ("Created for you", |ui| {
        show(ui, SidebarPage::Home);
        ui.global::<HomePage>().invoke_banner_clicked(0);
    }),
];

#[test]
#[ignore = "needs a display"]
fn every_long_page_scrolls_with_the_wheel() {
    every_long_page_scrolls_by(Nudge::Wheel);
}

#[test]
#[ignore = "needs a display"]
fn every_long_page_scrolls_with_the_page_down_key() {
    every_long_page_scrolls_by(Nudge::Key(Key::PageDown));
}

fn every_long_page_scrolls_by(nudge: Nudge) {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    let mut stuck = Vec::new();
    for size in [SHORT_DESKTOP, SHORT_PHONE] {
        ui.window().set_size(PhysicalSize::new(size.0, size.1));
        for page in PAGES {
            ui.global::<SharedChrome>().invoke_page_selected(page);
            settle();
            if !scrolls_by(&ui, size, nudge) {
                stuck.push(format!("{page:?} at {}x{}", size.0, size.1));
            }
        }
        for (name, open) in DETAIL_PAGES {
            open(&ui);
            if !scrolls_by(&ui, size, nudge) {
                stuck.push(format!("{name} at {}x{}", size.0, size.1));
            }
        }
        ui.global::<SharedChrome>().invoke_settings();
        settle();
        if !scrolls_by(&ui, size, nudge) {
            stuck.push(format!("Settings at {}x{}", size.0, size.1));
        }
        // Words that find enough to be longer than the window.
        ui.global::<SharedChrome>().set_query("a".into());
        ui.global::<SharedChrome>().invoke_search();
        settle();
        if !scrolls_by(&ui, size, nudge) {
            stuck.push(format!("Search at {}x{}", size.0, size.1));
        }
    }
    // Browse and Library are the phone's own pages.
    for tab in [BottomBarPage::Library, BottomBarPage::Browse] {
        ui.global::<SharedChrome>().invoke_tab_selected(tab);
        settle();
        if !scrolls_by(&ui, SHORT_PHONE, nudge) {
            stuck.push(format!("{tab:?}"));
        }
    }
    assert!(stuck.is_empty(), "these pages did not scroll: {stuck:?}");
}

fn press(ui: &AppWindow, text: impl Into<slint::SharedString>) {
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    settle();
}

#[test]
#[ignore = "needs a display"]
fn the_keys_scroll_by_a_line_a_page_and_to_the_ends() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.window()
        .set_size(PhysicalSize::new(SHORT_DESKTOP.0, SHORT_DESKTOP.1));
    // Not Tracks, whose rows come as the page is scrolled and so grow at its end.
    show(&ui, SidebarPage::Genres);
    ui.window().dispatch_event(WindowEvent::PointerExited);
    settle();
    let top = pixels(&ui);

    press(&ui, Key::DownArrow);
    let one_line = pixels(&ui);
    assert_ne!(one_line, top, "the down arrow scrolls");
    press(&ui, Key::UpArrow);
    assert_eq!(pixels(&ui), top, "the up arrow undoes it");

    press(&ui, Key::PageDown);
    let one_page = pixels(&ui);
    assert_ne!(one_page, one_line, "a page is more than a line");
    press(&ui, Key::PageUp);
    assert_eq!(pixels(&ui), top);

    press(&ui, " ");
    assert_eq!(pixels(&ui), one_page, "space is a page down");
    press(&ui, Key::PageUp);

    press(&ui, Key::End);
    let end = pixels(&ui);
    assert_ne!(end, top);
    press(&ui, Key::PageDown);
    assert_eq!(pixels(&ui), end, "nothing is left to scroll to");
    press(&ui, Key::Home);
    assert_eq!(pixels(&ui), top);
}
