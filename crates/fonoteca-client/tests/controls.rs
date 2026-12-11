//! Controls of single screens, pressed and dragged where a person would, so that a layout or a
//! missing handler that leaves one dead fails here.
//!
//! A test of its own: compiled into the library's tests these screens run the compiler out of memory.
#![cfg(feature = "next")]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::init_no_event_loop;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

mod screens {
    slint::slint! {
        import { BandRow, EqGraph } from "../ui/design/player.slint";
        import { SettingsPage } from "../ui/design/screens/settings-account/shell.slint";
        import { SoundProcessingScreen } from "../ui/design/screens/settings-account/sound-processing.slint";
        import { DownloadsScreen, DownloadedSong } from "../ui/design/screens/downloads-dialogs-toast/downloads.slint";
        import { RadioScreen } from "../ui/design/screens/radio.slint";
        import { TileSummary } from "../ui/design/media.slint";
        import { Form } from "../ui/design/overlays.slint";
        export { DownloadedSong, TileSummary }

        export component PhoneBand inherits Window {
            callback filter-clicked <=> row.filter-clicked;
            callback removed <=> row.removed;
            row := BandRow {
                x: 0;
                y: 0;
                width: root.width;
                height: self.preferred-height;
                form: Form.phone;
                number: 1;
                filter: "Low shelf";
            }
        }

        export component ScrollingGraph inherits Window {
            callback point-moved <=> graph.point-moved;
            out property <length> point-x: graph.absolute-position.x + graph.width / 2;
            out property <length> point-y: graph.absolute-position.y + graph.height / 2;
            SettingsPage {
                width: root.width;
                height: root.height;
                title: "Sound processing";
                // Half way along the axis, so the point is in the middle of the graph.
                graph := EqGraph {
                    points: [{ number: 1, hertz: 632.456, gain: 0, picked: false }];
                }
                Rectangle { height: 2000px; }
            }
        }

        export component SavedPresetGraph inherits Window {
            in property <string> preset-note <=> screen.preset-first-note;
            callback point-picked <=> screen.point-picked;
            callback point-moved <=> screen.point-moved;
            screen := SoundProcessingScreen {
                width: root.width;
                height: root.height;
                eq-on: true;
                eq-points: [{ number: 1, hertz: 632.456, gain: 0, picked: false }];
            }
        }

        export component WideSettings inherits Window {
            callback page-selected <=> page.page-selected;
            page := SettingsPage {
                width: root.width;
                height: root.height;
                window-width: root.width;
                title: "Headphone presets";
                Rectangle { min-width: 2000px; }
            }
        }

        export component PresetMenu inherits Window {
            callback preset-menu-clicked <=> screen.preset-menu-clicked;
            screen := SoundProcessingScreen {
                width: root.width;
                height: root.height;
                preset-menu-open: true;
            }
        }

        export component Downloads inherits Window {
            in property <[TileSummary]> albums <=> screen.albums;
            in property <[DownloadedSong]> songs <=> screen.songs;
            callback album-menu-clicked <=> screen.album-menu-clicked;
            callback song-heart-clicked <=> screen.song-heart-clicked;
            screen := DownloadsScreen {
                width: root.width;
                height: root.height;
            }
        }

        export component SaveMenu inherits Window {
            callback station-saved <=> screen.station-saved;
            callback station-edited <=> screen.station-edited;
            screen := RadioScreen {
                width: root.width;
                height: root.height;
                station-menu-open: true;
                station-menu-saves: true;
                station-menu-x: 400px;
                station-menu-y: 400px;
            }
        }
    }
}

use screens::*;

const DESKTOP: (f32, f32) = (1280.0, 800.0);
/// Tall enough to show the whole EQ graph without scrolling.
const TALL_DESKTOP: (f32, f32) = (1280.0, 1200.0);
/// Just inside the right edge of the list of Settings pages, from the page's left edge.
const NAVIGATION_RIGHT_EDGE: f32 = 68.0 + 184.0 - 4.0;
/// The narrowest desktop window that has room for the list of Settings pages (Theme.settings-list-breakpoint).
const BREAKPOINT_WIDTH: f32 = 1250.0;
const PHONE_WIDTH: f32 = 412.0;
/// Smaller than the smallest thing that takes a click.
const CLICK_EVERY: usize = 12;

type Count = Rc<RefCell<u32>>;

fn counter() -> (Count, impl Fn() + 'static) {
    let count = Count::default();
    let counted = count.clone();
    (count, move || *counted.borrow_mut() += 1)
}

fn size_to<T: ComponentHandle>(host: &T, (width, height): (f32, f32)) {
    host.window().set_size(LogicalSize::new(width, height));
    host.show().unwrap();
}

fn click<T: ComponentHandle>(host: &T, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let window = host.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn click_all_over<T: ComponentHandle>(host: &T, (width, height): (f32, f32)) {
    for y in (0..height as usize).step_by(CLICK_EVERY) {
        for x in (0..width as usize).step_by(CLICK_EVERY) {
            click(host, x as f32, y as f32);
        }
    }
}

#[test]
fn a_phones_filter_select_fills_the_line_and_does_not_remove_the_band() {
    init_no_event_loop();
    let host = PhoneBand::new().unwrap();
    let (chosen, choose) = counter();
    let (removed, remove) = counter();
    host.on_filter_clicked(choose);
    host.on_removed(remove);
    size_to(&host, (PHONE_WIDTH - 32.0, 200.0));
    // From just past the badge to just short of the button, on the select's line.
    for x in [48.0, 190.0, 310.0] {
        click(&host, x, 24.0);
    }
    assert_eq!((*chosen.borrow(), *removed.borrow()), (3, 0));
    // The button ends the line.
    click(&host, PHONE_WIDTH - 32.0 - 24.0, 24.0);
    assert_eq!((*chosen.borrow(), *removed.borrow()), (3, 1));
}

#[test]
fn dragging_a_point_at_once_moves_it_instead_of_the_page() {
    init_no_event_loop();
    let host = ScrollingGraph::new().unwrap();
    let (moved, note) = counter();
    host.on_point_moved(move |_, _, _| note());
    size_to(&host, DESKTOP);
    let (x, y) = (host.get_point_x(), host.get_point_y());
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(x, y);
    let window = host.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    for step in 1..=4 {
        let position = LogicalPosition::new(x, y - 20.0 * step as f32);
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    assert!(*moved.borrow() > 0, "the point did not move");
    assert_eq!(host.get_point_y(), y, "the page scrolled");
}

/// Clicks down the window until a point answers, and says where that was.
fn find_point(host: &SavedPresetGraph, picked: &Count) -> (f32, f32) {
    let before = *picked.borrow();
    for y in (0..TALL_DESKTOP.1 as usize).step_by(CLICK_EVERY) {
        for x in (0..TALL_DESKTOP.0 as usize).step_by(CLICK_EVERY) {
            click(host, x as f32, y as f32);
            if *picked.borrow() > before {
                return (x as f32, y as f32);
            }
        }
    }
    panic!("no press reached the point");
}

#[test]
fn a_note_that_arrives_during_a_drag_moves_the_graph_only_after_it() {
    init_no_event_loop();
    let host = SavedPresetGraph::new().unwrap();
    let (picked, pick) = counter();
    host.on_point_picked(move |_| pick());
    let gains = Rc::new(RefCell::new(Vec::new()));
    let (heard, weak) = (gains.clone(), host.as_weak());
    host.on_point_moved(move |_, _, gain| {
        heard.borrow_mut().push(gain);
        weak.unwrap().set_preset_note("Unsaved changes".into());
    });
    size_to(&host, TALL_DESKTOP);
    let (x, y) = find_point(&host, &picked);

    let button = PointerEventButton::Left;
    let window = host.window();
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    let position = LogicalPosition::new(x, y - 20.0);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    let gains = gains.borrow().clone();
    assert_eq!(gains.len(), 2);
    assert_eq!(gains[0], gains[1], "the graph moved under the pointer");
    assert!(find_point(&host, &picked).1 > y, "the note never showed");
}

/// How many of the clicks down the navigation's right edge chose a page, at this window width.
fn pages_chosen_down_the_navigation(host: &WideSettings, width: f32) -> u32 {
    let (selected, select) = counter();
    host.on_page_selected(move |_| select());
    size_to(host, (width, DESKTOP.1));
    for y in (0..DESKTOP.1 as usize).step_by(CLICK_EVERY) {
        click(host, NAVIGATION_RIGHT_EDGE, y as f32);
    }
    selected.take()
}

#[test]
fn what_a_settings_page_holds_does_not_squeeze_the_navigation() {
    init_no_event_loop();
    let host = WideSettings::new().unwrap();
    // Just wide enough for the list beside the settings.
    assert!(pages_chosen_down_the_navigation(&host, BREAKPOINT_WIDTH) > 0);
}

#[test]
fn a_window_too_narrow_for_the_navigation_leaves_it_out() {
    init_no_event_loop();
    let host = WideSettings::new().unwrap();
    for width in [BREAKPOINT_WIDTH - 1.0, 1040.0, 460.0] {
        assert_eq!(
            pages_chosen_down_the_navigation(&host, width),
            0,
            "listed at {width}"
        );
    }
}

#[test]
fn a_press_off_the_preset_menu_closes_it() {
    init_no_event_loop();
    let host = PresetMenu::new().unwrap();
    let (closed, close) = counter();
    host.on_preset_menu_clicked(close);
    size_to(&host, DESKTOP);
    click(&host, DESKTOP.0 - 4.0, DESKTOP.1 / 2.0);
    assert_eq!(*closed.borrow(), 1);
}

#[test]
fn a_downloaded_albums_menu_and_a_songs_heart_can_be_pressed() {
    init_no_event_loop();
    let host = Downloads::new().unwrap();
    host.set_albums(ModelRc::new(VecModel::from(vec![TileSummary::default()])));
    host.set_songs(ModelRc::new(VecModel::from(
        vec![DownloadedSong::default()],
    )));
    let (menus, menu) = counter();
    let (hearts, heart) = counter();
    host.on_album_menu_clicked(move |_| menu());
    host.on_song_heart_clicked(move |_| heart());
    size_to(&host, DESKTOP);
    click_all_over(&host, DESKTOP);
    assert!(*menus.borrow() > 0, "no press reached the tile's menu");
    assert!(*hearts.borrow() > 0, "no press reached the song's heart");
}

#[test]
fn a_station_that_is_not_the_listeners_own_is_offered_to_be_saved() {
    init_no_event_loop();
    let host = SaveMenu::new().unwrap();
    let (saved, save) = counter();
    let (edited, edit) = counter();
    host.on_station_saved(save);
    host.on_station_edited(edit);
    size_to(&host, DESKTOP);
    click(&host, 460.0, 424.0);
    assert_eq!((*saved.borrow(), *edited.borrow()), (1, 0));
}
