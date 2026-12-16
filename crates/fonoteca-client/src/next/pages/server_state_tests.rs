//! What the screens show of the server itself: what it lacks is hidden, and not answering is said.

use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, PhysicalSize, Timer};

use crate::next::ui::{
    AppWindow, Chrome, OnboardingPage, Route, ServerState, SharedChrome, SidebarPage,
};
use crate::next::{Sample, SamplePlayer, wire};

const DESKTOP: (u32, u32) = (1440, 900);
const PHONE: (u32, u32) = (412, 915);

fn settle() {
    Timer::single_shot(Duration::from_millis(600), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn shows(ui: &AppWindow, label: &str) -> bool {
    ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .is_some()
}

/// Writes the window as a PNG to $SNAPSHOT_DIR, where one is set.
fn photograph(ui: &AppWindow, name: &str, (width, height): (u32, u32)) {
    let Ok(directory) = std::env::var("SNAPSHOT_DIR") else {
        return;
    };
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec())
        .unwrap()
        .save(std::path::Path::new(&directory).join(format!("{name}.png")))
        .unwrap();
}

fn show(ui: &AppWindow, (width, height): (u32, u32)) {
    ui.window().set_size(PhysicalSize::new(width, height));
    settle();
}

#[test]
#[ignore = "needs a display"]
fn what_the_server_lacks_is_not_listed() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    ui.show().unwrap();
    show(&ui, DESKTOP);
    let lacked = ["Tags", "Composers", "Compositions"];
    assert!(lacked.iter().all(|label| shows(&ui, label)));

    let state = ui.global::<ServerState>();
    state.set_has_compositions(false);
    state.set_has_tags(false);
    settle();
    assert!(!lacked.iter().any(|label| shows(&ui, label)));
    assert!(shows(&ui, "Folders"));
    photograph(&ui, "lacking-sidebar", DESKTOP);

    // The longest message said in a toast, whose end only the picture can check.
    show(&ui, (1280, 900));
    let chrome = ui.global::<Chrome>();
    chrome.set_toast_message("There are no more songs that sound alike to play.".into());
    settle();
    photograph(&ui, "longest-toast", (1280, 900));
    chrome.set_toast_message("".into());
    show(&ui, DESKTOP);

    let shared = ui.global::<SharedChrome>();
    shared.invoke_page_selected(SidebarPage::Home);
    settle();
    assert!(!shows(&ui, "composers") && !shows(&ui, "compositions"));
    photograph(&ui, "lacking-home", DESKTOP);
    show(&ui, PHONE);
    assert!(!shows(&ui, "composers") && !shows(&ui, "compositions"));
    photograph(&ui, "lacking-home-phone", PHONE);
}

#[test]
#[ignore = "needs a display"]
fn an_unreachable_server_keeps_the_library_on_its_downloads() {
    let ui = AppWindow::new().unwrap();
    let (sample, is_switched_off) = Sample::unreachable();
    wire(&ui, sample, SamplePlayer::new());
    ui.global::<OnboardingPage>().invoke_begin();
    ui.show().unwrap();
    show(&ui, DESKTOP);
    let chrome = ui.global::<Chrome>();
    assert_eq!(chrome.get_route(), Route::Downloads);
    let problem = ui.global::<ServerState>().get_problem();
    assert!(
        problem.starts_with("Your server didn't answer"),
        "{problem}"
    );
    assert!(shows(&ui, "Try again"));
    photograph(&ui, "unreachable", DESKTOP);
    show(&ui, PHONE);
    photograph(&ui, "unreachable-phone", PHONE);

    ui.global::<ServerState>().invoke_try_again();
    settle();
    assert!(shows(&ui, "Try again"), "it still does not answer");

    // Asked again by itself while the downloads are shown.
    is_switched_off.set(false);
    settle();
    assert_eq!(ui.global::<ServerState>().get_problem(), "");
    assert_eq!(chrome.get_route(), Route::Downloads);
    assert!(!shows(&ui, "Try again"));
}
