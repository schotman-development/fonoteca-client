//! Drives the playback screens through their globals and photographs them.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString, Timer};

use crate::next::start;
use crate::next::ui::{
    AppWindow, Chrome, LyricsContent, PickList, PlayerPage, PlayerSource, QueueEntryKind,
    QueueRowState, Route, Selecting, SharedChrome, Touch,
};

const DESKTOP: PhysicalSize = PhysicalSize {
    width: 1440,
    height: 900,
};
const PHONE: PhysicalSize = PhysicalSize {
    width: 412,
    height: 892,
};
/// Longer than the page waits between two looks at the player.
const SETTLE: Duration = Duration::from_millis(600);

fn settle() {
    Timer::single_shot(SETTLE, || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn titles(page: &PlayerPage<'_>) -> Vec<SharedString> {
    page.get_entries().iter().map(|entry| entry.title).collect()
}

fn place_of(page: &PlayerPage<'_>, title: &str) -> i32 {
    titles(page)
        .iter()
        .position(|listed| listed == title)
        .unwrap_or_else(|| panic!("{title} is listed")) as i32
}

fn click(ui: &AppWindow, x: f32, y: f32) {
    let window = ui.window();
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    settle();
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.dispatch_event(WindowEvent::PointerExited);
    settle();
}

/// Takes hold at `from` with the mouse, carries it down by `distance` in steps and lets go.
fn drag(ui: &AppWindow, from: LogicalPosition, distance: f32) {
    let window = ui.window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    settle();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    let mut position = from;
    for step in 1..=8 {
        position = LogicalPosition::new(from.x, from.y + distance * step as f32 / 8.0);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        settle();
    }
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.dispatch_event(WindowEvent::PointerExited);
    settle();
}

fn photograph(ui: &AppWindow, name: &str) {
    let Ok(directory) = std::env::var("SNAPSHOT_DIR") else {
        return;
    };
    for (form, size) in [("desktop", DESKTOP), ("phone", PHONE)] {
        ui.window().set_size(size);
        settle();
        let pixels = ui.window().take_snapshot().unwrap();
        image::RgbaImage::from_raw(size.width, size.height, pixels.as_bytes().to_vec())
            .unwrap()
            .save(PathBuf::from(&directory).join(format!("playback-{name}-{form}.png")))
            .unwrap();
    }
    ui.window().set_size(DESKTOP);
    settle();
}

#[test]
#[ignore = "needs a display"]
fn the_playback_screens_do_what_their_buttons_say() {
    let ui = AppWindow::new().unwrap();
    start(&ui);
    ui.show().unwrap();
    ui.window().set_size(DESKTOP);
    settle();
    let chrome = ui.global::<Chrome>();
    let shared = ui.global::<SharedChrome>();
    let page = ui.global::<PlayerPage>();

    shared.invoke_play_pause();
    shared.invoke_player_opened();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    assert_eq!(page.get_track().title, "Salt Meridian");
    assert_eq!(page.get_lyrics_content(), LyricsContent::Synced);
    page.invoke_line_clicked(2);
    assert_eq!(page.get_track().elapsed, "0:24");
    assert!(page.get_lyrics_lines().row_data(2).unwrap().current);
    page.invoke_favourite_toggled();
    assert!(page.get_track().favourite);
    photograph(&ui, "now-playing");
    page.invoke_lyrics_toggled();
    assert!(!page.get_lyrics_shown());
    page.invoke_lyrics_toggled();

    shared.invoke_volume_clicked();
    assert_eq!(chrome.get_playing_track().volume_label, "Muted");
    shared.invoke_volume_clicked();
    assert_eq!(chrome.get_playing_track().volume_label, "60%");

    shared.invoke_next();
    settle();
    assert_eq!(page.get_lyrics_content(), LyricsContent::Plain);
    photograph(&ui, "lyrics-plain");
    shared.invoke_next();
    settle();
    assert_eq!(page.get_lyrics_content(), LyricsContent::None);
    shared.invoke_next();
    settle();
    assert_eq!(page.get_track().source, PlayerSource::Work);
    assert_eq!(page.get_track().title, "Sonata in A minor");
    assert_eq!(page.get_track().part, "Allegro maestoso · 1 of 3");
    photograph(&ui, "now-playing-work");
    for _ in 0..3 {
        shared.invoke_next();
    }
    settle();
    assert_eq!(page.get_lyrics_content(), LyricsContent::Failed);
    page.invoke_retried();
    settle();
    assert_eq!(page.get_lyrics_content(), LyricsContent::Failed);
    ui.global::<SharedChrome>().invoke_back();
    settle();

    shared.invoke_player_opened();
    for _ in 0..3 {
        shared.invoke_previous();
        shared.invoke_previous();
    }
    shared.invoke_queue_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::Queue);
    // The grips of the second and third rows after what plays, with the mouse.
    let first_next = LogicalPosition::new(1408.0, 252.0);
    let second_next = LogicalPosition::new(1408.0, 308.0);
    let paper = place_of(&page, "Paper Lanterns");
    drag(&ui, first_next, 56.0);
    assert_eq!(place_of(&page, "Paper Lanterns"), paper + 1, "dragged down");
    drag(&ui, second_next, -56.0);
    assert_eq!(place_of(&page, "Paper Lanterns"), paper, "dragged up");

    // The menu button of the row hovered.
    click(&ui, 1368.0, 308.0);
    assert_eq!(page.get_menu_index(), place_of(&page, "Low Tide Hours"));
    chrome.invoke_escape();

    let work = place_of(&page, "Sonata in A minor");
    page.invoke_toggle_clicked(work);
    assert_eq!(
        page.get_entries().row_data(work as usize + 1).unwrap().kind,
        QueueEntryKind::Movement
    );
    photograph(&ui, "queue");

    let glass = place_of(&page, "Glass Orchard");
    page.invoke_menu_clicked(glass, 300.0);
    assert_eq!(page.get_menu_index(), glass);
    assert_eq!(page.get_menu_entries().row_count(), 5);
    photograph(&ui, "queue-menu");
    chrome.invoke_escape();
    assert_eq!(page.get_menu_index(), -1);
    assert_eq!(chrome.get_route(), Route::Queue);

    // Drags the row two rows down.
    let from = place_of(&page, "Glass Orchard");
    page.invoke_grip_pressed(from);
    page.invoke_grip_moved(from, 2.0 * 56.0);
    assert_eq!(page.get_dragged(), from);
    assert!(page.get_drop_before() > from);
    photograph(&ui, "queue-dragging");
    page.invoke_grip_moved(from, 2.0 * 56.0);
    page.invoke_grip_released(from);
    assert_eq!(page.get_dragged(), -1);
    assert!(place_of(&page, "Glass Orchard") > from);

    let glass = place_of(&page, "Glass Orchard");
    page.invoke_menu_clicked(glass, 300.0);
    page.invoke_menu_picked(3);
    let selecting = ui.global::<Selecting>();
    selecting.invoke_picked(PickList::Queue, 0, place_of(&page, "Copper Rain"), false);
    assert_eq!(selecting.get_count(), "2 selected");
    let marked = page.get_entries().row_data(glass as usize).unwrap();
    assert_eq!(marked.state, QueueRowState::Selected);
    page.invoke_selection_menu_clicked();
    photograph(&ui, "queue-selection");
    page.invoke_selection_remove_clicked();
    assert_eq!(selecting.get_count(), "");
    assert!(!titles(&page).iter().any(|title| title == "Glass Orchard"));
    page.invoke_cleared();
    assert_eq!(titles(&page).len(), 2, "the heading and what plays");
    page.invoke_closed();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);

    shared.invoke_output_clicked();
    settle();
    assert_eq!(page.get_devices().row_count(), 4);
    photograph(&ui, "output-devices");
    page.invoke_device_picked(1);
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    assert_eq!(chrome.get_playing_track().output_label, "USB DAC");

    ui.window().set_size(PHONE);
    settle();
    page.invoke_lyrics_toggled();
    settle();
    assert_eq!(chrome.get_route(), Route::Lyrics);
    photograph(&ui, "lyrics");
    ui.window().set_size(PHONE);
    settle();
    page.invoke_lyrics_toggled();
    settle();
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    ui.window().set_size(DESKTOP);

    shared.invoke_signal_path_clicked();
    settle();
    assert_eq!(page.get_steps().row_count(), 2);
    page.invoke_closed();
    settle();
    shared.invoke_output_clicked();
    page.invoke_device_picked(0);
    shared.invoke_signal_path_clicked();
    settle();
    assert_eq!(page.get_steps().row_count(), 4);
    photograph(&ui, "signal-path");
    page.invoke_closed();

    // What the design only draws: the phone's signal path line, a sheet's veil and the sidebar.
    ui.window().set_size(PHONE);
    settle();
    click(&ui, 205.0, 654.0);
    assert_eq!(chrome.get_route(), Route::SignalPath);
    click(&ui, 200.0, 100.0);
    assert_eq!(chrome.get_route(), Route::NowPlaying);
    ui.window().set_size(DESKTOP);
    settle();
    click(&ui, 78.0, 386.0);
    assert_eq!(chrome.get_route(), Route::Albums, "from now playing");
    shared.invoke_queue_clicked();
    settle();
    click(&ui, 78.0, 386.0);
    assert_eq!(chrome.get_route(), Route::Albums, "from the queue");
    shared.invoke_player_opened();
    settle();

    page.invoke_eq_clicked();
    settle();
    assert_eq!(chrome.get_route(), Route::SettingSound);
}

/// Panics unless every control of the player bar is inside it and the window, apart from the others.
fn assert_player_bar_fits(ui: &AppWindow, width: u32) {
    let bar = ElementHandle::find_by_element_type_name(ui, "PlayerBar")
        .next()
        .expect("a desktop has a player bar");
    let (at, size) = (bar.absolute_position(), bar.size());
    assert!(at.x + size.width <= width as f32, "the bar at {width}");
    let controls: Vec<_> = ["Button", "SoundButton", "PlayButton", "SeekBar", "Cover"]
        .into_iter()
        .flat_map(|kind| {
            bar.query_descendants()
                .match_inherits(kind)
                .find_all()
                .into_iter()
                .map(move |control| {
                    let (from, area) = (control.absolute_position(), control.size());
                    (
                        kind,
                        from.x,
                        from.y,
                        from.x + area.width,
                        from.y + area.height,
                    )
                })
        })
        .collect();
    // Shuffle, previous, play, next, repeat, queue, output, volume, more, the seek bar and the cover.
    assert_eq!(controls.len(), 11, "at {width}: {controls:?}");
    for (place, &(kind, left, top, right, bottom)) in controls.iter().enumerate() {
        assert!(
            left >= at.x && right <= at.x + size.width && right > left,
            "{kind} is outside the bar at {width}: {controls:?}"
        );
        for &(other, other_left, other_top, other_right, other_bottom) in &controls[place + 1..] {
            assert!(
                right <= other_left
                    || other_right <= left
                    || bottom <= other_top
                    || other_bottom <= top,
                "{kind} and {other} overlap at {width}: {controls:?}"
            );
        }
    }
}

#[test]
#[ignore = "needs a display"]
fn the_player_bar_fits_every_width_from_the_phone_breakpoint() {
    /// `Theme.phone-breakpoint`.
    const NARROWEST_DESKTOP: u32 = 700;
    let ui = AppWindow::new().unwrap();
    start(&ui);
    ui.show().unwrap();
    for width in (NARROWEST_DESKTOP..=DESKTOP.width).step_by(20) {
        ui.window()
            .set_size(PhysicalSize::new(width, DESKTOP.height));
        settle();
        assert_player_bar_fits(&ui, width);
        if let Ok(directory) = std::env::var("SNAPSHOT_DIR")
            && [NARROWEST_DESKTOP, 900, DESKTOP.width].contains(&width)
        {
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(width, DESKTOP.height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(PathBuf::from(directory).join(format!("player-bar-{width}.png")))
                .unwrap();
        }
    }
}

/// The width of the title and artist lines: the texts that start furthest left in the player bar.
fn words_width(bar: &ElementHandle) -> f32 {
    let texts: Vec<(f32, f32)> = bar
        .query_descendants()
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .iter()
        .map(|text| (text.absolute_position().x, text.size().width))
        .collect();
    let words_left = texts
        .iter()
        .map(|&(left, _)| left)
        .fold(f32::INFINITY, f32::min);
    texts
        .iter()
        .filter(|&&(left, _)| left == words_left)
        .map(|&(_, width)| width)
        .fold(0.0, f32::max)
}

/// The "words" frame of the design's player bar, drawn at a 1440 px window.
const DESIGN_WORDS_WIDTH: f32 = 220.0;

#[test]
#[ignore = "needs a display"]
fn the_player_bar_gives_wider_windows_room_to_the_title_and_artist() {
    let ui = AppWindow::new().unwrap();
    start(&ui);
    ui.show().unwrap();
    settle();
    // The sample starts paused, so the player has nothing new to show over this.
    let chrome = ui.global::<Chrome>();
    let mut track = chrome.get_playing_track();
    track.artist = "Ines Valcourt, Tomas Reyes Quartet, The Harbour Lights, Mara Eklund, Ferro & Vale, Oskar Brandt".into();
    chrome.set_playing_track(track);
    let words_width_at = |width: u32| {
        ui.window()
            .set_size(PhysicalSize::new(width, DESKTOP.height));
        settle();
        let bar = ElementHandle::find_by_element_type_name(&ui, "PlayerBar")
            .next()
            .expect("a desktop has a player bar");
        let bar_middle = bar.absolute_position().x + bar.size().width / 2.0;
        let play = bar
            .query_descendants()
            .match_inherits("PlayButton")
            .find_first()
            .expect("the bar has a play button");
        let play_middle = play.absolute_position().x + play.size().width / 2.0;
        assert!(
            (play_middle - bar_middle).abs() < 1.0,
            "the transport is centred at {width}"
        );
        if let Ok(directory) = std::env::var("SNAPSHOT_DIR") {
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(width, DESKTOP.height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(PathBuf::from(directory).join(format!("player-bar-wide-{width}.png")))
                .unwrap();
        }
        words_width(&bar)
    };
    let design_width = words_width_at(DESKTOP.width);
    assert!(
        (design_width - DESIGN_WORDS_WIDTH).abs() < 1.0,
        "at {} the title and artist get the design's {DESIGN_WORDS_WIDTH}, not {design_width}",
        DESKTOP.width
    );
    for width in [1680, 1920, 2560] {
        let words = words_width_at(width);
        let grown = (width - DESKTOP.width) as f32 / 2.0;
        assert!(
            (words - design_width - grown).abs() < 1.0,
            "at {width} the title and artist get {words}: {design_width} at {} plus half the extra width",
            DESKTOP.width
        );
    }
}

/// The queue's list, as `QueueScreen` names its scroll on each form.
fn queue_scroll(ui: &AppWindow, form: &str) -> ElementHandle {
    ElementHandle::find_by_element_id(ui, &format!("QueueScreen::{form}-scroll"))
        .next()
        .unwrap_or_else(|| panic!("the {form} queue is shown"))
}

/// How far below the top of the queue's list its heading `title` is, negative above it; None when
/// it is out of sight.
fn heading_below_top(list: &ElementHandle, title: &str) -> Option<f32> {
    let title = title.to_owned();
    list.query_descendants()
        .match_predicate(move |element| element.accessible_label().is_some_and(|l| l == title))
        .find_first()
        .map(|heading| heading.absolute_position().y - list.absolute_position().y)
}

fn wheel(ui: &AppWindow, list: &ElementHandle, delta_y: f32) {
    let (at, size) = (list.absolute_position(), list.size());
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        delta_x: 0.0,
        delta_y,
    });
    settle();
}

#[test]
#[ignore = "needs a display"]
fn the_queue_opens_on_what_plays_and_stops_there_on_the_way_up() {
    /// Taller than a heading's text sits below the heading's top.
    const NEAR_TOP: f32 = 40.0;
    let ui = AppWindow::new().unwrap();
    start(&ui);
    ui.show().unwrap();
    let shared = ui.global::<SharedChrome>();
    for (form, size) in [("desktop", DESKTOP), ("phone", PHONE)] {
        ui.window().set_size(size);
        settle();
        shared.invoke_play_pause();
        for _ in 0..3 {
            shared.invoke_next();
        }
        shared.invoke_queue_clicked();
        settle();
        assert_eq!(ui.global::<Chrome>().get_route(), Route::Queue);
        let list = queue_scroll(&ui, form);
        let now_playing = || heading_below_top(&list, "Now playing");
        let played = || heading_below_top(&list, "Played");
        let at_now_playing = |when: &str| {
            let below = now_playing().unwrap_or_else(|| panic!("{form}: Now playing {when}"));
            let scrolled = ui.global::<Touch>().get_page_at();
            assert!(
                (0.0..NEAR_TOP).contains(&below),
                "{form}: Now playing {below} px down {when}, the last page scrolled to {scrolled}"
            );
            assert!(
                played().is_none_or(|below| below < 0.0),
                "{form}: Played in sight {when}"
            );
        };
        at_now_playing("on opening");

        wheel(&ui, &list, -150.0);
        assert!(
            now_playing().is_none_or(|below| below < 0.0),
            "{form}: scrolled down"
        );
        wheel(&ui, &list, 100_000.0);
        at_now_playing("scrolling up from below it");
        wheel(&ui, &list, 100_000.0);
        let played_below = played().unwrap_or_else(|| panic!("{form}: Played after the stop"));
        assert!(
            (0.0..NEAR_TOP).contains(&played_below),
            "{form}: the next scroll goes on"
        );

        shared.invoke_next();
        settle();
        at_now_playing("once the next song begins");

        ui.global::<PlayerPage>().invoke_closed();
        settle();
    }
}
