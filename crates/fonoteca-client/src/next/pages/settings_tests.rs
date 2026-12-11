//! Drives the settings, sound and account pages in a real window, and photographs them.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ui::{
    AccentColour, AccountPage, AppWindow, Chrome, ColourScheme, Route, SeekLook, SettingsPage,
    SharedChrome, SoundPage,
};

const DESKTOP: (u32, u32) = (1440, 960);
const PHONE: (u32, u32) = (412, 915);
/// Mirrors Theme.settings-list-breakpoint, which Rust cannot read.
const BREAKPOINT_WITH_LIST: u32 = 1250;

fn settle_for(milliseconds: u64) {
    Timer::single_shot(Duration::from_millis(milliseconds), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn settle() {
    settle_for(300);
}

fn resize(ui: &AppWindow, (width, height): (u32, u32)) {
    ui.window().set_size(PhysicalSize::new(width, height));
    settle();
}

fn photograph(ui: &AppWindow, name: &str) {
    let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    for (form_name, size) in [("phone", PHONE), ("desktop", DESKTOP)] {
        resize(ui, size);
        let pixels = ui.window().take_snapshot().unwrap();
        image::RgbaImage::from_raw(size.0, size.1, pixels.as_bytes().to_vec())
            .unwrap()
            .save(directory.join(format!("{name}-{form_name}.png")))
            .unwrap();
    }
}

fn center(element: &ElementHandle) -> LogicalPosition {
    let (at, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn click(ui: &AppWindow, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn type_text(ui: &AppWindow, text: &str) {
    for letter in text.chars() {
        let text: slint::SharedString = letter.into();
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        settle_for(150);
    }
}

fn escape(ui: &AppWindow) {
    type_text(ui, &slint::SharedString::from(Key::Escape));
    settle();
}

/// Presses the box under a text field's name, which is all that carries the name.
fn click_box(ui: &AppWindow, label: &str) {
    let name = ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label}"));
    let (at, size) = (name.absolute_position(), name.size());
    click(
        ui,
        LogicalPosition::new(at.x + 40.0, at.y + size.height + 22.0),
    );
}

#[test]
#[ignore = "needs a display"]
fn settings_sound_and_account_work() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    resize(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    let settings = ui.global::<SettingsPage>();
    let sound = ui.global::<SoundPage>();
    let account = ui.global::<AccountPage>();
    let open = |index: i32| {
        settings.invoke_settings_page_selected(index);
        settle();
    };

    ui.global::<SharedChrome>().invoke_settings();
    settle();
    photograph(&ui, "settings");
    settings.invoke_page_opened(0);
    settle();
    assert_eq!(chrome.get_route(), Route::SettingLibrary);
    assert_eq!(settings.get_library_status(), "9557 items scanned.");
    photograph(&ui, "settings-library");
    settings.invoke_scan_clicked();
    settle();
    assert!(settings.get_scanning());
    settle_for(7_000);
    assert!(!settings.get_scanning(), "the poll sees the scan end");

    open(1);
    assert!(settings.get_has_token());
    settings.invoke_token_removed();
    settle();
    assert_eq!(settings.get_listenbrainz_status(), "No token is set.");
    settings.set_token("short".into());
    settings.invoke_token_saved();
    settle();
    assert!(settings.get_token_refused());
    photograph(&ui, "settings-listenbrainz");
    settings.set_token("a-long-enough-token".into());
    settings.invoke_token_saved();
    settle();
    assert!(settings.get_has_token() && !settings.get_token_refused());
    assert_eq!(settings.get_token(), "");

    open(2);
    settings.invoke_accent_picked(AccentColour::Teal);
    assert_eq!(settings.get_accent_name(), "Teal");
    settings.invoke_seek_look_picked(SeekLook::SimpleBar);
    assert_eq!(
        ui.global::<SharedChrome>().get_seek_look(),
        SeekLook::SimpleBar
    );
    photograph(&ui, "settings-appearance");
    settings.invoke_scheme_picked(ColourScheme::Dark);
    photograph(&ui, "settings-appearance-dark");
    settings.invoke_scheme_picked(ColourScheme::Light);

    open(3);
    photograph(&ui, "settings-playback");
    settings.invoke_leveling_clicked();
    assert_eq!(settings.get_picker_title(), "Volume leveling");
    photograph(&ui, "settings-playback-leveling");
    settings.invoke_picked(2);
    assert_eq!(settings.get_leveling_value(), "By album");
    assert_eq!(settings.get_picker_title(), "");
    settings.invoke_streaming_clicked();
    photograph(&ui, "settings-playback-streaming");
    escape(&ui);
    assert_eq!(settings.get_picker_title(), "");
    assert_eq!(chrome.get_route(), Route::SettingPlayback);
    settings.invoke_mobile_format_clicked();
    settings.invoke_picked(2);
    assert_eq!(settings.get_mobile_format(), "Opus");
    assert_eq!(settings.get_mobile_bitrate(), "320 kbit/s");
    settings.invoke_keep_playing_toggled(true);
    assert!(settings.get_keep_playing());

    open(4);
    assert!(settings.get_has_downloads());
    photograph(&ui, "settings-downloads");
    settings.invoke_size_limit_clicked();
    settings.invoke_picked(2);
    assert_eq!(settings.get_size_limit_value(), "5 GB");
    settings.invoke_remove_all_confirmed();
    settle();
    assert!(settings.get_has_downloads(), "nothing was asked");
    settings.invoke_remove_all_clicked();
    photograph(&ui, "settings-downloads-remove");
    settings.invoke_remove_all_confirmed();
    settle();
    assert_eq!(settings.get_used_label(), "Nothing is downloaded.");
    assert!(!settings.get_has_downloads());

    open(6);
    settings.invoke_lookup_toggled(true);
    assert!(settings.get_lookup_on());
    photograph(&ui, "settings-lyrics");

    open(5);
    assert_eq!(chrome.get_route(), Route::SettingSound);
    assert_eq!(sound.get_preset(), "Headphones");
    assert_eq!(sound.get_bands().row_count(), 3);
    photograph(&ui, "sound");
    resize(&ui, (1440, 1600));
    // Drag the second band's point on the graph.
    let from = ElementHandle::find_by_element_type_name(&ui, "BandBadge")
        .next()
        .map(|badge| center(&badge))
        .expect("the graph has points");
    let to = LogicalPosition::new(from.x + 80.0, from.y + 30.0);
    let before = sound.get_bands().row_data(0).unwrap();
    let button = PointerEventButton::Left;
    ui.window().dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    for step in 1..=8 {
        let part = step as f32 / 8.0;
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(
                from.x + (to.x - from.x) * part,
                from.y + (to.y - from.y) * part,
            ),
        });
        settle_for(50);
    }
    ui.window().dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button,
    });
    settle();
    let after = sound.get_bands().row_data(0).unwrap();
    assert_ne!(before.hertz, after.hertz, "the drag moved the band");
    assert_ne!(before.gain, after.gain);
    assert!(sound.get_picked_band().starts_with("Band 1:"));
    assert!(!sound.get_preset_first_note().is_empty());
    photograph(&ui, "sound-dragged");
    resize(&ui, (1440, 1600));

    // Typing in the preamp box keeps the keyboard.
    click_box(&ui, "Preamp, dB");
    let typed_before = sound.get_preamp();
    type_text(&ui, "12");
    assert_eq!(sound.get_preamp().len(), typed_before.len() + 2);
    resize(&ui, DESKTOP);

    sound.invoke_headroom_clicked();
    assert!(sound.get_headroom_open());
    photograph(&ui, "sound-headroom");
    sound.invoke_headroom_picked(2);
    assert_eq!(sound.get_headroom_value(), "−2 dB");
    sound.invoke_preset_menu_clicked();
    photograph(&ui, "sound-menu");
    let labels: Vec<_> = sound.get_preset_actions().iter().map(|a| a.label).collect();
    let link = labels.iter().position(|l| l == "Link a device").unwrap();
    resize(&ui, DESKTOP);
    sound.invoke_preset_action_picked(link as i32);
    assert_eq!(sound.get_device_list_line(), link as i32);
    assert_eq!(sound.get_device_actions().row_count(), 1);
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(DESKTOP.0, DESKTOP.1, pixels.as_bytes().to_vec())
        .unwrap()
        .save(PathBuf::from(std::env::var("SNAPSHOT_DIR").unwrap()).join("sound-link-desktop.png"))
        .unwrap();
    escape(&ui);
    assert!(sound.get_preset_menu_open() && sound.get_device_list_line() == -1);
    escape(&ui);
    assert!(!sound.get_preset_menu_open());
    assert_eq!(chrome.get_route(), Route::SettingSound);

    sound.invoke_preset_menu_clicked();
    let rename = sound
        .get_preset_actions()
        .iter()
        .position(|a| a.label == "Rename preset")
        .unwrap();
    sound.invoke_preset_action_picked(rename as i32);
    assert_eq!(sound.get_preset_name(), "Headphones");
    photograph(&ui, "sound-rename");
    sound.set_preset_name("Desk".into());
    sound.invoke_preset_renamed();
    assert_eq!(sound.get_preset(), "Desk");
    sound.invoke_preset_clicked();
    photograph(&ui, "sound-presets");
    sound.invoke_picked(0);
    assert_eq!(sound.get_preset(), "No preset");
    assert!(!sound.get_eq_on());
    sound.invoke_eq_toggled(true);
    sound.invoke_paste_autoeq_clicked();
    sound.set_autoeq_text("nonsense".into());
    sound.invoke_autoeq_used();
    assert!(sound.get_paste_open());
    assert!(chrome.get_toast_message().contains("nonsense"));
    photograph(&ui, "sound-paste");
    sound.set_autoeq_text("Filter 1: ON PK Fc 300 Hz Gain 3 dB Q 1".into());
    sound.invoke_autoeq_used();
    assert!(!sound.get_paste_open());
    assert_eq!(sound.get_bands().row_count(), 1);
    sound.invoke_band_added();
    sound.invoke_band_filter_clicked(1);
    sound.invoke_picked(1);
    assert_eq!(sound.get_bands().row_data(1).unwrap().filter, "Low shelf");
    sound.invoke_band_hertz_edited(1, "80".into());
    sound.invoke_point_picked(2);
    assert_eq!(
        sound.get_picked_band(),
        "Band 2: Low shelf, 80 Hz, 0 dB, Q 1"
    );
    sound.invoke_picked_band_removed();
    assert_eq!(sound.get_bands().row_count(), 1);
    sound.invoke_band_removed(0);
    assert_eq!(sound.get_bands().row_count(), 0);
    sound.invoke_preset_menu_clicked();
    sound.invoke_preset_action_picked(0);
    sound.set_preset_name("Flat".into());
    photograph(&ui, "sound-save");
    sound.invoke_preset_saved();
    assert_eq!(sound.get_preset(), "Flat");

    sound.invoke_headphone_presets_clicked();
    settle_for(3_000);
    assert_eq!(chrome.get_route(), Route::SettingHeadphones);
    assert!(sound.get_directory_note().starts_with("Type a brand"));
    photograph(&ui, "headphones-empty");
    resize(&ui, DESKTOP);
    click_box(&ui, "Search headphones");
    type_text(&ui, "hd 650");
    assert_eq!(sound.get_search(), "hd 650", "the box keeps the keyboard");
    assert!(sound.get_headphones().row_count() > 0);
    sound.invoke_headphone_clicked(0);
    assert!(sound.get_presets().row_count() > 0);
    photograph(&ui, "headphones-found");
    sound.invoke_preset_loaded(0);
    settle();
    assert_eq!(chrome.get_route(), Route::SettingSound);
    assert!(sound.get_bands().row_count() > 0 && sound.get_eq_on());
    assert_eq!(sound.get_search(), "");
    photograph(&ui, "sound-loaded");

    ui.global::<SharedChrome>().invoke_account();
    settle();
    assert_eq!(account.get_headline(), "Signed in as sample");
    assert_eq!(account.get_sign_out_label(), "Sign out");
    photograph(&ui, "account");
    account.invoke_change_password_clicked();
    settle();
    click_box(&ui, "New password");
    type_text(&ui, "abc");
    click_box(&ui, "Repeat password");
    type_text(&ui, "abd");
    assert_eq!(account.get_password_problem(), "The passwords differ.");
    assert!(!account.get_can_change_password());
    photograph(&ui, "account-password");
    escape(&ui);
    assert!(!account.get_password_open());
    assert_eq!(account.get_new_password(), "");
    account.invoke_change_password_clicked();
    account.set_new_password("abc".into());
    account.set_repeat_password("abc".into());
    settle();
    assert!(account.get_can_change_password());
    account.invoke_password_changed();
    settle();
    assert!(!account.get_password_open());
    assert!(chrome.get_toast_message().contains("no password"));
}

/// Windows between the phone's width and where the side list has room, the edge of it, and one wide enough.
const DESKTOP_WIDTHS: [u32; 6] = [700, 900, 1100, 1200, 1250, 1280];
const TALL: u32 = 1400;
/// The player bar at the foot of every page is the frame's, not the settings'.
const PLAYER_BAR_HEIGHT: f32 = 100.0;
const SETTINGS_PAGES: Range<i32> = 0..7;

fn has_side_list(ui: &AppWindow) -> bool {
    ElementHandle::find_by_element_type_name(ui, "SettingsNavigation")
        .next()
        .is_some()
}

/// What a person can press or read on the page whose sides lie outside the window.
fn cut_off(ui: &AppWindow, width: u32) -> Vec<String> {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_predicate(|element| element.accessible_role().is_some())
        .find_all()
        .into_iter()
        .filter(|element| {
            let (at, size) = (element.absolute_position(), element.size());
            let is_page = at.y + size.height < TALL as f32 - PLAYER_BAR_HEIGHT;
            is_page && (at.x < -0.5 || at.x + size.width > width as f32 + 0.5)
        })
        .map(|element| {
            format!(
                "{} {:?} at {:?}",
                element.type_name().unwrap_or_default(),
                element.accessible_label(),
                element.absolute_position()
            )
        })
        .collect()
}

#[test]
#[ignore = "needs a display"]
fn settings_list_is_a_page_of_its_own_below_the_breakpoint() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    let settings = ui.global::<SettingsPage>();
    settings.invoke_settings_page_selected(0);
    for width in DESKTOP_WIDTHS {
        resize(&ui, (width, TALL));
        assert_eq!(
            has_side_list(&ui),
            width >= BREAKPOINT_WITH_LIST,
            "the side list at {width}px"
        );
    }
}

#[test]
#[ignore = "needs a display"]
fn settings_and_account_pages_are_not_cut_off() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    let settings = ui.global::<SettingsPage>();
    let mut cut = Vec::new();
    for width in DESKTOP_WIDTHS {
        for page in SETTINGS_PAGES {
            settings.invoke_settings_page_selected(page);
            resize(&ui, (width, TALL));
            cut.extend(
                cut_off(&ui, width)
                    .into_iter()
                    .map(|what| format!("page {page} at {width}: {what}")),
            );
        }
        settings.invoke_settings_page_selected(5);
        ui.global::<SoundPage>().invoke_preset_menu_clicked();
        resize(&ui, (width, TALL));
        cut.extend(
            cut_off(&ui, width)
                .into_iter()
                .map(|what| format!("preset menu at {width}: {what}")),
        );
        ui.global::<SoundPage>().invoke_preset_menu_clicked();
        ui.global::<SharedChrome>().invoke_account();
        resize(&ui, (width, TALL));
        cut.extend(
            cut_off(&ui, width)
                .into_iter()
                .map(|what| format!("account at {width}: {what}")),
        );
    }
    assert!(cut.is_empty(), "cut off:\n{}", cut.join("\n"));
}

#[test]
#[ignore = "needs a display"]
fn the_settings_title_starts_where_the_trail_above_it_does() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    ui.global::<SettingsPage>().invoke_settings_page_selected(0);
    for width in DESKTOP_WIDTHS {
        resize(&ui, (width, TALL));
        let left_of = |type_name: &str| {
            ElementHandle::find_by_element_type_name(&ui, type_name)
                .next()
                .unwrap_or_else(|| panic!("no {type_name} at {width}"))
                .absolute_position()
                .x
        };
        assert_eq!(left_of("PageTitle"), left_of("Trail"), "at {width}px");
    }
}
