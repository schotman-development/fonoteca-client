//! Drives the album pages in a real window, by pointer and by their callbacks, and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AlbumMenu, AlbumPage, AlbumsPage, AppWindow, BookletPage, Chrome, DownloadsPage, Route,
    SharedChrome, SidebarPage,
};

const DESKTOP: (u32, u32) = (1440, 1100);
const TABLET: (u32, u32) = (900, 1100);
const PHONE: (u32, u32) = (412, 915);
const CLASSICAL_ALBUM: &str = "Overture and Two Symphonies";
const FIRST_SAMPLE_ALBUM: &str = "Salt Meridian";
const SECOND_SAMPLE_ALBUM: &str = "Paper Lanterns";
const SAMPLE_ALBUM_SONGS: usize = 8;
/// Three albums and a playlist, which the Downloads page shows as tiles.
const KEPT_BY_THE_SAMPLE: usize = 4;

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

/// Opens the album by its title: the Albums page lists them by name, not in the sample's order.
fn open_album(ui: &AppWindow, title: &str) {
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Albums);
    settle();
    let albums = ui.global::<AlbumsPage>();
    let index = albums
        .get_albums()
        .iter()
        .position(|album| album.title == title)
        .unwrap_or_else(|| panic!("no album called {title}"));
    albums.invoke_album_clicked(index as i32);
    settle();
}

#[test]
#[ignore = "needs a display"]
fn an_album_plays_is_rated_kept_and_leads_on() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let album = ui.global::<AlbumPage>();

    open_album(&ui, FIRST_SAMPLE_ALBUM);
    assert_eq!(chrome.get_route(), Route::Album);
    assert_eq!(album.get_title(), "Salt Meridian");
    assert_eq!(album.get_entries().row_count(), SAMPLE_ALBUM_SONGS);
    assert!(!album.get_entries().row_data(0).unwrap().is_work);
    assert!(album.get_credits().row_count() > 0);
    assert!(album.get_similar().row_count() > 0);
    assert!(!album.get_about().is_empty());
    photograph(&ui, "album");

    click_on(&ui, "Play");
    let playing = chrome.get_playing_track();
    assert!(playing.is_playing);
    assert_eq!(
        playing.title,
        album.get_entries().row_data(0).unwrap().title
    );

    album.invoke_entry_clicked(3);
    settle();
    assert_eq!(
        chrome.get_playing_track().title,
        album.get_entries().row_data(3).unwrap().title
    );

    album.invoke_entry_heart_clicked(2);
    settle();
    assert!(album.get_entries().row_data(2).unwrap().loved);
    album.invoke_entry_heart_clicked(2);
    settle();
    assert!(!album.get_entries().row_data(2).unwrap().loved);

    album.invoke_play_options_clicked();
    settle();
    assert_eq!(album.get_menu(), AlbumMenu::Play);
    photograph(&ui, "album-play-menu");
    chrome.invoke_escape();
    assert_eq!(album.get_menu(), AlbumMenu::None);
    assert_eq!(
        chrome.get_route(),
        Route::Album,
        "Escape closed the menu only"
    );
    album.invoke_play_options_clicked();
    album.invoke_add_to_queue_clicked();
    settle();
    assert_eq!(album.get_menu(), AlbumMenu::None);
    assert_eq!(chrome.get_toast_message(), "Added to the queue");
    album.invoke_play_options_clicked();
    album.invoke_shuffle_now_clicked();
    settle();
    assert!(chrome.get_playing_track().is_playing);

    album.invoke_more_clicked();
    settle();
    assert_eq!(album.get_menu(), AlbumMenu::More);
    album.invoke_rated(4);
    settle();
    assert_eq!(album.get_rating(), 4);
    photograph(&ui, "album-more-menu");
    album.invoke_rated(4);
    settle();
    assert_eq!(
        album.get_rating(),
        0,
        "pressing the rating again takes it away"
    );
    album.invoke_menu_dismissed();

    assert_eq!(
        album.get_download_icon(),
        "check",
        "the sample device already keeps this album"
    );
    album.invoke_download_clicked();
    settle();
    assert_eq!(album.get_download_icon(), "check");
    assert_ne!(chrome.get_toast_message(), "Kept on this device");

    let first_paragraph = album.get_about();
    album.invoke_about_more_clicked();
    settle();
    assert!(album.get_about().len() > first_paragraph.len());
    assert!(album.get_about().contains("\n\n"), "the rest follows");
    photograph(&ui, "album-about-more");

    album.invoke_credit_clicked(0);
    settle();
    assert_eq!(chrome.get_route(), Route::Artist);
    chrome.invoke_escape();
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
    assert_eq!(album.get_title(), "Salt Meridian");

    album.invoke_similar_clicked(0);
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
    assert_ne!(album.get_title(), "Salt Meridian");

    album.invoke_booklet_clicked();
    settle();
    // The record like it has scans beside its booklet, so it asks which.
    assert_eq!(album.get_menu(), AlbumMenu::Booklets);
    album.invoke_choice_picked(0);
    settle();
    assert_eq!(chrome.get_route(), Route::Booklet);
}

#[test]
#[ignore = "needs a display"]
fn a_booklet_is_turned_page_by_page_and_closed() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let booklet = ui.global::<BookletPage>();

    open_album(&ui, FIRST_SAMPLE_ALBUM);
    click_on(&ui, "Booklet");
    assert_eq!(chrome.get_route(), Route::Booklet);
    assert_eq!(booklet.get_title(), FIRST_SAMPLE_ALBUM);
    assert_eq!(booklet.get_position(), "1 of 6");
    assert!(!booklet.get_has_previous());
    assert!(booklet.get_has_next());
    assert!(booklet.get_page().size().width > 0);
    photograph(&ui, "booklet");

    for _ in 0..3 {
        booklet.invoke_next_clicked();
        settle();
    }
    assert_eq!(booklet.get_position(), "4 of 6");
    assert!(booklet.get_page_not_drawn());
    booklet.invoke_try_again_clicked();
    settle();
    assert!(booklet.get_page_not_drawn(), "the sample never draws it");
    photograph(&ui, "booklet-not-drawn");
    booklet.invoke_previous_clicked();
    settle();
    assert!(!booklet.get_page_not_drawn());

    chrome.invoke_escape();
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
    click_on(&ui, "Booklet");
    assert_eq!(booklet.get_position(), "1 of 6", "opens at the cover again");
    booklet.invoke_closed();
    settle();
    assert_eq!(chrome.get_route(), Route::Album);
}

#[test]
#[ignore = "needs a display"]
fn keeping_an_album_puts_it_on_the_downloads_page() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let album = ui.global::<AlbumPage>();

    open_album(&ui, SECOND_SAMPLE_ALBUM);
    assert_eq!(album.get_download_icon(), "download");
    album.invoke_download_clicked();
    settle();
    assert_eq!(album.get_download_icon(), "check");
    assert_eq!(chrome.get_toast_message(), "Kept on this device");

    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Downloads);
    settle();
    assert_eq!(
        ui.global::<DownloadsPage>().get_albums().row_count(),
        KEPT_BY_THE_SAMPLE + 1
    );
}

#[test]
#[ignore = "needs a display"]
fn a_classical_album_shows_works_over_their_movements() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let album = ui.global::<AlbumPage>();

    open_album(&ui, CLASSICAL_ALBUM);
    assert_eq!(chrome.get_route(), Route::ClassicalAlbum);
    let entries: Vec<_> = album.get_entries().iter().collect();
    let works: Vec<_> = entries.iter().filter(|entry| entry.is_work).collect();
    assert_eq!(works.len(), 3, "the overture and the two symphonies");
    assert_eq!(entries.len(), 3 + 8);
    assert!(works[1].work.starts_with("Symphony No. 5"));
    assert!(works[1].credits.contains("Ludwig van Beethoven"));
    assert!(works[1].performed.starts_with("Performed"));
    photograph(&ui, "classical-album");

    album.invoke_entry_clicked(2);
    settle();
    assert!(chrome.get_playing_track().is_playing);
    // The row shows the movement under its work; the player has no work above it, so it names both.
    assert!(
        chrome
            .get_playing_track()
            .title
            .ends_with(entries[2].title.as_str())
    );

    chrome.invoke_escape();
    settle();
    open_album(&ui, SECOND_SAMPLE_ALBUM);
    assert_eq!(
        chrome.get_route(),
        Route::Album,
        "the next album is not classical"
    );
}

fn find_by_type(ui: &AppWindow, type_name: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(ui, type_name).collect()
}

#[test]
#[ignore = "needs a display"]
fn an_albums_record_header_and_menus_sit_inside_the_page() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    open_album(&ui, FIRST_SAMPLE_ALBUM);

    let names = ElementHandle::find_by_element_id(&ui, "RecordHeader::names-text")
        .next()
        .unwrap();
    let actions = find_by_type(&ui, "AlbumActions").remove(0);
    assert_eq!(
        names.absolute_position().x,
        actions.absolute_position().x,
        "the link starts where the words do"
    );

    let album = ui.global::<AlbumPage>();
    for window in [(DESKTOP.0, 900), (DESKTOP.0, 600), TABLET] {
        resize(&ui, window);
        for (menu, entries) in [(AlbumMenu::Play, 6.0), (AlbumMenu::More, 3.0)] {
            album.set_menu(menu);
            settle();
            let panel = find_by_type(&ui, "Panel")
                .into_iter()
                .find(|panel| panel.size().width == 240.0)
                .expect("the menu is drawn");
            let foot = panel.absolute_position().y + panel.size().height;
            assert!(foot <= window.1 as f32, "{menu:?} runs to {foot}");
            let right_edge = panel.absolute_position().x + panel.size().width;
            assert!(
                right_edge <= window.0 as f32,
                "{menu:?} runs out at {right_edge}"
            );
            assert!(
                panel.size().height < entries * 60.0,
                "{menu:?} is {} tall",
                panel.size().height
            );
        }
    }

    resize(&ui, PHONE);
    album.set_menu(AlbumMenu::None);
    settle();
    let facts = ElementHandle::find_by_element_id(&ui, "RecordHeader::facts-text")
        .next()
        .unwrap();
    let right_edge = facts.absolute_position().x + facts.size().width;
    assert!(
        right_edge <= PHONE.0 as f32,
        "facts cut off at {right_edge}"
    );
}

#[test]
#[ignore = "needs a display"]
fn an_album_with_a_motion_cover_moves_on_its_page_and_on_now_playing() {
    use crate::next::sample::{Sample, SamplePlayer};
    use crate::next::ui::PlayerPage;

    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(
        &ui,
        Sample::with_motion(crate::tests::MOTION),
        SamplePlayer::new(),
    );
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    open_album(&ui, FIRST_SAMPLE_ALBUM);
    let album = ui.global::<AlbumPage>();
    // Two pixels square, red then blue: the frames are told apart by their first pixel.
    let colour = |image: slint::Image| image.to_rgba8().map(|pixels| pixels.as_slice()[0].r);
    assert_eq!(album.get_motion().size().width, 2, "the cover moves");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..6 {
        seen.extend(colour(album.get_motion()).map(|red| red > 128));
        Timer::single_shot(Duration::from_millis(70), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
    }
    assert_eq!(seen.len(), 2, "both frames are shown");

    album.invoke_play_clicked();
    ui.global::<SharedChrome>().invoke_player_opened();
    settle();
    let player = ui.global::<PlayerPage>();
    assert_eq!(album.get_motion().size().width, 0, "left with its page");
    assert_eq!(player.get_motion().size().width, 2);
    ui.global::<SharedChrome>().invoke_play_pause();
    settle();
    let held = colour(player.get_motion());
    for _ in 0..4 {
        Timer::single_shot(Duration::from_millis(70), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
        assert_eq!(colour(player.get_motion()), held, "held while paused");
    }
    ui.global::<SharedChrome>().invoke_back();
    settle();
    assert_eq!(player.get_motion().size().width, 0);
}

#[test]
#[ignore = "needs a display"]
fn pressing_the_artist_under_the_title_opens_the_artist() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, PHONE);
    open_album(&ui, FIRST_SAMPLE_ALBUM);

    let names = ElementHandle::find_by_element_id(&ui, "RecordHeader::names-text")
        .next()
        .unwrap();
    let at = names.absolute_position();
    let position = LogicalPosition::new(at.x + 8.0, at.y + 8.0);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Artist);
}
