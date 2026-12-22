//! The gestures that pick a row or a tile into the selection, pressed where a person would.
//!
//! A test of its own, as `controls.rs` is: compiled into the library's tests these screens run the
//! compiler out of memory.
#![cfg(feature = "next")]

use std::cell::RefCell;
use std::rc::Rc;

use std::time::Duration;

use i_slint_backend_testing::{init_no_event_loop, mock_elapsed_time};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};

mod screens {
    slint::slint! {
        import { TrackRow } from "../ui/design/rows.slint";
        import { MediaTile } from "../ui/design/media.slint";
        import { Selecting } from "../ui/design/selection.slint";
        import { Touch } from "../ui/design/touch.slint";
        export { Selecting, Touch }

        // A row and a tile that can be picked, and a row that cannot, one under another.
        export component Pickables inherits Window {
            callback row-chosen(bool);
            callback row-clicked();
            callback plain-chosen(bool);
            callback plain-clicked();
            callback tile-chosen(bool);
            callback tile-clicked();
            callback tile-menu-clicked();
            out property <length> row-y: row.y + row.height / 2;
            out property <length> plain-y: plain.y + plain.height / 2;
            out property <length> tile-x: tile.x + tile.width / 2;
            out property <length> tile-y: tile.y + tile.width / 2;

            row := TrackRow {
                x: 0;
                y: 0;
                width: root.width;
                title: "Picked";
                pickable: true;
                chosen(range) => { root.row-chosen(range); }
                clicked => { root.row-clicked(); }
            }
            plain := TrackRow {
                x: 0;
                y: row.height;
                width: root.width;
                title: "Plain";
                chosen(range) => { root.plain-chosen(range); }
                clicked => { root.plain-clicked(); }
            }
            tile := MediaTile {
                x: 0;
                y: row.height + plain.height;
                title: "Tile";
                pickable: true;
                chosen(range) => { root.tile-chosen(range); }
                clicked => { root.tile-clicked(); }
                menu-clicked => { root.tile-menu-clicked(); }
            }
        }
    }
}

use screens::*;

const DESKTOP: (f32, f32) = (1280.0, 800.0);
/// More presses of Tab than there are things on the screen to take the focus.
const TABS: usize = 12;

/// What each callback was called with, in order.
type Calls = Rc<RefCell<Vec<String>>>;

struct Host {
    screen: Pickables,
    calls: Calls,
}

fn host() -> Host {
    init_no_event_loop();
    let screen = Pickables::new().unwrap();
    let calls = Calls::default();
    let record = |name: &'static str| {
        let calls = calls.clone();
        move || calls.borrow_mut().push(name.to_owned())
    };
    let record_range = |name: &'static str| {
        let calls = calls.clone();
        move |range: bool| calls.borrow_mut().push(format!("{name}({range})"))
    };
    screen.on_row_chosen(record_range("row-chosen"));
    screen.on_row_clicked(record("row-clicked"));
    screen.on_plain_chosen(record_range("plain-chosen"));
    screen.on_plain_clicked(record("plain-clicked"));
    screen.on_tile_chosen(record_range("tile-chosen"));
    screen.on_tile_clicked(record("tile-clicked"));
    screen.on_tile_menu_clicked(record("tile-menu-clicked"));
    screen
        .window()
        .set_size(LogicalSize::new(DESKTOP.0, DESKTOP.1));
    screen.show().unwrap();
    Host { screen, calls }
}

impl Host {
    fn row(&self) -> LogicalPosition {
        LogicalPosition::new(DESKTOP.0 / 3.0, self.screen.get_row_y())
    }

    fn plain(&self) -> LogicalPosition {
        LogicalPosition::new(DESKTOP.0 / 3.0, self.screen.get_plain_y())
    }

    fn tile(&self) -> LogicalPosition {
        LogicalPosition::new(self.screen.get_tile_x(), self.screen.get_tile_y())
    }

    fn press(&self, position: LogicalPosition, button: PointerEventButton) {
        let window = self.screen.window();
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }

    fn click(&self, position: LogicalPosition) {
        self.press(position, PointerEventButton::Left);
    }

    /// Clicks with `key` held down.
    fn click_holding(&self, keys: &[Key], position: LogicalPosition) {
        let window = self.screen.window();
        for &key in keys {
            window.dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        }
        self.click(position);
        for &key in keys.iter().rev() {
            window.dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        }
    }

    /// Presses Tab until the keys `then` pick something, as a person moves the focus to a row.
    fn tab_and_press(&self, then: &[Key]) {
        let window = self.screen.window();
        let key = |text: SharedString, is_down: bool| {
            window.dispatch_event(if is_down {
                WindowEvent::KeyPressed { text }
            } else {
                WindowEvent::KeyReleased { text }
            });
        };
        for _ in 0..TABS {
            key(Key::Tab.into(), true);
            key(Key::Tab.into(), false);
            for &down in then {
                key(down.into(), true);
            }
            for &up in then.iter().rev() {
                key(up.into(), false);
            }
            if !self.calls().is_empty() {
                return;
            }
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    fn open(&self) {
        self.screen.global::<Selecting>().set_open(true);
    }

    /// Holds a finger on `position` for `ms`, sliding it `slide` px to the side first, and lets go.
    fn hold(&self, position: LogicalPosition, ms: u64, slide: f32) {
        self.hold_sliding(position, ms, (slide, 0.0));
    }

    /// Holds a finger on `position` for `ms`, sliding it by `(dx, dy)` px first, and lets go.
    fn hold_sliding(&self, position: LogicalPosition, ms: u64, (dx, dy): (f32, f32)) {
        self.screen.global::<Touch>().set_finger(true);
        let window = self.screen.window();
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        let position = LogicalPosition::new(position.x + dx, position.y + dy);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        mock_elapsed_time(Duration::from_millis(ms));
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
}

#[test]
fn a_click_plays_a_row_and_opens_a_tile_while_nothing_is_picked() {
    let host = host();
    host.click(host.row());
    host.click(host.tile());
    assert_eq!(host.calls(), ["row-clicked", "tile-clicked"]);
}

#[test]
fn a_right_click_picks_a_row_and_a_tile_once() {
    let host = host();
    host.press(host.row(), PointerEventButton::Right);
    host.press(host.tile(), PointerEventButton::Right);
    assert_eq!(host.calls(), ["row-chosen(false)", "tile-chosen(false)"]);
}

#[test]
fn a_shift_click_picks_a_range_and_a_ctrl_click_one() {
    let host = host();
    host.click_holding(&[Key::Shift], host.row());
    host.click_holding(&[Key::Control], host.row());
    host.click_holding(&[Key::Shift], host.tile());
    host.click_holding(&[Key::Control], host.tile());
    assert_eq!(
        host.calls(),
        [
            "row-chosen(true)",
            "row-chosen(false)",
            "tile-chosen(true)",
            "tile-chosen(false)"
        ]
    );
}

#[test]
fn shift_and_ctrl_together_pick_a_range() {
    let host = host();
    host.click_holding(&[Key::Shift, Key::Control], host.row());
    assert_eq!(host.calls(), ["row-chosen(true)"]);
}

#[test]
fn while_picking_a_click_picks_instead_of_playing() {
    let host = host();
    host.open();
    host.click(host.row());
    host.click(host.tile());
    assert_eq!(host.calls(), ["row-chosen(false)", "tile-chosen(false)"]);
}

#[test]
fn a_row_that_cannot_be_picked_keeps_its_click_and_ignores_the_gestures() {
    let host = host();
    host.open();
    host.click(host.plain());
    host.press(host.plain(), PointerEventButton::Right);
    host.click_holding(&[Key::Shift], host.plain());
    host.click_holding(&[Key::Control], host.plain());
    assert_eq!(
        host.calls(),
        ["plain-clicked", "plain-clicked", "plain-clicked"]
    );
}

#[test]
fn the_menu_key_picks_the_row_with_the_focus() {
    let host = host();
    host.tab_and_press(&[Key::Menu]);
    assert_eq!(host.calls(), ["row-chosen(false)"]);
}

/// Past the 500 ms a finger is held for to pick.
const HELD_MS: u64 = 600;
/// Further than the 8 px a finger may slide and still be held.
const SLID_PX: f32 = 20.0;

#[test]
fn a_held_finger_picks_a_row_and_a_tile_once_and_opens_no_menu() {
    let host = host();
    host.hold(host.row(), HELD_MS, 0.0);
    host.hold(host.tile(), HELD_MS, 0.0);
    assert_eq!(host.calls(), ["row-chosen(false)", "tile-chosen(false)"]);
}

#[test]
fn a_short_hold_or_a_sliding_finger_is_a_click() {
    let host = host();
    host.hold(host.row(), 300, 0.0);
    host.hold(host.row(), HELD_MS, SLID_PX);
    host.hold(host.tile(), 300, 0.0);
    host.hold(host.tile(), HELD_MS, SLID_PX);
    assert_eq!(
        host.calls(),
        ["row-clicked", "row-clicked", "tile-clicked", "tile-clicked"]
    );
}

#[test]
fn a_finger_slid_further_than_allowed_on_a_slant_is_a_click() {
    let host = host();
    // 6 px each way is 8.5 px away: past the 8 px, though neither axis is.
    host.hold_sliding(host.row(), HELD_MS, (6.0, 6.0));
    host.hold_sliding(host.row(), HELD_MS, (5.0, 5.0));
    assert_eq!(host.calls(), ["row-clicked", "row-chosen(false)"]);
}

#[test]
fn a_held_menu_key_picks_once() {
    let host = host();
    host.tab_and_press(&[Key::Menu]);
    let window = host.screen.window();
    for _ in 0..3 {
        window.dispatch_event(WindowEvent::KeyPressRepeated {
            text: Key::Menu.into(),
        });
    }
    assert_eq!(host.calls(), ["row-chosen(false)"]);
}

#[test]
fn shift_f10_picks_the_row_with_the_focus() {
    let host = host();
    host.tab_and_press(&[Key::Shift, Key::F10]);
    assert_eq!(host.calls(), ["row-chosen(false)"]);
}

#[test]
fn f10_alone_picks_nothing() {
    let host = host();
    host.tab_and_press(&[Key::F10]);
    assert_eq!(host.calls(), Vec::<String>::new());
}
