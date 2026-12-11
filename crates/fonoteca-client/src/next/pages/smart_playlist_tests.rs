//! Drives the smart playlist editor in a real window through its callbacks.

use std::time::Duration;

use slint::{ComponentHandle, Model, Timer};

use crate::next::ui::{
    AppWindow, Chrome, PlaylistPage, PlaylistsPage, Route, SharedChrome, SidebarPage,
    SmartPlaylistPage,
};

fn settle() {
    Timer::single_shot(Duration::from_millis(300), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

#[test]
#[ignore = "needs a display"]
fn a_smart_playlist_is_made_and_its_rules_edited() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Playlists);
    settle();
    let chrome = ui.global::<Chrome>();
    let editor = ui.global::<SmartPlaylistPage>();
    let before = chrome.get_playlists().row_count();

    ui.global::<PlaylistsPage>()
        .invoke_new_smart_playlist_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::SmartPlaylist);
    assert!(editor.get_is_new());
    assert!(!editor.get_can_save());
    editor.invoke_name_edited("Jazz only".into());
    editor.invoke_rule_value_edited(0, "Jazz".into());
    assert!(editor.get_can_save());
    editor.invoke_order_clicked();
    assert!(editor.get_choices().row_count() > 0);
    chrome.invoke_escape();
    assert_eq!(editor.get_choices().row_count(), 0);

    editor.invoke_save();
    settle();
    assert_eq!(chrome.get_route(), Route::Playlist);
    assert_eq!(chrome.get_playlists().row_count(), before + 1);
    let page = ui.global::<PlaylistPage>();
    assert!(page.get_smart());
    assert_eq!(page.get_title(), "Jazz only");

    page.invoke_edit_rules_clicked();
    settle();
    assert!(!editor.get_is_new());
    assert_eq!(editor.get_name(), "Jazz only");
    assert_eq!(editor.get_rules().row_data(0).unwrap().value, "Jazz");

    editor.invoke_save_as_normal_playlist();
    settle();
    assert_eq!(chrome.get_route(), Route::Playlists);
    assert_eq!(chrome.get_playlists().row_count(), before + 2);
}
