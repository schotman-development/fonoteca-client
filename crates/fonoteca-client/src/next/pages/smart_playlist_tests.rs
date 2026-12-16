//! Drives the smart playlist editor in a real window through its callbacks.

use std::time::Duration;

use slint::{ComponentHandle, Model, Timer};

use crate::next::ui::{
    AppWindow, Chrome, FilterEditor, PlaylistPage, PlaylistsPage, Route, SharedChrome, SidebarPage,
    SmartPlaylistPage, TracksPage,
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

fn labels(choices: slint::ModelRc<crate::next::ui::ListChoice>) -> Vec<String> {
    choices
        .iter()
        .map(|choice| choice.label.to_string())
        .collect()
}

fn position_of(labels: &[String], wanted: &str) -> i32 {
    labels
        .iter()
        .position(|label| label == wanted)
        .unwrap_or_else(|| panic!("no {wanted} in {labels:?}")) as i32
}

#[test]
#[ignore = "needs a display"]
fn the_editor_offers_every_field_comparison_and_order_the_old_one_does() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Playlists);
    settle();
    ui.global::<PlaylistsPage>()
        .invoke_new_smart_playlist_clicked();
    settle();
    let editor = ui.global::<SmartPlaylistPage>();
    editor.invoke_name_edited("Nineties".into());

    editor.invoke_rule_field_clicked(0);
    let fields = labels(editor.get_choices());
    assert_eq!(fields.len(), 19, "twenty fields, but moods are not offered");
    editor.invoke_choice_picked(position_of(&fields, "Year"));
    editor.invoke_rule_operator_clicked(0);
    let operators = labels(editor.get_choices());
    assert_eq!(
        operators,
        ["is", "is not", "more than", "less than", "between"]
    );
    editor.invoke_choice_picked(position_of(&operators, "between"));
    assert!(!editor.get_can_save(), "a range with no value");
    editor.invoke_rule_value_edited(0, "1990 - 1999".into());
    assert!(editor.get_can_save());

    editor.invoke_rule_added();
    editor.invoke_rule_field_clicked(1);
    editor.invoke_choice_picked(position_of(&fields, "Last played"));
    editor.invoke_rule_operator_clicked(1);
    let operators = labels(editor.get_choices());
    assert_eq!(
        operators,
        ["in the last", "not in the last", "before", "after", "never"]
    );
    editor.invoke_choice_picked(position_of(&operators, "in the last"));
    editor.invoke_rule_value_edited(1, "3 months".into());
    editor.invoke_match_clicked();
    assert_eq!(editor.get_match_label(), "any");

    editor.invoke_order_clicked();
    let orders = labels(editor.get_choices());
    assert_eq!(orders.len(), 19);
    editor.invoke_choice_picked(position_of(&orders, "Highest rated"));
    assert_eq!(editor.get_order_label(), "Highest rated");
    editor.invoke_limit_edited("40".into());

    editor.invoke_save();
    settle();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Playlist);
    ui.global::<PlaylistPage>().invoke_edit_rules_clicked();
    settle();
    assert_eq!(editor.get_rules().row_count(), 2);
    let first = editor.get_rules().row_data(0).unwrap();
    assert_eq!(
        (
            first.field.as_str(),
            first.operator.as_str(),
            first.value.as_str()
        ),
        ("Year", "between", "1990 - 1999")
    );
    let second = editor.get_rules().row_data(1).unwrap();
    assert_eq!(
        (second.operator.as_str(), second.value.as_str()),
        ("in the last", "3 months")
    );
    assert_eq!(editor.get_match_label(), "any");
    assert_eq!(editor.get_order_label(), "Highest rated");
    assert_eq!(editor.get_limit(), "40");
}

#[test]
#[ignore = "needs a display"]
fn a_playlist_with_a_group_of_rules_keeps_it_through_an_edit() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Playlists);
    settle();
    // The sample's smart playlist is Focus, and its rules hold a group of two genres.
    let names: Vec<_> = ui.global::<Chrome>().get_playlists().iter().collect();
    let focus = names.iter().position(|name| name == "Focus").unwrap();
    ui.global::<SharedChrome>()
        .invoke_playlist_selected(focus as i32);
    settle();
    assert!(ui.global::<PlaylistPage>().get_smart());
    ui.global::<PlaylistPage>().invoke_edit_rules_clicked();
    settle();
    let editor = ui.global::<SmartPlaylistPage>();
    assert_eq!(editor.get_rules().row_count(), 1);
    assert!(
        editor
            .get_kept_note()
            .starts_with("1 group of rules kept as they are.")
    );
    assert_eq!(editor.get_order_label(), "Most played");
    assert!(editor.get_can_save());
    let name = editor.get_name();
    editor.invoke_limit_edited("12".into());
    editor.invoke_save();
    settle();
    ui.global::<PlaylistPage>().invoke_edit_rules_clicked();
    settle();
    assert_eq!(editor.get_name(), name);
    assert_eq!(editor.get_limit(), "12");
    assert!(
        editor
            .get_kept_note()
            .starts_with("1 group of rules kept as they are.")
    );
}

#[test]
#[ignore = "needs a display"]
fn the_tracks_filters_are_kept_as_a_smart_playlist() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    let tracks = ui.global::<TracksPage>();
    assert_eq!(tracks.get_smart_playlist_offer(), "", "no filters, no link");

    let filters = ui.global::<FilterEditor>();
    tracks.invoke_filters_clicked();
    filters.invoke_rule_added();
    let fields = labels(filters.get_field_choices());
    filters.invoke_field_picked(position_of(&fields, "Title"));
    filters.invoke_rule_value_edited(0, "Ines".into());
    filters.invoke_filters_done();
    settle();
    assert_eq!(tracks.get_smart_playlist_offer(), "Save as smart playlist");

    tracks.invoke_smart_playlist_offered();
    settle();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::SmartPlaylist);
    let editor = ui.global::<SmartPlaylistPage>();
    assert!(editor.get_is_new());
    let rule = editor.get_rules().row_data(0).unwrap();
    assert_eq!(
        (rule.field.as_str(), rule.value.as_str()),
        ("Title", "Ines")
    );
    editor.invoke_name_edited("Ines".into());
    assert!(editor.get_can_save());
    editor.invoke_save();
    settle();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Playlist);
    assert!(ui.global::<PlaylistPage>().get_smart());
}

#[test]
#[ignore = "needs a display"]
fn a_filter_that_has_no_smart_rule_is_said_not_made_into_one() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SharedChrome>()
        .invoke_page_selected(SidebarPage::Tracks);
    settle();
    let tracks = ui.global::<TracksPage>();
    let filters = ui.global::<FilterEditor>();
    tracks.invoke_filters_clicked();
    filters.invoke_rule_added();
    let fields = labels(filters.get_field_choices());
    filters.invoke_field_picked(position_of(&fields, "Track"));
    // From "between" to "is", which one number fills.
    filters.invoke_rule_operator_clicked(0);
    filters.invoke_rule_value_edited(0, "3".into());
    filters.invoke_filters_done();
    settle();
    tracks.invoke_smart_playlist_offered();
    settle();
    assert_eq!(ui.global::<Chrome>().get_route(), Route::Tracks);
    assert!(ui.global::<Chrome>().get_toast_message().contains("Track"));
}
