//! What a finger does to a page on a phone: it follows the finger, glides on as Android's lists do,
//! is caught by the next touch, pulls to refresh and swipes in from a side to go back or forward.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Timer};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::sample::{Sample, SamplePlayer};
use crate::next::ui::{AppWindow, Chrome, Route, Touch};

const PHONE: (u32, u32) = (412, 600);
/// Where on the page a finger lands: clear of the edges the swipes start from, and of any control.
const LANDING: LogicalPosition = LogicalPosition { x: 200.0, y: 400.0 };
/// A finger at 2000 px/s moves 32 px in a frame.
const FRAME_MS: u64 = 16;
const STEP: f32 = 32.0;
/// Android's glide of a fling at 2000 px/s, which Slint 1.18's Flickable overshoots at 1000 px.
const GLIDE_AT_2000: f32 = 647.4;
const TOLERANCE: f32 = 1.0;
/// What a glide may still go on by in the frame or two between a finger landing and it seeing it.
const LATE: f32 = 40.0;

fn idle(ms: u64) {
    Timer::single_shot(Duration::from_millis(ms), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

/// A phone's window on the Tags page, which is long,, opened from another page so that there is one to go back
/// to, with a finger as its pointer.
fn phone() -> (AppWindow, Ctx) {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    ui.window().set_size(PhysicalSize::new(PHONE.0, PHONE.1));
    ctx.nav.open(&ctx, Place::of(Route::Home));
    ctx.nav.open(&ctx, Place::of(Route::Tags));
    idle(300);
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LANDING,
        delta_x: 0.0,
        delta_y: -100_000.0,
    });
    idle(300);
    let scrollable = page_at(&ui);
    assert!(scrollable > 1500.0, "the page scrolls only {scrollable} px");
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: LANDING,
        delta_x: 0.0,
        delta_y: 100_000.0,
    });
    idle(300);
    ui.global::<Touch>().set_finger(true);
    (ui, ctx)
}

/// How far the page has gone up from its top.
fn page_at(ui: &AppWindow) -> f32 {
    -ui.global::<Touch>().get_page_at()
}

/// Puts a finger down at `from` and moves it by each (wait, dx, dy) from where it went down. Lets
/// go `rest` ms after the last, and leaves the window, as a finger lifted from a phone does.
fn drag(ui: &AppWindow, from: LogicalPosition, path: &[(u64, f32, f32)], rest: u64) {
    let (window, button) = (ui.window(), PointerEventButton::Left);
    window.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    let mut position = from;
    for &(ms, dx, dy) in path {
        idle(ms);
        position = LogicalPosition::new(from.x + dx, from.y + dy);
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    idle(rest);
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.dispatch_event(WindowEvent::PointerExited);
}

/// A drag up at 2000 px/s, `frames` frames long.
fn swipe_up(frames: u32) -> Vec<(u64, f32, f32)> {
    (1..=frames)
        .map(|frame| (FRAME_MS, 0.0, -STEP * frame as f32))
        .collect()
}

/// Waits for the page to stop, and gives where it stopped.
fn settled(ui: &AppWindow) -> f32 {
    let mut last = page_at(ui);
    for _ in 0..50 {
        idle(200);
        let now = page_at(ui);
        if now == last {
            return now;
        }
        last = now;
    }
    panic!("the page is still moving at {last}");
}

#[test]
#[ignore = "needs a display"]
fn a_finger_drags_the_page_with_it() {
    let (ui, _ctx) = phone();
    let before = page_at(&ui);
    drag(
        &ui,
        LANDING,
        &[
            (FRAME_MS, 0.0, -20.0),
            (FRAME_MS, 0.0, -70.0),
            (FRAME_MS, 0.0, -120.0),
        ],
        100,
    );
    let moved = page_at(&ui) - before;
    assert!(
        (moved - 120.0).abs() < TOLERANCE,
        "the page followed {moved} of 120 px"
    );
    assert_eq!(
        settled(&ui),
        page_at(&ui),
        "a finger resting before it lets go glides nothing"
    );
}

#[test]
#[ignore = "needs a display"]
fn a_fling_glides_as_far_as_android_does() {
    let (ui, _ctx) = phone();
    let before = page_at(&ui);
    drag(&ui, LANDING, &swipe_up(4), 0);
    let let_go = page_at(&ui);
    let glided = settled(&ui) - let_go;
    assert!(
        let_go - before > 100.0,
        "followed {} of 128 px",
        let_go - before
    );
    // The test's frames come slower than 16 ms, by as much as the machine is busy, so its finger
    // goes slower than 2000 px/s and glides less; Slint's own Flickable glides 1000 px at the full
    // speed, which no finger of the test's reaches.
    assert!(
        (GLIDE_AT_2000 * 0.4..=GLIDE_AT_2000 * 1.01).contains(&glided),
        "glided {glided} px, Android's is {GLIDE_AT_2000}"
    );
}

#[test]
#[ignore = "needs a display"]
fn a_finger_that_stops_a_glide_taps_nothing() {
    let (ui, _ctx) = phone();
    drag(&ui, LANDING, &swipe_up(4), 0);
    let let_go = page_at(&ui);
    let route = ui.global::<Chrome>().get_route();
    idle(150);
    let moving = page_at(&ui);
    assert!(moving > let_go, "the glide had not begun");
    let window = ui.window();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerPressed {
        position: LANDING,
        button,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LANDING,
        button,
    });
    window.dispatch_event(WindowEvent::PointerExited);
    idle(500);
    assert!(
        page_at(&ui) - moving < LATE,
        "the glide went on {} px after a finger landed",
        page_at(&ui) - moving
    );
    assert_eq!(
        ui.global::<Chrome>().get_route(),
        route,
        "the tap that stopped the glide opened something"
    );
}

#[test]
#[ignore = "needs a display"]
fn a_pull_down_from_the_top_asks_for_the_page_again() {
    let (ui, _ctx) = phone();
    let refreshed = Rc::new(Cell::new(0));
    ui.global::<Touch>().on_refresh({
        let refreshed = refreshed.clone();
        move || refreshed.set(refreshed.get() + 1)
    });
    drag(
        &ui,
        LANDING,
        &[(FRAME_MS, 0.0, 20.0), (FRAME_MS, 0.0, 40.0)],
        100,
    );
    assert_eq!(refreshed.get(), 0, "a short pull asked");
    drag(
        &ui,
        LANDING,
        &[(FRAME_MS, 0.0, 20.0), (FRAME_MS, 0.0, 90.0)],
        100,
    );
    assert_eq!(refreshed.get(), 1, "a long pull did not ask");
}

#[test]
#[ignore = "needs a display"]
fn a_swipe_in_from_the_left_edge_goes_back() {
    let (ui, _ctx) = phone();
    let back = Rc::new(Cell::new(0));
    ui.global::<Touch>().on_back({
        let back = back.clone();
        move || back.set(back.get() + 1)
    });
    let edge = LogicalPosition::new(4.0, 300.0);
    drag(&ui, edge, &[(FRAME_MS, 30.0, 0.0)], 50);
    assert_eq!(back.get(), 0, "a short swipe went back");
    drag(
        &ui,
        edge,
        &[(FRAME_MS, 40.0, 0.0), (FRAME_MS, 100.0, 0.0)],
        50,
    );
    assert_eq!(back.get(), 1, "a long swipe from the edge did not go back");
    drag(
        &ui,
        LANDING,
        &[(FRAME_MS, 40.0, 0.0), (FRAME_MS, 100.0, 0.0)],
        50,
    );
    assert_eq!(back.get(), 1, "a swipe from the middle went back");
}

#[test]
#[ignore = "needs a display"]
fn a_mouse_does_not_drag_the_page() {
    let (ui, _ctx) = phone();
    ui.global::<Touch>().set_finger(false);
    let before = page_at(&ui);
    drag(&ui, LANDING, &swipe_up(4), 0);
    idle(500);
    assert_eq!(page_at(&ui), before, "a mouse dragged the page");
}

/// The first tile of the first shelf on the page: what it is called, and where it is.
fn first_tile(ui: &AppWindow) -> (String, LogicalPosition) {
    let tile = ElementHandle::find_by_element_type_name(ui, "MediaTile")
        .next()
        .expect("a shelf with a tile");
    (
        tile.accessible_label().unwrap_or_default().to_string(),
        tile.absolute_position(),
    )
}

/// Where the tile called `label` is, unless it has slid out of sight, where it is no longer among
/// the elements.
fn tile_at(ui: &AppWindow, label: &str) -> Option<LogicalPosition> {
    ElementHandle::find_by_element_type_name(ui, "MediaTile")
        .find(|tile| tile.accessible_label().unwrap_or_default() == label)
        .map(|tile| tile.absolute_position())
}

/// A phone's window on Home, where the shelves are, with a finger as its pointer.
fn phone_on_home() -> (AppWindow, Ctx) {
    phone_on_home_at(PHONE.0)
}

fn phone_on_home_at(width: u32) -> (AppWindow, Ctx) {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    ui.window().set_size(PhysicalSize::new(width, 900));
    ctx.nav.open(&ctx, Place::of(Route::Home));
    for _ in 0..20 {
        idle(200);
        if ElementHandle::find_by_element_type_name(&ui, "MediaTile")
            .next()
            .is_some()
        {
            break;
        }
    }
    ui.global::<Touch>().set_finger(true);
    (ui, ctx)
}

#[test]
#[ignore = "needs a display"]
fn a_finger_slides_a_shelf_and_leaves_the_page() {
    let (ui, _ctx) = phone_on_home();
    let (label, before) = first_tile(&ui);
    let on_tile = LogicalPosition::new(before.x + 60.0, before.y + 60.0);
    // A finger's first move is a few pixels, which finds the shelf before the page decides.
    drag(
        &ui,
        on_tile,
        &[
            (FRAME_MS, -4.0, 1.0),
            (FRAME_MS, -20.0, 2.0),
            (FRAME_MS, -70.0, 4.0),
            (FRAME_MS, -120.0, 6.0),
        ],
        100,
    );
    let after = tile_at(&ui, &label).expect("the tile is still in sight");
    assert!(
        (before.x - after.x - 120.0).abs() < TOLERANCE,
        "the shelf followed {} of 120 px",
        before.x - after.x
    );
    assert!(
        (after.y - before.y).abs() < TOLERANCE,
        "the page moved {} px",
        after.y - before.y
    );
    assert_eq!(page_at(&ui), 0.0, "the page scrolled");
}

#[test]
#[ignore = "needs a display"]
fn a_finger_going_up_on_a_shelf_scrolls_the_page() {
    let (ui, _ctx) = phone_on_home();
    let (label, before) = first_tile(&ui);
    let on_tile = LogicalPosition::new(before.x + 60.0, before.y + 60.0);
    drag(
        &ui,
        on_tile,
        &[
            (FRAME_MS, 2.0, -20.0),
            (FRAME_MS, 4.0, -70.0),
            (FRAME_MS, 6.0, -120.0),
        ],
        100,
    );
    assert!(
        page_at(&ui) > 100.0,
        "the page scrolled {} px",
        page_at(&ui)
    );
    let after = tile_at(&ui, &label).expect("the tile is still in sight");
    assert!(
        (after.x - before.x).abs() < TOLERANCE,
        "the shelf slid {} px",
        before.x - after.x
    );
}

#[test]
#[ignore = "needs a display"]
fn a_shelf_glides_on_when_a_finger_lets_go_of_it_moving() {
    let (ui, _ctx) = phone_on_home();
    let (label, before) = first_tile(&ui);
    let on_tile = LogicalPosition::new(before.x + 150.0, before.y + 60.0);
    let mut path = vec![(FRAME_MS, -4.0, 0.0)];
    path.extend((1..=4).map(|frame| (FRAME_MS, -STEP * frame as f32, 0.0)));
    drag(&ui, on_tile, &path, 0);
    let let_go = tile_at(&ui, &label).expect("the tile is still in sight").x;
    idle(1500);
    // Out of sight is further than a tile's width on.
    let after = tile_at(&ui, &label).map_or(f32::NEG_INFINITY, |at| at.x);
    assert!(
        let_go - after > 50.0,
        "the shelf stopped dead when let go: {} px",
        let_go - after
    );
}

#[test]
#[ignore = "needs a display"]
fn a_finger_on_an_eq_point_moves_the_point_and_not_the_page() {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    ui.window().set_size(PhysicalSize::new(PHONE.0, 900));
    ctx.nav.open(&ctx, Place::of(Route::SettingSound));
    idle(500);
    ui.global::<Touch>().set_finger(true);
    let moves = Rc::new(Cell::new(0));
    ui.global::<crate::next::ui::SoundPage>().on_point_moved({
        let moves = moves.clone();
        move |_, _, _| moves.set(moves.get() + 1)
    });
    // The graph lies below the top of a phone's page, and a point out of sight is not among the
    // elements: scroll to it by the wheel.
    for _ in 0..30 {
        if ElementHandle::find_by_element_type_name(&ui, "BandBadge")
            .next()
            .is_some()
        {
            break;
        }
        ui.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LANDING,
            delta_x: 0.0,
            delta_y: -150.0,
        });
        idle(100);
    }
    let scrolled_to = page_at(&ui);
    // The band rows have a badge too; the graph's alone has a control to drag.
    let point = ElementHandle::find_by_element_type_name(&ui, "BandBadge")
        .find(|badge| {
            badge
                .query_descendants()
                .match_type_name("TouchArea")
                .find_first()
                .is_some()
        })
        .expect("a band on the graph");
    let (at, size) = (point.absolute_position(), point.size());
    let middle = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    // A finger's first move over a point is a few pixels more across than up or down, as it is
    // when it lands to drag. The page holds a press back for 100 ms to see where it goes, so the
    // point has the drag from there on.
    drag(
        &ui,
        middle,
        &[
            (0, 4.0, 3.0),
            (150, 6.0, 14.0),
            (FRAME_MS, 8.0, 30.0),
            (FRAME_MS, 10.0, 60.0),
        ],
        100,
    );
    assert!(moves.get() > 0, "the point did not move");
    assert_eq!(
        page_at(&ui),
        scrolled_to,
        "the page scrolled under the point"
    );
}

/// Phones of other widths than the design's: a shelf shows whole tiles to its edge, and never half
/// of one.
#[test]
#[ignore = "needs a display"]
fn a_phones_shelf_shows_whole_tiles_across_its_width() {
    for width in [360_u32, 393, 412, 430] {
        let (ui, _ctx) = phone_on_home_at(width);
        idle(300);
        let tiles: Vec<_> = ElementHandle::find_by_element_type_name(&ui, "MediaTile").collect();
        let first = &tiles[0];
        let (left, side) = (first.absolute_position().x, first.size().width);
        let seen = tiles
            .iter()
            .filter(|tile| tile.absolute_position().y == first.absolute_position().y)
            .filter(|tile| tile.absolute_position().x < width as f32)
            .count();
        let last = tiles
            .iter()
            .filter(|tile| tile.absolute_position().y == first.absolute_position().y)
            .nth(seen - 1)
            .unwrap();
        let right = last.absolute_position().x + last.size().width;
        assert_eq!(left, 16.0, "at {width}");
        assert!(side > 140.0, "tiles at {width} are {side} wide");
        assert!(
            (right - (width as f32 - 16.0)).abs() < TOLERANCE,
            "at {width} the last whole tile ends at {right}, short of the edge"
        );
        ui.hide().unwrap();
    }
}

#[test]
#[ignore = "needs a display"]
fn a_finger_swipes_between_the_lists_of_the_stats() {
    let (ui, _ctx) = phone_on_home();
    let home = ui.global::<crate::next::ui::HomePage>();
    assert_eq!(home.get_ranking_page(), 0);
    // The lists are far down the page: the wheel brings them up.
    let mut list = None;
    for _ in 0..40 {
        list = ElementHandle::find_by_element_type_name(&ui, "RankingColumn").next();
        if list.as_ref().is_some_and(|list| {
            let y = list.absolute_position().y;
            (100.0..700.0).contains(&y)
        }) {
            break;
        }
        ui.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LANDING,
            delta_x: 0.0,
            delta_y: -150.0,
        });
        idle(60);
    }
    let list = list.expect("the lists are on the page");
    let at = list.absolute_position();
    let on_list = LogicalPosition::new(300.0, at.y + 40.0);
    drag(
        &ui,
        on_list,
        &[
            (FRAME_MS, -4.0, 1.0),
            (FRAME_MS, -40.0, 2.0),
            (FRAME_MS, -90.0, 3.0),
            (FRAME_MS, -150.0, 4.0),
        ],
        100,
    );
    idle(200);
    assert_eq!(
        home.get_ranking_page(),
        1,
        "a swipe left shows the next list"
    );
    drag(
        &ui,
        on_list,
        &[
            (FRAME_MS, 4.0, 1.0),
            (FRAME_MS, 40.0, 2.0),
            (FRAME_MS, 90.0, 3.0),
            (FRAME_MS, 150.0, 4.0),
        ],
        100,
    );
    idle(200);
    assert_eq!(home.get_ranking_page(), 0, "a swipe right goes back");
}
