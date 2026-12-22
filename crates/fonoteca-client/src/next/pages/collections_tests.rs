//! Drives Genres, Tags, Folders, Playlists and History in a real window, by pointer and by their
//! callbacks, and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    ActionMenu, AppWindow, Chrome, FoldersPage, GenresPage, HistoryPage, HomePage, PlaylistDialog,
    PlaylistMenu, PlaylistPage, PlaylistsMenu, PlaylistsPage, Route, Selecting, SharedChrome,
    SidebarPage, SortDirection, TagsMenu, TagsPage,
};

const DESKTOP: (u32, u32) = (1440, 960);
const TABLET: (u32, u32) = (900, 960);
const PHONE: (u32, u32) = (412, 915);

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
    for (form_name, size) in [("tablet", TABLET), ("phone", PHONE), ("desktop", DESKTOP)] {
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

fn type_text(ui: &AppWindow, text: &str) {
    for letter in text.chars() {
        ui.window().dispatch_event(WindowEvent::KeyPressed {
            text: letter.into(),
        });
        ui.window().dispatch_event(WindowEvent::KeyReleased {
            text: letter.into(),
        });
    }
    settle();
}

fn press_escape(ui: &AppWindow) {
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    settle();
}

fn open(page: SidebarPage) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    ui.global::<SharedChrome>().invoke_page_selected(page);
    settle();
    ui
}

fn route(ui: &AppWindow) -> Route {
    ui.global::<Chrome>().get_route()
}

fn playing(ui: &AppWindow) -> String {
    ui.global::<Chrome>().get_playing_track().title.to_string()
}

fn crumbs(ui: &AppWindow) -> Vec<String> {
    let crumbs = ui.global::<SharedChrome>().get_crumbs();
    crumbs.iter().map(|crumb| crumb.to_string()).collect()
}

#[test]
#[ignore = "needs a display"]
fn genres_lead_to_a_genre_and_the_genres_under_it() {
    let ui = open(SidebarPage::Genres);
    let genres = ui.global::<GenresPage>();
    assert_eq!(genres.get_genres().row_count(), 7);
    photograph(&ui, "genres");

    click_on(&ui, "Jazz");
    assert_eq!(route(&ui), Route::Genre);
    assert_eq!(genres.get_title(), "Jazz");
    assert_eq!(genres.get_description(), "");
    assert_eq!(genres.get_subgenres().row_count(), 2);
    assert_eq!(crumbs(&ui), ["Genres", "Jazz"]);
    photograph(&ui, "genre");

    genres.invoke_subgenre_clicked(0);
    settle();
    assert_eq!(crumbs(&ui).len(), 2);
    assert!(!genres.get_description().is_empty());
    photograph(&ui, "subgenre");
    click_on(&ui, "Jazz");
    assert_eq!(genres.get_title(), "Jazz");

    genres.invoke_station_clicked(0);
    settle();
    assert_eq!(playing(&ui), "Jazz FM");
    genres.invoke_album_clicked(0);
    settle();
    assert_eq!(route(&ui), Route::Album);
    press_escape(&ui);
    assert_eq!(route(&ui), Route::Genre);
}

#[test]
#[ignore = "needs a display"]
fn tags_open_as_folders_and_songs_and_are_made_moved_and_deleted() {
    let ui = open(SidebarPage::Tags);
    let tags = ui.global::<TagsPage>();
    let top = tags.get_entries().row_count();
    assert_eq!(top, 18);
    photograph(&ui, "tags");

    click_on(&ui, "Mood");
    assert!(tags.get_folder_open());
    assert_eq!(tags.get_entries().row_count(), 3);
    assert_eq!(crumbs(&ui), ["Tags", "Mood"]);
    ui.global::<SharedChrome>().invoke_crumb_clicked(0);
    settle();
    assert!(!tags.get_folder_open());

    click_on(&ui, "New tag");
    assert!(tags.get_new_tag_open());
    photograph(&ui, "tags-new");
    resize(&ui, DESKTOP);
    type_text(&ui, "Spring");
    click_on(&ui, "Create");
    assert!(!tags.get_new_tag_open());
    assert_eq!(tags.get_entries().row_count(), top + 1);

    // The first tile by name is "Closers".
    tags.invoke_entry_menu_clicked(0, 400.0, 300.0);
    settle();
    assert_eq!(tags.get_menu(), TagsMenu::Entry);
    click_on(&ui, "Move to");
    assert_eq!(tags.get_menu(), TagsMenu::MoveTo);
    photograph(&ui, "tags-move");
    press_escape(&ui);
    assert_eq!(tags.get_menu(), TagsMenu::Entry);
    click_on(&ui, "Delete");
    assert!(tags.get_delete_open());
    tags.invoke_delete_confirmed();
    settle();
    assert_eq!(tags.get_entries().row_count(), top);

    click_on(&ui, "Dinner");
    assert_eq!(route(&ui), Route::Tag);
    let count = tags.get_tracks().row_count();
    assert!(count > 3);
    click_on(&ui, "Title");
    assert_eq!(
        tags.get_columns().row_data(0).unwrap().sort,
        SortDirection::Ascending
    );
    let first = tags.get_tracks().row_data(0).unwrap().title.to_string();
    click_on(&ui, &first);
    assert_eq!(playing(&ui), first);
    photograph(&ui, "tag");
}

#[test]
#[ignore = "needs a display"]
fn folders_lead_down_to_songs_that_play() {
    let ui = open(SidebarPage::Folders);
    let folders = ui.global::<FoldersPage>();
    assert_eq!(folders.get_folders().row_count(), 9);
    photograph(&ui, "folders");

    click_on(&ui, "Mara Eklund");
    assert_eq!(folders.get_title(), "Mara Eklund");
    assert!(!folders.get_showing_tracks());
    click_on(&ui, "Glass Orchard");
    assert!(folders.get_showing_tracks());
    assert_eq!(folders.get_tracks().row_count(), 8);
    assert_eq!(crumbs(&ui), ["Folders", "Mara Eklund", "Glass Orchard"]);
    photograph(&ui, "folder");

    let second = folders.get_tracks().row_data(1).unwrap().title.to_string();
    click_on(&ui, &second);
    assert_eq!(playing(&ui), second);
    // A folder reached from the bottom of a long one opens at its top.
    ui.global::<SharedChrome>().invoke_back();
    ui.global::<SharedChrome>().invoke_back();
    resize(&ui, (DESKTOP.0, 500));
    let position = LogicalPosition::new(800.0, 300.0);
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y: -600.0,
    });
    settle();
    click_on(&ui, "Wren Callaway");
    let snapshots = std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set");
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(DESKTOP.0, 500, pixels.as_bytes().to_vec())
        .unwrap()
        .save(PathBuf::from(snapshots).join("folder-after-scroll.png"))
        .unwrap();
    resize(&ui, DESKTOP);
    ui.global::<SharedChrome>().invoke_back();
    settle();
    click_on(&ui, "Mara Eklund");
    click_on(&ui, "Glass Orchard");
    ui.global::<SharedChrome>().invoke_crumb_clicked(1);
    settle();
    assert_eq!(folders.get_title(), "Mara Eklund");
    ui.global::<SharedChrome>().invoke_crumb_clicked(0);
    settle();
    assert_eq!(folders.get_folders().row_count(), 9);
}

#[test]
#[ignore = "needs a display"]
fn playlists_are_made_moved_and_open_into_folders() {
    let ui = open(SidebarPage::Playlists);
    let playlists = ui.global::<PlaylistsPage>();
    // Five folders and the two playlists in none of them.
    assert_eq!(playlists.get_entries().row_count(), 7);
    photograph(&ui, "playlists");

    playlists.invoke_more_clicked();
    settle();
    assert_eq!(playlists.get_menu(), PlaylistsMenu::New);
    photograph(&ui, "playlists-menu");
    click_on(&ui, "New playlist");
    click_on(&ui, "Name");
    type_text(&ui, "Gym");
    click_on(&ui, "Create");
    assert_eq!(playlists.get_entries().row_count(), 8);
    assert_eq!(ui.global::<Chrome>().get_playlists().row_count(), 6);

    click_on(&ui, "Moods");
    assert_eq!(playlists.get_title(), "Moods");
    assert_eq!(playlists.get_entries().row_count(), 2);
    playlists.invoke_entry_menu_clicked(0, 500.0, 300.0);
    settle();
    click_on(&ui, "Move to folder");
    assert_eq!(playlists.get_submenu_line(), 3);
    photograph(&ui, "playlists-move");
    // The first choice is the top.
    playlists.invoke_submenu_picked(0);
    settle();
    assert_eq!(playlists.get_entries().row_count(), 1);

    playlists.invoke_more_clicked();
    settle();
    assert_eq!(playlists.get_menu(), PlaylistsMenu::Folder);
    click_on(&ui, "Delete");
    assert_eq!(playlists.get_dialog(), PlaylistDialog::Delete);
    playlists.invoke_dialog_confirmed();
    settle();
    assert_eq!(playlists.get_title(), "Playlists");
    assert_eq!(playlists.get_entries().row_count(), 9);
}

#[test]
#[ignore = "needs a display"]
fn a_playlist_plays_selects_and_changes_its_songs_and_name() {
    let ui = open(SidebarPage::Home);
    ui.global::<SharedChrome>().invoke_playlist_selected(0);
    settle();
    let page = ui.global::<PlaylistPage>();
    assert_eq!(route(&ui), Route::Playlist);
    assert_eq!(page.get_title(), "Morning coffee");
    assert_eq!(ui.global::<SharedChrome>().get_current_playlist(), 0);
    assert_eq!(page.get_songs().row_count(), 24);
    photograph(&ui, "playlist");

    let second = page.get_songs().row_data(1).unwrap().title.to_string();
    click_on(&ui, &second);
    assert_eq!(playing(&ui), second);

    page.invoke_song_menu_clicked(2);
    settle();
    assert_eq!(page.get_menu(), PlaylistMenu::Song);
    photograph(&ui, "playlist-song-menu");
    click_on(&ui, "Remove from playlist");
    assert_eq!(page.get_songs().row_count(), 23);

    page.invoke_song_menu_clicked(0);
    settle();
    click_on(&ui, "Select");
    let selecting = ui.global::<Selecting>();
    assert!(selecting.get_open());
    assert_eq!(selecting.get_count(), "1 selected");
    photograph(&ui, "playlist-selected");
    press_escape(&ui);
    assert!(!selecting.get_open());

    page.invoke_more_clicked();
    settle();
    click_on(&ui, "Rename");
    assert_eq!(page.get_dialog(), PlaylistDialog::Rename);
    click_on(&ui, "Name");
    type_text(&ui, "!");
    page.invoke_dialog_confirmed();
    settle();
    assert_eq!(page.get_title(), "Morning coffee!");
    assert_eq!(
        ui.global::<Chrome>().get_playlists().row_data(0).unwrap(),
        "Morning coffee!"
    );

    page.invoke_more_clicked();
    settle();
    click_on(&ui, "Delete");
    page.invoke_dialog_confirmed();
    settle();
    assert_eq!(route(&ui), Route::Playlists);
    assert_eq!(ui.global::<SharedChrome>().get_current_playlist(), -1);
    assert_eq!(ui.global::<Chrome>().get_playlists().row_count(), 4);
}

#[test]
#[ignore = "needs a display"]
fn a_playlist_made_for_the_listener_is_kept_once() {
    let ui = open(SidebarPage::Home);
    ui.global::<HomePage>().invoke_banner_clicked(0);
    settle();
    let page = ui.global::<PlaylistPage>();
    assert_eq!(route(&ui), Route::CreatedForYou);
    assert_eq!(page.get_title(), "Weekly Jams");
    assert!(!page.get_saved());
    photograph(&ui, "created");
    click_on(&ui, "Save to library");
    assert!(page.get_saved());
    click_on(&ui, "Saved");
    assert_eq!(ui.global::<Chrome>().get_playlists().row_count(), 6);
}

#[test]
#[ignore = "needs a display"]
fn history_pages_through_what_was_played() {
    let ui = open(SidebarPage::History);
    let history = ui.global::<HistoryPage>();
    assert_eq!(history.get_entries().row_count(), 25);
    assert!(!history.get_has_previous_page());
    photograph(&ui, "history");

    let first = history.get_entries().row_data(0).unwrap();
    click_on(&ui, &first.title);
    assert_eq!(playing(&ui), first.title.as_str());
    history.invoke_next_page_clicked();
    history.invoke_next_page_clicked();
    settle();
    assert_eq!(history.get_entries().row_count(), 10);
    assert!(!history.get_has_next_page());
    history.invoke_previous_page_clicked();
    settle();
    assert!(history.get_has_next_page());
}

#[test]
#[ignore = "needs a display"]
fn a_genres_about_text_shelves_and_stations_lead_on() {
    let ui = open(SidebarPage::Genres);
    let genres = ui.global::<GenresPage>();
    click_on(&ui, "Jazz");
    genres.invoke_stations_see_all_clicked();
    settle();
    assert_eq!(route(&ui), Route::RadioGenre);
    assert_eq!(ui.global::<Chrome>().get_subject(), "jazz");
    ui.global::<SharedChrome>().invoke_back();
    settle();

    let cool = genres
        .get_subgenres()
        .iter()
        .position(|genre| genre.title == "Cool Jazz")
        .expect("Jazz has Cool Jazz under it");
    genres.invoke_subgenre_clicked(cool as i32);
    settle();
    assert!(genres.get_has_more());
    let cut = genres.get_description().to_string();
    genres.invoke_more_clicked();
    assert!(!genres.get_has_more());
    assert!(genres.get_description().len() > cut.len());
    assert!(genres.get_source_url().starts_with("https://"));

    genres.invoke_albums_see_all_clicked();
    genres.invoke_artists_see_all_clicked();
    assert!(genres.get_all_albums() && genres.get_all_artists());
    photograph(&ui, "genre-see-all");
    genres.invoke_albums_see_all_clicked();
    assert!(!genres.get_all_albums());

    genres.invoke_station_menu_clicked(0);
    let lines: Vec<_> = ui
        .global::<ActionMenu>()
        .get_lines()
        .iter()
        .map(|line| line.label.to_string())
        .collect();
    assert_eq!(lines, ["Play", "Save to my stations"]);
    ui.global::<ActionMenu>().invoke_picked(1);
    settle();
    assert_eq!(ui.global::<Chrome>().get_toast_message(), "Saved");
}

#[test]
#[ignore = "needs a display"]
fn one_cover_fills_the_picture_a_playlist_of_it_has() {
    let ui = open(SidebarPage::Playlists);
    ui.global::<SharedChrome>().invoke_playlist_selected(0);
    settle();
    let page = ui.global::<PlaylistPage>();
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(4, 4);
    pixels.make_mut_slice().fill(slint::Rgba8Pixel {
        r: 255,
        g: 0,
        b: 255,
        a: 255,
    });
    let magenta = slint::Image::from_rgba8(pixels);
    let magenta_pixels = |count: usize| {
        let covers = vec![magenta.clone(); count];
        page.set_covers(std::rc::Rc::new(slint::VecModel::from(covers)).into());
        settle();
        let shot = ui.window().take_snapshot().unwrap();
        shot.as_slice()
            .iter()
            .filter(|pixel| (pixel.r, pixel.g, pixel.b) == (255, 0, 255))
            .count()
    };
    let four = magenta_pixels(4);
    assert!(four > 10_000, "the picture is on screen: {four}");
    for count in [1, 2, 3] {
        assert!(
            magenta_pixels(count) * 10 > four * 9,
            "{count} covers fill it"
        );
    }
}
