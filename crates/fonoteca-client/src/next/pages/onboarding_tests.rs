//! Signs in and out in a real window with the keyboard and the pointer, and photographs the steps.

use std::path::PathBuf;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString, Timer};

use crate::next::ui::{
    AccountPage, AppWindow, Chrome, OnboardingPage, Route, ServerSearch, SharedChrome,
    SignInMethod, Step,
};

const DESKTOP: (u32, u32) = (1440, 960);
const TABLET: (u32, u32) = (900, 1100);
const PHONE: (u32, u32) = (412, 915);
const SERVER: &str = "https://music.example.org";

fn settle() {
    Timer::single_shot(Duration::from_millis(200), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

fn show(ui: &AppWindow, (width, height): (u32, u32)) {
    ui.show().unwrap();
    ui.window().set_size(PhysicalSize::new(width, height));
    settle();
}

fn first_run(size: (u32, u32)) -> AppWindow {
    let ui = AppWindow::new().unwrap();
    crate::next::open_first_run(&ui);
    show(&ui, size);
    ui
}

fn photograph(ui: &AppWindow, name: &str) {
    let directory = PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    let pixels = ui.window().take_snapshot().unwrap();
    image::RgbaImage::from_raw(pixels.width(), pixels.height(), pixels.as_bytes().to_vec())
        .unwrap()
        .save(directory.join(format!("onboarding-{name}.png")))
        .unwrap();
}

fn send(ui: &AppWindow, text: impl Into<SharedString>) {
    let text = text.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn press(ui: &AppWindow, key: impl Into<SharedString>) {
    send(ui, key);
    settle();
}

fn type_text(ui: &AppWindow, text: &str) {
    for character in text.chars() {
        send(ui, character.to_string());
    }
    settle();
}

/// Types over what the focused box holds.
fn retype(ui: &AppWindow, text: &str) {
    let control = SharedString::from(Key::Control);
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: control.clone(),
    });
    send(ui, "a");
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text: control });
    type_text(ui, text);
}

fn click_on(ui: &AppWindow, label: &str) {
    // A heading or a field's name can read the same as the control to press.
    let element = ElementHandle::find_by_accessible_label(ui, label)
        .find(|element| element.accessible_role() != Some(AccessibleRole::Text))
        .unwrap_or_else(|| panic!("nothing is labelled {label}"));
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

/// From the API key's box back to the choice before it.
fn choose_password(ui: &AppWindow) {
    press(ui, Key::Backtab);
    press(ui, Key::Return);
    assert_eq!(
        ui.global::<OnboardingPage>().get_method(),
        SignInMethod::Password
    );
}

fn step_of(ui: &AppWindow) -> Step {
    ui.global::<Chrome>().get_step()
}

fn assert_in_the_library_with_nothing_behind(ui: &AppWindow) {
    let chrome = ui.global::<Chrome>();
    assert_eq!(chrome.get_step(), Step::Done);
    assert_eq!(chrome.get_route(), Route::Home);
    assert!(!chrome.get_can_go_back());
    let page = ui.global::<OnboardingPage>();
    assert_eq!(page.get_password(), "");
    assert_eq!(page.get_api_key(), "");
    assert_eq!(page.get_token(), "");
}

#[test]
#[ignore = "needs a display"]
fn the_keyboard_alone_gets_from_a_first_run_to_the_library() {
    let ui = first_run(DESKTOP);
    let page = ui.global::<OnboardingPage>();
    assert_eq!(step_of(&ui), Step::Server);
    assert_eq!(page.get_search(), ServerSearch::Found);
    photograph(&ui, "found-desktop");

    // The found server, Look again, then the link.
    for _ in 0..3 {
        press(&ui, Key::Tab);
    }
    press(&ui, Key::Return);
    assert_eq!(page.get_search(), ServerSearch::Address);

    press(&ui, Key::Return);
    assert_eq!(page.get_search(), ServerSearch::Address, "nothing typed");
    type_text(&ui, "nowhere.example.org");
    press(&ui, Key::Return);
    assert_eq!(page.get_search(), ServerSearch::NoAnswer);
    assert_eq!(page.get_address(), "https://nowhere.example.org");
    photograph(&ui, "no-answer-desktop");

    retype(&ui, "music.example.org");
    press(&ui, Key::Return);
    assert_eq!(step_of(&ui), Step::SignIn);
    assert_eq!(page.get_address(), SERVER);
    assert!(!page.get_connection_is_plain());

    choose_password(&ui);
    type_text(&ui, "sample");
    press(&ui, Key::Tab);
    type_text(&ui, "wrong");
    press(&ui, Key::Return);
    assert_eq!(step_of(&ui), Step::SignIn);
    assert_eq!(page.get_error(), "Wrong username or password.");
    photograph(&ui, "refused-desktop");

    press(&ui, Key::Escape);
    assert_eq!(step_of(&ui), Step::Server);
    assert_eq!(page.get_error(), "");
    assert_eq!(page.get_password(), "", "no secret is left behind");
    // The address is still in its focused box.
    press(&ui, Key::Return);
    assert_eq!(step_of(&ui), Step::SignIn);

    // The name is kept, so the password is where typing goes.
    type_text(&ui, "sample-password");
    press(&ui, Key::Return);
    assert_eq!(step_of(&ui), Step::Listenbrainz);
    assert_eq!(page.get_password(), "");

    type_text(&ui, "short");
    press(&ui, Key::Return);
    assert_eq!(page.get_error(), "ListenBrainz doesn't accept this token.");
    photograph(&ui, "listenbrainz-desktop");
    retype(&ui, "a-long-enough-token");
    press(&ui, Key::Return);
    assert_in_the_library_with_nothing_behind(&ui);

    page.invoke_begin();
    settle();
    assert_eq!(step_of(&ui), Step::Done, "the sign-in was kept");
}

#[test]
#[ignore = "needs a display"]
fn a_phone_signs_in_with_an_api_key_by_touch() {
    let ui = first_run(PHONE);
    let page = ui.global::<OnboardingPage>();
    photograph(&ui, "found-phone");
    click_on(&ui, "Sample server");
    assert_eq!(step_of(&ui), Step::SignIn);

    click_on(&ui, "API key");
    assert_eq!(page.get_method(), SignInMethod::ApiKey);
    type_text(&ui, "not-the-key");
    click_on(&ui, "Sign in");
    assert_eq!(page.get_error(), "Invalid API key.");
    photograph(&ui, "refused-phone");

    click_on(&ui, "Username and password");
    assert_eq!(page.get_error(), "", "the other way has not been refused");
    click_on(&ui, "API key");
    retype(&ui, "sample-api-key");
    click_on(&ui, "Sign in");
    assert_eq!(step_of(&ui), Step::Listenbrainz);
    photograph(&ui, "listenbrainz-phone");
    click_on(&ui, "Skip");
    assert_in_the_library_with_nothing_behind(&ui);
}

#[test]
#[ignore = "needs a display"]
fn a_tablet_has_the_brand_over_the_step_and_warns_of_a_plain_connection() {
    let ui = first_run(TABLET);
    let page = ui.global::<OnboardingPage>();
    photograph(&ui, "found-tablet");
    click_on(&ui, "Type the address instead");
    type_text(&ui, "http://music.example.org");
    click_on(&ui, "Continue");
    assert_eq!(step_of(&ui), Step::SignIn);
    assert!(page.get_connection_is_plain());
    photograph(&ui, "plain-tablet");

    click_on(&ui, "Back");
    assert_eq!(step_of(&ui), Step::Server);
    click_on(&ui, "Back");
    assert_eq!(page.get_search(), ServerSearch::Found);
}

#[test]
#[ignore = "needs a display"]
fn signing_out_and_changing_the_server_come_back_to_onboarding() {
    let ui = AppWindow::new().unwrap();
    crate::next::start(&ui);
    show(&ui, DESKTOP);
    let page = ui.global::<OnboardingPage>();
    let shared = ui.global::<SharedChrome>();
    shared.invoke_play_pause();
    shared.invoke_account();
    settle();

    click_on(&ui, &ui.global::<AccountPage>().get_sign_out_label());
    assert_eq!(step_of(&ui), Step::SignIn);
    assert_eq!(page.get_address(), SERVER);
    assert_eq!(ui.global::<Chrome>().get_playing_track().title, "");

    press(&ui, Key::Escape);
    assert_eq!(step_of(&ui), Step::Server);
    assert_eq!(page.get_search(), ServerSearch::Found);
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    choose_password(&ui);
    type_text(&ui, "sample");
    press(&ui, Key::Tab);
    type_text(&ui, "sample-password");
    press(&ui, Key::Return);
    // ListenBrainz stayed connected, so it is not asked for again.
    assert_in_the_library_with_nothing_behind(&ui);

    shared.invoke_account();
    settle();
    click_on(&ui, "Change server");
    assert_eq!(step_of(&ui), Step::Server);
    assert_eq!(page.get_address(), "");
    assert_eq!(page.get_username(), "");
}
