//! The rewritten app, which `fonoteca-client` starts unless it is given `--classic`.

#[cfg(target_os = "android")]
mod android;
mod command;
mod ctx;
mod feature;
mod history;
mod keyboard;
mod menu;
mod motion;
mod nav;
mod pages;
mod playback;
mod player;
mod player_bar;
mod route;
mod sample;
mod search_box;
mod selection;
mod selection_bar;
#[cfg(not(target_family = "wasm"))]
mod server;
mod song_menu;
mod source;
mod transport;
mod view;

use std::error::Error;

use slint::ComponentHandle;

use crate::next::ctx::Ctx;
use crate::next::nav::Nav;
use crate::next::player::Player;
use crate::next::route::Place;
use crate::next::sample::{Sample, SamplePlayer};
use crate::next::source::Source;
use crate::next::ui::{AppWindow, OnboardingPage, Route};

pub use fonoteca_next_ui as ui;

const SAMPLE_FLAG: &str = "--sample";

pub fn main() -> Result<(), Box<dyn Error>> {
    // reqwest needs a tokio runtime natively; in the browser it uses fetch.
    #[cfg(not(target_family = "wasm"))]
    let runtime = tokio::runtime::Runtime::new()?;
    #[cfg(not(target_family = "wasm"))]
    let _runtime = runtime.enter();

    let ui = AppWindow::new()?;
    #[cfg(target_os = "android")]
    android::wire_back(&ui);
    if std::env::args().any(|argument| argument == SAMPLE_FLAG) {
        open_first_run(&ui);
    } else {
        open_saved_account(&ui)?;
    }
    // The window system must exist to name the window, so only once it does.
    #[cfg(target_os = "linux")]
    slint::set_xdg_app_id(crate::DESKTOP_APP_ID)?;
    // The window has to exist to be tagged, and run() would not return before it closes.
    #[cfg(target_os = "macos")]
    {
        ui.show()?;
        crate::macos_colors::tag_windows_srgb();
    }
    ui.run()?;
    Ok(())
}

/// The app as a person first meets it: signed out.
fn open_first_run(ui: &AppWindow) {
    wire(ui, Sample::first_run(), SamplePlayer::new());
    ui.global::<OnboardingPage>().invoke_begin();
}

/// The library of the saved account, or the first questions when there is none.
#[cfg(not(target_family = "wasm"))]
fn open_saved_account(ui: &AppWindow) -> Result<(), Box<dyn Error>> {
    let source = server::ServerSource::new();
    let player = source.player();
    wire(ui, source, player);
    ui.global::<OnboardingPage>().invoke_begin();
    Ok(())
}

#[cfg(target_family = "wasm")]
fn open_saved_account(_ui: &AppWindow) -> Result<(), Box<dyn Error>> {
    Err(format!("Only sample data works in the browser: run with {SAMPLE_FLAG}.").into())
}

/// The library at once, as the tests of its pages want it.
#[cfg(test)]
fn start(ui: &AppWindow) {
    let ctx = wire(ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
}

fn wire(ui: &AppWindow, source: impl Source + 'static, player: impl Player + 'static) -> Ctx {
    let features = pages::all();
    let ctx = Ctx::new(
        ui,
        Nav::new(features.clone(), Place::of(Route::Albums)),
        source,
        player,
    );
    nav::wire(&ctx, ui);
    menu::Menus::wire(&ctx, ui);
    keyboard::wire(ui);
    search_box::wire(&ctx, ui);
    selection_bar::wire(&ctx, ui);
    for feature in &features {
        feature.wire(&ctx, ui);
    }
    ctx
}

#[cfg(test)]
mod snapshots {
    use std::path::PathBuf;
    use std::time::Duration;

    use slint::{ComponentHandle, Model, PhysicalSize, Timer};

    use super::*;
    use crate::next::ui::{Chrome, SharedChrome};
    use slint::language::ColorScheme;

    const DESKTOP: (u32, u32) = (1440, 1187);
    const PHONE: (u32, u32) = (412, 1384);
    const SETTLE: Duration = Duration::from_millis(300);

    fn let_the_window_settle() {
        Timer::single_shot(SETTLE, || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
    }

    /// Writes Albums as PNGs to $SNAPSHOT_DIR. Needs a display and SLINT_BACKEND=winit-software.
    #[test]
    #[ignore = "needs a display"]
    fn albums_in_both_schemes_and_forms() {
        let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
        let ui = AppWindow::new().unwrap();
        start(&ui);
        ui.show().unwrap();
        for (scheme_name, scheme) in [("light", ColorScheme::Light), ("dark", ColorScheme::Dark)] {
            for (form_name, (width, height)) in [("desktop", DESKTOP), ("phone", PHONE)] {
                ui.set_color_scheme(scheme);
                ui.window().set_size(PhysicalSize::new(width, height));
                let_the_window_settle();
                let pixels = ui.window().take_snapshot().unwrap();
                image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
                    .unwrap()
                    .save(directory.join(format!("albums-{scheme_name}-{form_name}.png")))
                    .unwrap();
            }
        }
    }

    /// Drives the page through its globals, as the screen would.
    #[test]
    #[ignore = "needs a display"]
    fn albums_open_close_and_reset_on_leave() {
        use crate::next::ui::{AlbumsPage, FilterEditor, SidebarPage};

        let ui = AppWindow::new().unwrap();
        start(&ui);
        ui.show().unwrap();
        let_the_window_settle();
        let chrome = ui.global::<Chrome>();
        let albums = ui.global::<AlbumsPage>();
        assert_eq!(albums.get_album_count(), "31");
        assert_eq!(chrome.get_playlists().row_count(), 5);

        albums.invoke_sort_clicked();
        albums.invoke_sort_picked(4);
        albums.invoke_sort_clicked();
        assert!(albums.get_sort_open());
        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Genres);
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::Genres);
        assert!(!albums.get_sort_open(), "leaving closes the sort menu");
        assert!(chrome.get_can_go_back());

        ui.global::<SharedChrome>().invoke_back();
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::Albums);
        assert_eq!(
            albums.get_sort_label(),
            "Most played",
            "the choice survives leaving"
        );

        let editor = ui.global::<FilterEditor>();
        albums.invoke_filters_clicked();
        editor.invoke_rule_added();
        chrome.invoke_escape();
        assert!(editor.get_open(), "escape closes the field picker first");
        chrome.invoke_escape();
        assert!(!editor.get_open());
        albums.invoke_album_clicked(0);
        let_the_window_settle();
        assert_eq!(chrome.get_route(), Route::Album);
        assert_eq!(chrome.get_subject().as_str(), "sample-10");

        ui.global::<SharedChrome>().invoke_back();
        let_the_window_settle();
        albums.invoke_filter_edited("zzzz".into());
        assert_eq!(albums.get_album_count(), "0");
    }

    /// A wired screen gets the trail and the command list from the frame alone.
    #[test]
    #[ignore = "needs a display"]
    fn albums_with_the_trail_and_the_command_list() {
        let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
        let ui = AppWindow::new().unwrap();
        start(&ui);
        ui.show().unwrap();
        let (width, height) = DESKTOP;
        ui.window().set_size(PhysicalSize::new(width, height));
        ui.global::<SharedChrome>().set_query("pl".into());
        let_the_window_settle();
        assert_eq!(ui.global::<Chrome>().get_route(), Route::Albums);
        let pixels = ui.window().take_snapshot().unwrap();
        image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
            .unwrap()
            .save(directory.join("albums-commands.png"))
            .unwrap();
    }

    /// A screen with the trail, the command list and the player bar playing, as a photo.
    #[test]
    #[ignore = "needs a display"]
    fn player_trail_and_commands_on_a_placeholder_screen() {
        use crate::next::ui::PlayingTrack;

        let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
        let ui = AppWindow::new().unwrap();
        start(&ui);
        ui.show().unwrap();
        let chrome = ui.global::<Chrome>();
        let shared = ui.global::<SharedChrome>();
        shared.invoke_queue_clicked();
        shared.invoke_play_pause();
        shared.invoke_seeked(0.4);
        shared.invoke_shuffle_toggled();
        shared.invoke_repeat_cycled();
        shared.set_query("pl".into());
        let_the_window_settle();
        let track: PlayingTrack = chrome.get_playing_track();
        assert!(track.is_playing);
        assert_eq!(track.title.as_str(), "Salt Meridian");
        assert!(shared.get_shuffled());
        assert!(shared.get_commands_open());
        assert_eq!(shared.get_crumbs().row_count(), 2);
        shared.invoke_command_triggered(1, 1);
        assert_eq!(shared.get_query().as_str(), "");
        assert!(!shared.get_commands_open());
        let_the_window_settle();
        shared.set_query("pl".into());
        let_the_window_settle();
        assert!(
            shared.get_commands_open(),
            "typing again opens the list again"
        );
        assert_eq!(shared.get_commands().row_count(), 2);
        for (form_name, (width, height)) in [("desktop", DESKTOP), ("phone", PHONE)] {
            ui.window().set_size(PhysicalSize::new(width, height));
            let_the_window_settle();
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(directory.join(format!("player-{form_name}.png")))
                .unwrap();
        }
    }
}
