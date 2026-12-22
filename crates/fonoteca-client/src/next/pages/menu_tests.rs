//! The menus, selections and tags the pages gained: each driven through its page's global, with
//! the sample library.

use std::time::Duration;

use slint::{ComponentHandle, Model, PhysicalSize, Timer};

use crate::next::ui::{
    ActionMenu, ActionShape, AppWindow, ArtistPage, ArtistsPage, Chrome, HistoryPage, HomePage,
    HomeShelf, PickList, PlayerPage, PlaylistPage, PlaylistsPage, Route, SearchPage, Selecting,
    SharedChrome, SidebarPage, TagsPage, TracksMenu, TracksPage,
};

const DESKTOP: PhysicalSize = PhysicalSize {
    width: 1440,
    height: 900,
};
const PHONE: PhysicalSize = PhysicalSize {
    width: 412,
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

fn go(ui: &AppWindow, page: SidebarPage) {
    ui.global::<SharedChrome>().invoke_page_selected(page);
    settle();
}

/// Writes the window as a PNG to $SNAPSHOT_DIR, where one is set.
fn photograph(ui: &AppWindow, name: &str) {
    let Ok(directory) = std::env::var("SNAPSHOT_DIR") else {
        return;
    };
    let size = ui.window().size();
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(size.width, size.height, pixels.as_bytes().to_vec())
        .unwrap()
        .save(std::path::Path::new(&directory).join(format!("{name}.png")))
        .unwrap();
}

fn lines(ui: &AppWindow) -> Vec<String> {
    let menu = ui.global::<ActionMenu>();
    if menu.get_shape() != ActionShape::Menu {
        return Vec::new();
    }
    menu.get_lines()
        .iter()
        .map(|line| line.label.to_string())
        .collect()
}

fn pick(ui: &AppWindow, label: &str) {
    let at = lines(ui)
        .iter()
        .position(|line| line == label)
        .unwrap_or_else(|| panic!("no line {label:?} in {:?}", lines(ui)));
    ui.global::<ActionMenu>().invoke_picked(at as i32);
    settle();
}

fn answer(ui: &AppWindow, name: &str) {
    let menu = ui.global::<ActionMenu>();
    assert_eq!(menu.get_shape(), ActionShape::Question);
    menu.set_name(name.into());
    menu.invoke_confirmed();
    settle();
}

fn closed(ui: &AppWindow) -> bool {
    ui.global::<ActionMenu>().get_shape() == ActionShape::None
}

#[test]
#[ignore = "needs a display"]
fn tracks_are_rated_selected_tagged_and_marked_while_they_play() {
    let ui = open_app();
    go(&ui, SidebarPage::Tracks);
    let tracks = ui.global::<TracksPage>();
    tracks.invoke_columns_clicked();
    let rating = tracks
        .get_column_choices()
        .iter()
        .position(|choice| choice.label == "Rating")
        .expect("Rating can be shown");
    tracks.invoke_column_toggled(rating as i32, true);
    tracks.invoke_columns_done();
    settle();
    assert!(tracks.get_rating_column() >= 0);
    tracks.invoke_rated(0, 4);
    settle();
    assert_eq!(tracks.get_tracks().row_data(0).unwrap().rating, 4);
    photograph(&ui, "tracks-stars");

    tracks.invoke_menu_clicked(0);
    tracks.invoke_select_clicked();
    let selecting = ui.global::<Selecting>();
    assert_eq!(selecting.get_count(), "1 selected");
    assert_eq!(tracks.get_menu(), TracksMenu::None);
    selecting.invoke_picked(PickList::Tracks, 0, 1, false);
    assert_eq!(selecting.get_count(), "2 selected");
    photograph(&ui, "tracks-selected");
    selecting.invoke_menu_clicked();
    settle();
    assert_eq!(lines(&ui)[0], "Play now");
    photograph(&ui, "tracks-selection-menu");

    pick(&ui, "Tags");
    let tag = lines(&ui)[0].clone();
    photograph(&ui, "tags-ticks");
    let ticked = || {
        ui.global::<ActionMenu>()
            .get_lines()
            .row_data(0)
            .unwrap()
            .checked
    };
    let before = ticked();
    pick(&ui, &tag);
    assert_ne!(ticked(), before, "the tick follows, and the menu stays up");
    assert_eq!(
        selecting.get_count(),
        "2 selected",
        "tagging keeps what is picked"
    );
    pick(&ui, "New tag…");
    answer(&ui, "Zebra");
    assert!(closed(&ui));

    tracks.invoke_menu_clicked(0);
    tracks.invoke_select_clicked();
    assert_eq!(selecting.get_count(), "1 selected");
    ui.global::<Chrome>().invoke_escape();
    assert_eq!(selecting.get_count(), "", "Escape lets the selection go");
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Tracks);

    tracks.invoke_track_clicked(2);
    settle();
    let playing = tracks.get_tracks().row_data(2).unwrap().id;
    assert_eq!(ui.global::<Chrome>().get_playing_id(), playing);
    photograph(&ui, "tracks-playing");
}

#[test]
#[ignore = "needs a display"]
fn the_player_bar_menu_rates_and_shows_details() {
    let ui = open_app();
    let shared = ui.global::<SharedChrome>();
    shared.invoke_play_pause();
    settle();
    shared.invoke_more_clicked();
    let menu = ui.global::<ActionMenu>();
    assert!(menu.get_low());
    photograph(&ui, "player-menu");
    for label in [
        "Play next",
        "Start radio",
        "Rate",
        "Add to playlist",
        "Tags",
        "Details",
    ] {
        assert!(lines(&ui).iter().any(|line| line == label), "{label}");
    }
    pick(&ui, "Rate");
    assert!(menu.get_stars() >= 0);
    photograph(&ui, "player-menu-stars");
    menu.invoke_rated(3);
    settle();
    assert!(closed(&ui));
    shared.invoke_more_clicked();
    pick(&ui, "Rate");
    assert_eq!(menu.get_stars(), 3);
    ui.global::<Chrome>().invoke_escape();
    assert!(closed(&ui));
    shared.invoke_more_clicked();
    pick(&ui, "Details");
    assert_eq!(menu.get_shape(), ActionShape::Details);
    photograph(&ui, "player-details");
    ui.global::<Chrome>().invoke_escape();
    assert!(closed(&ui));

    ui.window().set_size(PHONE);
    settle();
    shared.invoke_more_clicked();
    photograph(&ui, "player-menu-phone");
}

#[test]
#[ignore = "needs a display"]
fn playlists_are_selected_and_folders_are_made_and_renamed() {
    let ui = open_app();
    go(&ui, SidebarPage::Playlists);
    let playlists = ui.global::<PlaylistsPage>();
    let titles = || -> Vec<String> {
        playlists
            .get_entries()
            .iter()
            .map(|entry| entry.title.to_string())
            .collect()
    };
    playlists.invoke_new_folder_clicked();
    answer(&ui, "Aaa new");
    assert!(
        titles().iter().any(|title| title == "Aaa new"),
        "{:?}",
        titles()
    );

    let folder = titles().iter().position(|title| title == "Moods").unwrap();
    playlists.invoke_entry_clicked(folder as i32);
    settle();
    playlists.invoke_rename_clicked();
    assert_eq!(ui.global::<ActionMenu>().get_name(), "Moods");
    answer(&ui, "Feelings");
    assert_eq!(playlists.get_title(), "Feelings");

    playlists.invoke_entry_menu_clicked(0, 300.0, 300.0);
    photograph(&ui, "playlist-tile-menu");
    playlists.invoke_select_clicked();
    let selecting = ui.global::<Selecting>();
    assert!(selecting.get_open());
    selecting.invoke_picked(PickList::Playlists, 0, 1, false);
    assert_eq!(selecting.get_count(), "2 selected");
    photograph(&ui, "playlists-selected");
    selecting.invoke_menu_clicked();
    settle();
    assert!(lines(&ui).iter().any(|line| line == "Move to folder"));
    pick(&ui, "Move to folder");
    pick(&ui, "Playlists");
    settle();
    assert!(!selecting.get_open());
}

#[test]
#[ignore = "needs a display"]
fn a_playlist_song_has_rate_details_and_tags_and_the_table_its_columns() {
    let ui = open_app();
    ui.global::<SharedChrome>().invoke_playlist_selected(0);
    settle();
    let playlist = ui.global::<PlaylistPage>();
    let columns = playlist.get_columns().row_count();
    playlist.invoke_columns_clicked();
    pick(&ui, "Year");
    assert_eq!(playlist.get_columns().row_count(), columns + 1);
    ui.global::<Chrome>().invoke_escape();

    playlist.invoke_song_menu_clicked(0);
    photograph(&ui, "playlist-song-menu");
    playlist.invoke_rate_clicked();
    ui.global::<ActionMenu>().invoke_rated(5);
    settle();
    playlist.invoke_song_menu_clicked(0);
    playlist.invoke_details_clicked();
    assert_eq!(ui.global::<ActionMenu>().get_shape(), ActionShape::Details);
    ui.global::<Chrome>().invoke_escape();
    playlist.invoke_song_menu_clicked(0);
    playlist.invoke_tags_clicked();
    settle();
    assert!(lines(&ui).iter().any(|line| line == "New tag…"));
}

#[test]
#[ignore = "needs a display"]
fn a_tag_is_renamed_from_its_menu_and_from_its_page() {
    let ui = open_app();
    go(&ui, SidebarPage::Tags);
    let tags = ui.global::<TagsPage>();
    let title = |at: usize| tags.get_entries().row_data(at).unwrap().title.to_string();
    let first = title(0);
    tags.invoke_entry_menu_clicked(0, 300.0, 300.0);
    tags.invoke_rename_clicked();
    assert_eq!(ui.global::<ActionMenu>().get_name(), first.as_str());
    answer(&ui, "Aardvark");
    assert_eq!(title(0), "Aardvark");
    tags.invoke_entry_clicked(0);
    settle();
    tags.invoke_track_menu_clicked(0);
    assert!(
        lines(&ui).iter().any(|line| line == "Tags"),
        "{:?}",
        lines(&ui)
    );
    ui.global::<Chrome>().invoke_escape();
    tags.invoke_tag_menu_clicked();
    pick(&ui, "Rename");
    answer(&ui, "Badger");
    assert_eq!(tags.get_tag_name(), "Badger");
}

#[test]
#[ignore = "needs a display"]
fn home_history_search_and_artists_open_their_menus() {
    let ui = open_app();
    let escape = || ui.global::<Chrome>().invoke_escape();

    go(&ui, SidebarPage::Home);
    ui.global::<HomePage>()
        .invoke_tile_menu_clicked(HomeShelf::RecentlyAdded, 0);
    settle();
    assert_eq!(lines(&ui)[..2], ["Play now", "Start radio"]);
    photograph(&ui, "home-tile-menu");
    escape();

    go(&ui, SidebarPage::History);
    ui.global::<HistoryPage>().invoke_entry_menu_clicked(0);
    assert!(
        lines(&ui).iter().any(|line| line == "Go to album"),
        "{:?}",
        lines(&ui)
    );
    escape();

    ui.global::<SharedChrome>().invoke_search();
    settle();
    let search = ui.global::<SearchPage>();
    search.invoke_query_edited("a".into());
    settle();
    search.invoke_track_menu_clicked(0);
    assert!(
        lines(&ui).iter().any(|line| line == "Add to queue"),
        "{:?}",
        lines(&ui)
    );
    escape();

    go(&ui, SidebarPage::Artists);
    ui.global::<ArtistsPage>().invoke_artist_clicked(0);
    settle();
    let artist = ui.global::<ArtistPage>();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Artist);
    let members = artist.get_about_shelves().row_data(0).unwrap();
    assert_eq!(members.title, "Members");
    artist.invoke_track_menu_clicked(0);
    assert!(
        lines(&ui).iter().any(|line| line == "Go to album"),
        "{:?}",
        lines(&ui)
    );
    escape();
    artist.invoke_overview_menu_clicked(0, 0);
    settle();
    assert_eq!(lines(&ui)[0], "Play now");
    escape();
    artist.invoke_play_options_clicked();
    settle();
    assert_eq!(lines(&ui)[0], "Shuffle now");
}

#[test]
#[ignore = "needs a display"]
fn a_queue_selection_moves_to_the_end() {
    let ui = open_app();
    let shared = ui.global::<SharedChrome>();
    shared.invoke_play_pause();
    shared.invoke_queue_clicked();
    settle();
    let player = ui.global::<PlayerPage>();
    let titles = || -> Vec<String> {
        player
            .get_entries()
            .iter()
            .map(|entry| entry.title.to_string())
            .collect()
    };
    let songs: Vec<usize> = player
        .get_entries()
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.kind == crate::next::ui::QueueEntryKind::Song)
        .map(|(at, _)| at)
        .collect();
    let chosen = songs[2];
    let title = titles()[chosen].clone();
    player.invoke_menu_clicked(chosen as i32, 300.0);
    let select = player
        .get_menu_entries()
        .iter()
        .position(|entry| entry.label == "Select")
        .unwrap();
    player.invoke_menu_picked(select as i32);
    settle();
    player.invoke_selection_menu_clicked();
    photograph(&ui, "queue-selection-menu");
    let labels: Vec<_> = player
        .get_selection_menu_entries()
        .iter()
        .map(|entry| entry.label.to_string())
        .collect();
    assert_eq!(
        labels,
        [
            "Play next",
            "Move to the end",
            "Remove from queue",
            "Add to playlist",
            "Tags"
        ]
    );
    player.invoke_selection_menu_picked(1);
    settle();
    assert_eq!(titles().last(), Some(&title));
}

#[test]
#[ignore = "needs a display"]
fn a_love_given_from_the_players_menu_shows_on_the_open_page() {
    use crate::next::ui::{AlbumPage, AlbumsPage};

    let ui = open_app();
    go(&ui, SidebarPage::Albums);
    ui.global::<AlbumsPage>().invoke_album_clicked(0);
    settle();
    let album = ui.global::<AlbumPage>();
    album.invoke_play_clicked();
    settle();
    let loved = || album.get_entries().row_data(0).unwrap().loved;
    let before = loved();
    ui.global::<SharedChrome>().invoke_more_clicked();
    pick(&ui, if before { "Unlove" } else { "Love" });
    assert_ne!(loved(), before);
}

#[test]
#[ignore = "needs a display"]
fn every_tile_that_draws_a_menu_opens_one() {
    use crate::next::ui::{AlbumPage, AlbumsPage, ComposersPage};

    let ui = open_app();
    let close = || ui.global::<Chrome>().invoke_escape();
    let opened = |what: &str| {
        settle();
        assert!(!lines(&ui).is_empty(), "no menu for {what}");
        close();
    };
    go(&ui, SidebarPage::Artists);
    ui.global::<ArtistsPage>().invoke_artist_menu_clicked(0);
    opened("an artist");
    go(&ui, SidebarPage::Composers);
    ui.global::<ComposersPage>().invoke_composer_menu_clicked(0);
    opened("a composer");
    go(&ui, SidebarPage::Albums);
    ui.global::<AlbumsPage>().invoke_album_clicked(0);
    settle();
    let album = ui.global::<AlbumPage>();
    album.invoke_similar_menu_clicked(0);
    opened("a similar album");
    album.invoke_credit_menu_clicked(0);
    opened("a credit");
    go(&ui, SidebarPage::Home);
    ui.global::<HomePage>()
        .invoke_tile_menu_clicked(HomeShelf::SavedStations, 0);
    opened("a saved station");
}
