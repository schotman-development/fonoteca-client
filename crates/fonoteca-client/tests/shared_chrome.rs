//! Clicks every screen's chrome and listens at `SharedChrome`, so a page base or screen that swallows
//! a click, or keeps what is typed to itself, fails here. One screen for each page base, and the two
//! screens that sit in the frame or draw a player bar on their own.
//!
//! A test of its own: compiled into the library's tests these screens run the compiler out of memory.
#![cfg(feature = "next")]

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use i_slint_backend_testing::init_no_event_loop;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

mod screens {
    slint::slint! {
        import { AlbumsScreen } from "../ui/design/screens/albums.slint";
        import { DownloadsScreen } from "../ui/design/screens/downloads-dialogs-toast/downloads.slint";
        import { ArtistsScreen } from "../ui/design/screens/artists/artists.slint";
        import { AlbumScreen } from "../ui/design/screens/album-detail/album.slint";
        import { PlaylistScreen } from "../ui/design/screens/playlists/playlist.slint";
        import { TracksScreen } from "../ui/design/screens/tracks.slint";
        import { HistoryScreen } from "../ui/design/screens/smart-history/history.slint";
        import { TagScreen } from "../ui/design/screens/genres-tags-folders/tag.slint";
        import { LibraryScreen as LibrarySettingsScreen } from "../ui/design/screens/settings-account/library.slint";
        import { NowPlayingScreen } from "../ui/design/screens/playback/now-playing.slint";
        import { RadioScreen, RadioGenreScreen } from "../ui/design/screens/radio.slint";
        import { QueueScreen } from "../ui/design/screens/playback.slint";
        import { Form } from "../ui/design/overlays.slint";
        export { SharedChrome, CommandEntry, CommandGroup } from "../ui/design/frame.slint";

        export component ScreenHost inherits Window {
            in property <int> shown;
            in property <bool> phone;
            property <Form> form: root.phone ? Form.phone : Form.desktop;
            property <[string]> playlists: ["Evening"];

            if root.shown == 0: AlbumsScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 1: DownloadsScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 2: ArtistsScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 3: AlbumScreen { form: root.form; playlists: root.playlists; }
            if root.shown == 4: PlaylistScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 5: TracksScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 6: HistoryScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 7: TagScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 8: LibrarySettingsScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 9: RadioScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 10: RadioGenreScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 11: QueueScreen { form: root.form; playlists: root.playlists; can-go-back: true; can-go-forward: true; }
            if root.shown == 12: NowPlayingScreen { form: root.form; playlists: root.playlists; }
        }
    }
}

use screens::{CommandEntry, CommandGroup, ScreenHost, SharedChrome};

const FRAMED_SCREENS: [&str; 11] = [
    "Albums",
    "Downloads",
    "Artists",
    "Album",
    "Playlist",
    "Tracks",
    "History",
    "Tag",
    "Library settings",
    "Radio",
    "Radio genre",
];
/// Lies its panel over a desktop's page, so only the page's navigation is clickable everywhere.
const QUEUE: i32 = FRAMED_SCREENS.len() as i32;
/// Draws its own player bar on a desktop, and no frame.
const NOW_PLAYING: i32 = QUEUE + 1;

const DESKTOP: (f32, f32) = (1440.0, 900.0);
const PHONE: (f32, f32) = (412.0, 900.0);
const TOP_BAR_HEIGHT: f32 = 52.0;
/// Smaller than the smallest thing that takes a click.
const CLICK_EVERY: usize = 12;
const PLAYER_BAR_HEIGHT: f32 = 80.0;
/// From the top of the player bar up to the middle of the volume panel.
const ABOVE_THE_BAR: f32 = 36.0;
/// From the right edge leftwards to the mute button of the volume panel.
const MUTE_FROM_RIGHT: f32 = 280.0;
/// The right end of the bar, where the button opening that panel stands.
const VOLUME_REACH: usize = 336;

const PLAYER_BAR: [&str; 11] = [
    "play-pause",
    "previous",
    "next",
    "shuffle",
    "repeat",
    "queue",
    "output",
    "volume",
    "signal-path",
    "more",
    "seeked",
];
const TRAIL: [&str; 2] = ["root", "crumb"];
const SIDEBAR: [&str; 3] = ["page", "playlist", "playlists-more"];
const DESKTOP_NAVIGATION: [&str; 4] = ["back", "forward", "settings", "account"];
const PHONE_NAVIGATION: [&str; 5] = ["tab", "back", "forward", "search", "account"];
const MINI_PLAYER: [&str; 3] = ["player-opened", "play-pause", "next"];

type Heard = Rc<RefCell<BTreeSet<&'static str>>>;

fn listen(shared: &SharedChrome) -> Heard {
    let heard = Heard::default();
    let note = |name: &'static str| {
        let heard = heard.clone();
        move || {
            heard.borrow_mut().insert(name);
        }
    };
    shared.on_play_pause(note("play-pause"));
    shared.on_previous(note("previous"));
    shared.on_next(note("next"));
    shared.on_player_opened(note("player-opened"));
    shared.on_shuffle_toggled(note("shuffle"));
    shared.on_repeat_cycled(note("repeat"));
    shared.on_queue_clicked(note("queue"));
    shared.on_output_clicked(note("output"));
    shared.on_volume_clicked(note("volume"));
    shared.on_signal_path_clicked(note("signal-path"));
    shared.on_more_clicked(note("more"));
    shared.on_root_clicked(note("root"));
    shared.on_query_cleared(note("query-cleared"));
    let triggered = note("command");
    shared.on_command_triggered(move |_, _| triggered());
    let seeked = note("seeked");
    shared.on_seeked(move |_| seeked());
    shared.on_back(note("back"));
    shared.on_forward(note("forward"));
    shared.on_settings(note("settings"));
    shared.on_account(note("account"));
    shared.on_search(note("search"));
    shared.on_playlists_more(note("playlists-more"));
    let page = note("page");
    shared.on_page_selected(move |_| page());
    let tab = note("tab");
    shared.on_tab_selected(move |_| tab());
    let playlist = note("playlist");
    shared.on_playlist_selected(move |_| playlist());
    let crumb = note("crumb");
    shared.on_crumb_clicked(move |_| crumb());
    heard
}

fn click(host: &ScreenHost, x: usize, y: f32) {
    let position = LogicalPosition::new(x as f32, y);
    let button = PointerEventButton::Left;
    let window = host.window();
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn click_all_over(host: &ScreenHost, (width, height): (f32, f32)) {
    for y in (0..height as usize).step_by(CLICK_EVERY) {
        for x in (0..width as usize).step_by(CLICK_EVERY) {
            click(host, x, y as f32);
        }
    }
}

/// The bar's volume button only opens a panel, and the mute in it is what reaches `SharedChrome`:
/// each click on the right end of the bar is followed by one where the mute lies, and then by one far
/// away, which closes the panel before the next.
fn click_the_volume_panel(host: &ScreenHost, (width, height): (f32, f32)) {
    let bar_top = height - PLAYER_BAR_HEIGHT;
    let mute_x = (width - MUTE_FROM_RIGHT) as usize;
    for y in (bar_top as usize..height as usize).step_by(CLICK_EVERY) {
        for x in (width as usize - VOLUME_REACH..width as usize).step_by(CLICK_EVERY) {
            click(host, x, y as f32);
            click(host, mute_x, bar_top - ABOVE_THE_BAR);
            click(host, 0, 0.0);
        }
    }
}

fn show(shown: i32, size: (f32, f32)) -> (ScreenHost, Heard) {
    let host = ScreenHost::new().unwrap();
    host.window().set_size(LogicalSize::new(size.0, size.1));
    host.set_shown(shown);
    host.set_phone(size == PHONE);
    let shared = host.global::<SharedChrome>();
    shared.set_crumbs(ModelRc::new(VecModel::from(vec![
        "Parent".into(),
        "Page".into(),
    ])));
    let heard = listen(&shared);
    host.show().unwrap();
    (host, heard)
}

fn missing(heard: &Heard, expected: &[&'static str]) -> Vec<&'static str> {
    let heard = heard.borrow();
    expected
        .iter()
        .copied()
        .filter(|name| !heard.contains(name))
        .collect()
}

#[test]
fn every_chrome_click_reaches_shared_chrome() {
    init_no_event_loop();
    let mut lost = Vec::new();
    for (shown, name) in (0..).zip(FRAMED_SCREENS) {
        let (host, heard) = show(shown, DESKTOP);
        click_all_over(&host, DESKTOP);
        click_the_volume_panel(&host, DESKTOP);
        let mut silent = missing(&heard, &[&PLAYER_BAR[..], &TRAIL[..]].concat());
        // Its trail is drawn with one step, which it marks as the page shown.
        silent.retain(|&click| !(name == "Radio genre" && click == "crumb"));
        if !silent.is_empty() {
            lost.push(format!("{name}, desktop: {silent:?}"));
        }
        let (host, heard) = show(shown, PHONE);
        click_all_over(&host, PHONE);
        let silent = missing(&heard, &MINI_PLAYER);
        if !silent.is_empty() {
            lost.push(format!("{name}, phone: {silent:?}"));
        }
    }
    let (host, heard) = show(NOW_PLAYING, DESKTOP);
    click_all_over(&host, DESKTOP);
    click_the_volume_panel(&host, DESKTOP);
    let silent = missing(&heard, &PLAYER_BAR);
    if !silent.is_empty() {
        lost.push(format!("Now playing, desktop: {silent:?}"));
    }
    assert!(lost.is_empty(), "clicks that reach nothing: {lost:#?}");
}

/// A screen's number and name, the window it is shown in and the clicks it must pass on.
type Shown<'a> = (i32, &'static str, (f32, f32), &'a [&'static str]);

#[test]
fn every_navigation_click_reaches_shared_chrome() {
    init_no_event_loop();
    let desktop = [&SIDEBAR[..], &DESKTOP_NAVIGATION[..]].concat();
    let mut screens: Vec<Shown> = Vec::new();
    for (shown, name) in (0..).zip(FRAMED_SCREENS) {
        screens.push((shown, name, DESKTOP, &desktop));
        screens.push((shown, name, PHONE, &PHONE_NAVIGATION));
    }
    screens.push((QUEUE, "Queue", DESKTOP, &SIDEBAR));
    screens.push((NOW_PLAYING, "Now playing", DESKTOP, &SIDEBAR));
    let mut lost = Vec::new();
    for (shown, name, size, expected) in screens {
        let (host, heard) = show(shown, size);
        click_all_over(&host, size);
        let mut silent = missing(&heard, expected);
        // The design never lights this one's forward button.
        silent.retain(|&click| !(name == "Album" && click == "forward"));
        if !silent.is_empty() {
            lost.push(format!("{name}, {} wide: {silent:?}", size.0));
        }
    }
    assert!(lost.is_empty(), "clicks that reach nothing: {lost:#?}");
}

#[test]
fn every_search_box_click_reaches_shared_chrome() {
    init_no_event_loop();
    let mut lost = Vec::new();
    for (shown, name) in (0..).zip(FRAMED_SCREENS) {
        let (host, heard) = show(shown, DESKTOP);
        let shared = host.global::<SharedChrome>();
        let entry = CommandEntry {
            label: "Play".into(),
            icon: "play".into(),
        };
        shared.set_commands(ModelRc::new(VecModel::from(vec![CommandGroup {
            heading: "Commands".into(),
            entries: ModelRc::new(VecModel::from(vec![entry])),
        }])));
        shared.set_commands_open(true);
        shared.set_query("pl".into());
        click_all_over(&host, DESKTOP);
        let silent = missing(&heard, &["query-cleared", "command"]);
        if !silent.is_empty() {
            lost.push(format!("{name}: {silent:?}"));
        }
    }
    assert!(lost.is_empty(), "clicks that reach nothing: {lost:#?}");
}

#[test]
fn typing_in_every_top_bar_reaches_shared_chrome() {
    init_no_event_loop();
    let mut lost = Vec::new();
    for (shown, name) in (0..).zip(FRAMED_SCREENS) {
        let (host, _) = show(shown, DESKTOP);
        click_all_over(&host, (DESKTOP.0, TOP_BAR_HEIGHT));
        host.window()
            .dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
        if host.global::<SharedChrome>().get_query() != "a" {
            lost.push(name);
        }
    }
    assert!(lost.is_empty(), "typing reaches nothing on: {lost:?}");
}
