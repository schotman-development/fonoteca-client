//! Opens every route, and every layer a route can open, at every width the layout has to fit and
//! measures what is drawn, as it opens and again with a long text in every box: no text or control
//! leaves the window sideways, none covers another, no field is squeezed away, no name is cut to a
//! few letters and no dialog sits against the window's top. Long names are also submitted and
//! measured where they then show, letters are typed into every box one by one, and every layer is
//! opened in a low window, which it must not leave. In a window of a usual height every page shows
//! its header and can be scrolled to its end, every row's and tile's menu opens inside the window,
//! and a fixed title stays whole.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::language::ColorScheme;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, Timer};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::sample::{Sample, SamplePlayer};
use crate::next::ui::{
    AccountPage, AlbumPage, AlbumsPage, AppWindow, Chrome, FilterEditor, PlaylistPage,
    PlaylistsPage, RadioPage, Route, SearchPage, SettingsPage, SharedChrome, SoundPage, Step,
    TagsPage, TracksPage,
};

const WIDTHS: [u32; 9] = [412, 700, 800, 820, 860, 900, 1000, 1100, 1280];
/// Tall enough to show a whole page: what a scrolled view has below the window is not among its
/// elements, so it would go unmeasured.
const HEIGHT: u32 = 3000;
/// Rounding of the layout, which is neither an overlap nor a way out of the window.
const SLACK: f32 = 1.0;
/// A box to type in that is narrower than this shows nothing of what is typed.
const NARROWEST_FIELD: f32 = 120.0;
/// Longer than any box is wide, as a stream's address or a playlist's name can be.
const LONG_TEXT: &str = "https://radio.example.org/a-station-with-a-very-long-name/stream.mp3";
/// Names a person or a server may give: one that can wrap and one that cannot.
const LONG_NAMES: [&str; 2] = [
    "A very long name with many words in it that goes on and on past the edge of any window there is",
    "Anunbrokennamethatgoesonandonwithoutasinglespaceinitanywhereuntilitiswiderthananywindowthereis",
];
const NAME_WIDTHS: [u32; 3] = [412, 700, 1280];
const TYPING_WIDTHS: [u32; 2] = [412, 1280];
const LOW_HEIGHT: u32 = 640;
/// What a phone's cutout, status bar and gesture bar might take on every side.
const SAFE_INSET: f32 = 40.0;
const SHORT_HEIGHT: u32 = 560;
const USUAL_HEIGHT: u32 = 900;
const MENU_WIDTHS: [u32; 1] = [1280];
/// The components that open a menu of their own when their button is pressed.
const MENU_OPENERS: [&str; 6] = [
    "TableRow",
    "TrackRow",
    "FolderRow",
    "WorkRow",
    "QueueRow",
    "MediaTile",
];
/// Routes that have rows or tiles with a menu, so that a test which finds none has lost them.
const ROUTES_WITH_MENUS: [Route; 3] = [Route::Tracks, Route::Playlist, Route::Tags];
/// The wheel's step is far longer than any page.
const WHEELS_TO_THE_END: usize = 3;
const WHEEL_HEIGHTS: [f32; 3] = [0.3, 0.5, 0.7];
const WHEEL_TO_THE_END: f32 = -100_000.0;
/// A letter of a page title is wider than this, so a title in less room than its letters add up to
/// has been cut.
const NARROWEST_TITLE_LETTER: f32 = 9.0;
const LETTERS: [&str; 3] = ["q", "z", "j"];
/// The Year field of the album filters, which offers more values than a low window has room for.
const YEAR_FIELD: &str = "Release year";
/// A text of at least so many letters in a box no wider than this is cut to an ellipsis or to a few
/// letters before one.
const CUT_SHORT: [(usize, f32); 3] = [(3, 14.0), (6, 40.0), (8, 48.0)];

/// Every route with what it is about.
fn places() -> Vec<Place> {
    let about = Place::about;
    vec![
        Place::of(Route::Home),
        Place::of(Route::Browse),
        Place::of(Route::Library),
        Place::of(Route::Search),
        Place::of(Route::Albums),
        about(Route::Album, "sample-0"),
        about(Route::ClassicalAlbum, "sample-30"),
        about(Route::Booklet, "sample-0"),
        Place::of(Route::Artists),
        about(Route::Artist, "sample-artist-ines-valcourt"),
        Place::of(Route::Composers),
        about(Route::Composer, "sample-artist-ludwig-van-beethoven"),
        Place::of(Route::Compositions),
        about(Route::Composition, "sample-composition-0"),
        Place::of(Route::Genres),
        about(Route::Genre, "Jazz"),
        Place::of(Route::Tags),
        about(Route::Tag, "sample-tag-0"),
        Place::of(Route::Folders),
        about(Route::Folders, "sample-0"),
        Place::of(Route::Tracks),
        Place::of(Route::Playlists),
        about(Route::Playlist, "sample-playlist-0"),
        about(Route::CreatedForYou, "Weekly Jams"),
        Place::of(Route::SmartPlaylist),
        about(Route::SmartPlaylist, "sample-playlist-3"),
        Place::of(Route::History),
        Place::of(Route::Radio),
        about(Route::RadioGenre, "jazz"),
        Place::of(Route::Downloads),
        Place::of(Route::Settings),
        Place::of(Route::SettingLibrary),
        Place::of(Route::SettingListenbrainz),
        Place::of(Route::SettingAppearance),
        Place::of(Route::SettingPlayback),
        Place::of(Route::SettingDownloads),
        Place::of(Route::SettingSound),
        Place::of(Route::SettingHeadphones),
        Place::of(Route::SettingLyrics),
        Place::of(Route::Account),
        Place::of(Route::NowPlaying),
        Place::of(Route::Queue),
        Place::of(Route::Lyrics),
        Place::of(Route::OutputDevices),
        Place::of(Route::SignalPath),
    ]
}

/// A layer a route opens over itself, and how to open it.
struct Layer {
    route: Route,
    name: &'static str,
    open: fn(&AppWindow),
}

/// Opens the filters of Albums and adds a rule on the field titled `title`.
fn add_filter_rule_on(ui: &AppWindow, title: &str) {
    ui.global::<AlbumsPage>().invoke_filters_clicked();
    let editor = ui.global::<FilterEditor>();
    editor.invoke_rule_added();
    let choices = editor.get_field_choices();
    let at = choices
        .iter()
        .position(|choice| choice.label == title)
        .unwrap_or_else(|| panic!("no field called {title}"));
    editor.invoke_field_picked(at as i32);
}

fn add_filter_rule(ui: &AppWindow) {
    add_filter_rule_on(ui, "Genres");
}

fn layers() -> Vec<Layer> {
    let layer = |route, name, open| Layer { route, name, open };
    vec![
        layer(Route::Albums, "filters", add_filter_rule),
        layer(Route::Albums, "rule values", |ui| {
            add_filter_rule(ui);
            ui.global::<FilterEditor>().invoke_rule_value_clicked(0);
        }),
        layer(Route::Albums, "rule fields", |ui| {
            add_filter_rule(ui);
            ui.global::<FilterEditor>().invoke_rule_field_clicked(0);
        }),
        layer(Route::Albums, "rule years", |ui| {
            add_filter_rule_on(ui, YEAR_FIELD);
            ui.global::<FilterEditor>().invoke_rule_value_clicked(0);
        }),
        layer(Route::Tracks, "columns", |ui| {
            ui.global::<TracksPage>().invoke_columns_clicked();
        }),
        layer(Route::Radio, "languages", |ui| {
            ui.global::<RadioPage>().invoke_languages_clicked();
        }),
        layer(Route::SettingSound, "preset menu", |ui| {
            ui.global::<SoundPage>().invoke_preset_menu_clicked();
        }),
        layer(Route::Playlists, "new playlist", |ui| {
            ui.global::<PlaylistsPage>().invoke_more_clicked();
            settle();
            click_on(ui, "New playlist");
        }),
        layer(Route::Playlist, "rename", |ui| {
            ui.global::<PlaylistPage>().invoke_more_clicked();
            settle();
            click_on(ui, "Rename");
        }),
        layer(Route::Tags, "new tag", |ui| {
            ui.global::<TagsPage>().invoke_new_tag_clicked();
        }),
        layer(Route::Radio, "add station", |ui| {
            ui.global::<RadioPage>().invoke_add_station_clicked();
        }),
        layer(Route::Account, "password", |ui| {
            ui.global::<AccountPage>().invoke_change_password_clicked();
        }),
        layer(Route::SettingDownloads, "size limit", |ui| {
            ui.global::<SettingsPage>().invoke_size_limit_clicked();
        }),
        layer(Route::SettingDownloads, "remove all", |ui| {
            ui.global::<SettingsPage>().invoke_remove_all_clicked();
        }),
        layer(Route::SettingSound, "paste AutoEq", |ui| {
            ui.global::<SoundPage>().invoke_paste_autoeq_clicked();
        }),
    ]
}

/// One screen to measure: a route, perhaps with a layer open over it.
struct Screen {
    place: Place,
    layer: Option<Layer>,
}

fn screens() -> Vec<Screen> {
    let routes = places()
        .into_iter()
        .map(|place| Screen { place, layer: None });
    let layers = layers().into_iter().map(|layer| {
        let place = places()
            .into_iter()
            .find(|place| place.route == layer.route)
            .expect("every layer is of a route that is swept");
        Screen {
            place,
            layer: Some(layer),
        }
    });
    routes.chain(layers).collect()
}

fn click_on(ui: &AppWindow, label: &str) {
    let element = ElementHandle::find_by_accessible_label(ui, label)
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label}"));
    click_at(ui, Area::of(&element).centre());
}

fn click_at(ui: &AppWindow, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn settle() {
    Timer::single_shot(Duration::from_millis(200), || {
        slint::quit_event_loop().expect("the event loop is running");
    });
    slint::run_event_loop_until_quit().expect("the event loop runs");
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Control,
}

#[derive(Clone, Copy)]
struct Area {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Area {
    fn of(element: &ElementHandle) -> Self {
        let (at, size) = (element.absolute_position(), element.size());
        Self {
            left: at.x,
            top: at.y,
            right: at.x + size.width,
            bottom: at.y + size.height,
        }
    }

    fn centre(self) -> LogicalPosition {
        LogicalPosition::new(
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    fn is_empty(self) -> bool {
        self.right - self.left <= SLACK || self.bottom - self.top <= SLACK
    }

    fn common(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn contains(self, other: Self) -> bool {
        self.left <= other.left + SLACK
            && self.top <= other.top + SLACK
            && self.right >= other.right - SLACK
            && self.bottom >= other.bottom - SLACK
    }
}

struct Piece {
    kind: Kind,
    /// The element it was, to tell it from the others.
    key: String,
    name: String,
    area: Area,
}

/// Tells one element from another, which a handle can't do itself.
fn key(element: &ElementHandle) -> String {
    let (at, size) = (element.absolute_position(), element.size());
    format!(
        "{:?} {:?} {:?} {:?} {at:?} {size:?}",
        element.id(),
        element.type_name(),
        element.accessible_label(),
        element.accessible_role(),
    )
}

/// What a scrolled view cuts away of the elements inside it. Sideways only for the shelves, which
/// are meant to be scrolled that way, and for a box whose typed line scrolls inside it.
fn clips(ui: &AppWindow) -> HashMap<String, Area> {
    let mut clips = HashMap::new();
    let mut cut = |view: &ElementHandle, clip: Area| {
        for inside in view.query_descendants().find_all() {
            let kept = clips.entry(key(&inside)).or_insert(clip);
            *kept = kept.common(clip);
        }
    };
    for view in ElementHandle::find_by_element_type_name(ui, "Flickable") {
        let mut clip = Area::of(&view);
        if !view.id().is_some_and(|id| id.ends_with("strip")) {
            (clip.left, clip.right) = (f32::MIN, f32::MAX);
        }
        cut(&view, clip);
    }
    // A shelf cuts its tiles off at its own sides and ends.
    for shelf in ElementHandle::find_by_element_type_name(ui, "ShelfScroll") {
        cut(&shelf, Area::of(&shelf));
    }
    for line in ElementHandle::find_by_element_type_name(ui, "FieldInput") {
        cut(&line, Area::of(&line));
    }
    clips
}

/// A layer drawn over the page, and what is in it.
struct Cover {
    area: Area,
    inside: HashSet<String>,
}

/// The sheets, floating panels and the queue's panel, which hide what is behind them by design.
fn covers(ui: &AppWindow) -> Vec<Cover> {
    ElementHandle::find_by_element_type_name(ui, "Sheet")
        .chain(all_of(ui, "Panel"))
        .chain(ElementHandle::find_by_element_id(
            ui,
            "QueueScreen::queue-panel",
        ))
        .map(|layer| Cover {
            area: Area::of(&layer),
            inside: layer
                .query_descendants()
                .find_all()
                .iter()
                .map(key)
                .collect(),
        })
        .collect()
}

/// The texts and the areas to press or type in, as far as they are drawn.
fn pieces(ui: &AppWindow) -> Vec<Piece> {
    let clips = clips(ui);
    let covers = covers(ui);
    let mut pieces = Vec::new();
    for (type_name, kind) in [
        ("Text", Kind::Text),
        ("TextInput", Kind::Control),
        ("TouchArea", Kind::Control),
    ] {
        for element in ElementHandle::find_by_element_type_name(ui, type_name) {
            let label = element.accessible_label().unwrap_or_default();
            // The strips along a page's sides that a swipe back or forward starts from lie over
            // what the page shows, by design.
            let is_swipe_edge = element
                .id()
                .is_some_and(|id| id.ends_with("::back-edge") || id.ends_with("::forward-edge"));
            if is_swipe_edge
                || element.computed_opacity() == 0.0
                || (kind == Kind::Text && label.is_empty())
            {
                continue;
            }
            let drawn = Area::of(&element);
            let area = clips
                .get(&key(&element))
                .map_or(drawn, |&clip| drawn.common(clip));
            let key = key(&element);
            let is_covered = covers
                .iter()
                .any(|cover| !cover.inside.contains(&key) && !area.common(cover.area).is_empty());
            if area.is_empty() || is_covered {
                continue;
            }
            let id = element.id().unwrap_or_default();
            pieces.push(Piece {
                kind,
                key,
                name: format!("{type_name} {id} '{label}'"),
                area,
            });
        }
    }
    pieces
}

fn describe(piece: &Piece) -> String {
    let Area {
        left,
        top,
        right,
        bottom,
    } = piece.area;
    format!("{} [{left:.0},{top:.0} {right:.0},{bottom:.0}]", piece.name)
}

/// What is wrong with the screen shown, one line per fault.
fn faults(ui: &AppWindow, width: f32) -> Vec<String> {
    let pieces = pieces(ui);
    assert!(!pieces.is_empty(), "nothing is drawn");
    let mut faults = Vec::new();
    for (at, piece) in pieces.iter().enumerate() {
        if piece.area.left < -SLACK || piece.area.right > width + SLACK {
            faults.push(format!("outside: {}", describe(piece)));
        }
        for other in &pieces[at + 1..] {
            let common = piece.area.common(other.area);
            if common.is_empty() {
                continue;
            }
            let is_part_of_the_other = (piece.kind, other.kind) != (Kind::Text, Kind::Text)
                && (piece.area.contains(other.area) || other.area.contains(piece.area));
            if !is_part_of_the_other {
                faults.push(format!(
                    "overlap: {} / {}",
                    describe(piece),
                    describe(other)
                ));
            }
        }
    }
    // Every text, also the ones that are no piece of the screen because something covers them.
    for text in ElementHandle::find_by_element_type_name(ui, "Text") {
        let label = text.accessible_label().unwrap_or_default();
        let (letters, width) = (label.chars().count(), text.size().width);
        let is_cut_short = CUT_SHORT
            .iter()
            .any(|&(fewest, narrowest)| letters >= fewest && width < narrowest);
        if is_cut_short && text.computed_opacity() != 0.0 {
            faults.push(format!("cut short: '{label}' in {width:.0}"));
        }
    }
    for type_name in ["FilterField", "TextField"] {
        for field in ElementHandle::find_by_element_type_name(ui, type_name) {
            let area = Area::of(&field);
            if area.right > width + SLACK {
                faults.push(format!("outside: {type_name} to {}", area.right));
            }
            // A number box is narrow on purpose.
            if type_name == "FilterField" && field.size().width < NARROWEST_FIELD {
                faults.push(format!("squeezed: {type_name} {}", field.size().width));
            }
        }
    }
    for toast in ElementHandle::find_by_element_type_name(ui, "Toast") {
        let area = Area::of(&toast);
        if area.left < -SLACK || area.right > width + SLACK {
            faults.push(format!("outside: Toast {} to {}", area.left, area.right));
        }
    }
    for dialog in ElementHandle::find_by_element_type_name(ui, "DialogLayer") {
        for panel in dialog
            .query_descendants()
            .match_inherits("Panel")
            .find_all()
        {
            if panel.absolute_position().y <= SLACK {
                faults.push("dialog against the top of the window".into());
            }
        }
    }
    faults
}

fn all_of(ui: &AppWindow, base: &str) -> Vec<ElementHandle> {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_inherits(base)
        .find_all()
}

/// Opens the layer and makes sure that something did open, so a layer that is no longer wired does
/// not pass for one that fits.
fn open_layer(ui: &AppWindow, layer: &Layer) {
    let closed = all_of(ui, "Panel").len();
    (layer.open)(ui);
    // A sheet rises for 200 ms before it rests where it is measured.
    settle();
    settle();
    assert!(
        all_of(ui, "Panel").len() > closed,
        "{:?} {} opens nothing",
        layer.route,
        layer.name
    );
}

/// A new window of that size with a song playing, so the player's screens and the bars show one.
fn window(width: u32, height: u32) -> (AppWindow, Ctx) {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default(), SamplePlayer::new());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    ui.window().set_size(PhysicalSize::new(width, height));
    open(&ui, &ctx, &Place::about(Route::Album, "sample-0"));
    ui.global::<AlbumPage>().invoke_play_clicked();
    (ui, ctx)
}

fn type_in_every_box(ui: &AppWindow) {
    for input in ElementHandle::find_by_element_type_name(ui, "TextInput") {
        input.set_accessible_value(LONG_TEXT);
    }
    settle();
}

/// A new window showing the screen, with nothing hovered.
fn shown(screen: &Screen, width: u32, height: u32) -> (AppWindow, Ctx) {
    let (ui, ctx) = window(width, height);
    open(&ui, &ctx, &screen.place);
    if let Some(layer) = &screen.layer {
        open_layer(&ui, layer);
    }
    // The X server's pointer, or the click that opened the layer, may rest on a row and give it
    // the buttons only a hovered one has.
    ui.window().dispatch_event(WindowEvent::PointerExited);
    assert_eq!(ui.window().size().width, width);
    (ui, ctx)
}

fn title_of(screen: &Screen) -> String {
    format!(
        "{:?} {} {}",
        screen.place.route,
        screen.place.subject.as_deref().unwrap_or_default(),
        screen.layer.as_ref().map_or("", |layer| layer.name),
    )
}

fn assert_none(found: BTreeSet<String>) {
    let found: Vec<_> = found.into_iter().collect();
    assert!(
        found.is_empty(),
        "{} faults:\n{}",
        found.len(),
        found.join("\n")
    );
}

fn open(ui: &AppWindow, ctx: &Ctx, place: &Place) {
    ctx.nav.open(ctx, place.clone());
    if place.route == Route::Search {
        ui.global::<SharedChrome>().set_query("an".into());
        ui.global::<SearchPage>().invoke_query_edited("an".into());
    }
    settle();
}

#[test]
#[ignore = "needs a display"]
fn every_screen_fits_every_width() {
    let mut found = BTreeSet::new();
    // The buttons a screen has at the widest desktop width: a narrower one that has fewer has
    // pushed some off the window, where they are no longer among its elements.
    let mut buttons = HashMap::new();
    for width in WIDTHS.into_iter().rev() {
        for (index, screen_to_open) in screens().iter().enumerate() {
            let (ui, _ctx) = shown(screen_to_open, width, HEIGHT);
            let complaint = ui.global::<Chrome>().get_toast_message();
            let route = screen_to_open.place.route;
            assert_eq!(complaint, "", "{route:?} shows nothing real");
            let screen = format!("{} at {width}", title_of(screen_to_open));
            for fault in faults(&ui, width as f32) {
                found.insert(format!("{screen}: {fault}"));
            }
            let count = all_of(&ui, "Button").len();
            let widest = *buttons.entry(index).or_insert(count);
            if width >= 700 && count < widest {
                found.insert(format!("{screen}: {count} buttons of {widest}"));
            }
            type_in_every_box(&ui);
            for fault in faults(&ui, width as f32) {
                found.insert(format!("{screen} typed in: {fault}"));
            }
            ui.hide().unwrap();
        }
    }
    assert_none(found);
}

/// A phone's cutout and bars take room, and nothing may be drawn in it: above and below on a phone
/// held upright, at the sides on one held across.
#[test]
#[ignore = "needs a display"]
fn no_screen_is_drawn_under_a_phones_cutout_or_bars() {
    // (width, height, room above and below, room at the sides)
    const WINDOWS: [(u32, u32, f32, f32); 2] = [
        (412, USUAL_HEIGHT, SAFE_INSET, 0.0),
        (1000, USUAL_HEIGHT, 0.0, SAFE_INSET),
    ];
    let mut found = BTreeSet::new();
    for (width, height, vertical, horizontal) in WINDOWS {
        for screen_to_open in screens() {
            let (ui, ctx) = window(width, height);
            ui.set_extra_inset_vertical(vertical);
            ui.set_extra_inset_horizontal(horizontal);
            open(&ui, &ctx, &screen_to_open.place);
            // A screen with a sheet open rises for 200 ms before it rests.
            settle();
            if let Some(layer) = &screen_to_open.layer {
                open_layer(&ui, layer);
            }
            for piece in pieces(&ui) {
                let Area {
                    left,
                    top,
                    right,
                    bottom,
                } = piece.area;
                if left < horizontal - SLACK
                    || top < vertical - SLACK
                    || right > width as f32 - horizontal + SLACK
                    || bottom > height as f32 - vertical + SLACK
                {
                    found.insert(format!(
                        "{} at {width} in the unsafe area: {}",
                        title_of(&screen_to_open),
                        describe(&piece)
                    ));
                }
            }
            ui.hide().unwrap();
        }
    }
    assert_none(found);
}

/// Submits `name` wherever a person gives one: a new playlist, a renamed one, a tag and a station.
/// Returns the faults of the toast that says what was done.
fn submit_name(ui: &AppWindow, ctx: &Ctx, name: &str, width: f32) -> Vec<String> {
    open(ui, ctx, &Place::of(Route::Playlists));
    ui.global::<PlaylistsPage>().invoke_more_clicked();
    settle();
    click_on(ui, "New playlist");
    settle();
    ui.global::<PlaylistsPage>().set_dialog_name(name.into());
    ui.global::<PlaylistsPage>().invoke_dialog_confirmed();
    settle();

    open(ui, ctx, &Place::about(Route::Playlist, "sample-playlist-0"));
    ui.global::<PlaylistPage>().invoke_more_clicked();
    settle();
    click_on(ui, "Rename");
    settle();
    ui.global::<PlaylistPage>().set_dialog_name(name.into());
    ui.global::<PlaylistPage>().invoke_dialog_confirmed();
    settle();

    open(ui, ctx, &Place::of(Route::Tags));
    ui.global::<TagsPage>().invoke_new_tag_clicked();
    ui.global::<TagsPage>().set_new_tag_name(name.into());
    ui.global::<TagsPage>().invoke_new_tag_created();
    settle();

    open(ui, ctx, &Place::of(Route::Radio));
    let radio = ui.global::<RadioPage>();
    radio.invoke_add_station_clicked();
    radio.set_new_station_name(name.into());
    radio.set_new_station_address(LONG_TEXT.into());
    radio.invoke_station_created();
    settle();
    let toast: Vec<_> = faults(ui, width)
        .into_iter()
        .filter(|fault| fault.contains("Toast"))
        .collect();
    // It floats over the page, which would count as one thing covering another.
    ui.global::<Chrome>().set_toast_message("".into());
    toast
}

/// The screens that show a submitted name: its lists, its own page and, once the station is
/// played, the player's screens.
fn named_places() -> Vec<Place> {
    let about = Place::about;
    vec![
        Place::of(Route::Home),
        Place::of(Route::Playlists),
        about(Route::Playlist, "sample-playlist-0"),
        Place::of(Route::Tags),
        about(Route::Tag, "sample-tag-24"),
        Place::of(Route::Radio),
        Place::of(Route::NowPlaying),
        Place::of(Route::Queue),
        Place::of(Route::Albums),
    ]
}

#[test]
#[ignore = "needs a display"]
fn submitted_long_names_fit_every_width() {
    let mut found = BTreeSet::new();
    for name in LONG_NAMES {
        for width in NAME_WIDTHS {
            let (ui, ctx) = window(width, HEIGHT);
            for fault in submit_name(&ui, &ctx, name, width as f32) {
                found.insert(format!("toast at {width}: {fault}"));
            }
            for place in named_places() {
                open(&ui, &ctx, &place);
                if place.route == Route::Radio {
                    click_on(&ui, name);
                    settle();
                }
                ui.window().dispatch_event(WindowEvent::PointerExited);
                ui.global::<Chrome>().set_toast_message("".into());
                if matches!(
                    place.route,
                    Route::Playlists | Route::Playlist | Route::Tags | Route::Tag
                ) {
                    let shows = ElementHandle::find_by_element_type_name(&ui, "Text")
                        .any(|text| text.accessible_label().is_some_and(|label| label == name));
                    assert!(shows, "{:?} does not show the name", place.route);
                }
                for fault in faults(&ui, width as f32) {
                    found.insert(format!(
                        "{:?} at {width} named '{name:.12}': {fault}",
                        place.route
                    ));
                }
            }
            ui.hide().unwrap();
        }
    }
    assert_none(found);
}

/// The boxes to type in that can be pressed: those nothing covers, and under a veil only those
/// of the layer over it.
fn boxes(ui: &AppWindow) -> Vec<Area> {
    let veils = all_of(ui, "Scrim");
    let over_veil: HashSet<String> = veils
        .iter()
        .flat_map(|veil| veil.query_descendants().find_all())
        .map(|element| key(&element))
        .collect();
    let veiled: HashSet<String> = ElementHandle::find_by_element_type_name(ui, "TextInput")
        .map(|input| key(&input))
        .filter(|input| !veils.is_empty() && !over_veil.contains(input))
        .collect();
    pieces(ui)
        .into_iter()
        .filter(|piece| piece.kind == Kind::Control && !veiled.contains(&piece.key))
        .filter(|piece| piece.name.starts_with("TextInput "))
        .map(|piece| piece.area)
        .collect()
}

fn type_letter(ui: &AppWindow, letter: &str) {
    let text: slint::SharedString = letter.into();
    ui.window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

/// What the boxes of the screen hold. The one typed in is looked for by what it holds, as what is
/// typed may move it.
fn held(ui: &AppWindow) -> Vec<String> {
    ElementHandle::find_by_element_type_name(ui, "TextInput")
        .filter_map(|input| input.accessible_value())
        .map(String::from)
        .collect()
}

#[test]
#[ignore = "needs a display"]
fn every_box_takes_several_letters() {
    let mut found = BTreeSet::new();
    for width in TYPING_WIDTHS {
        for screen in &screens() {
            let (probe, _ctx) = shown(screen, width, HEIGHT);
            let places: Vec<_> = boxes(&probe).into_iter().map(Area::centre).collect();
            probe.hide().unwrap();
            // A window each, as what is typed in one box may change where the next one is.
            for place in places {
                let (ui, _ctx) = shown(screen, width, HEIGHT);
                click_at(&ui, place);
                settle();
                for letter in LETTERS {
                    type_letter(&ui, letter);
                }
                let held = held(&ui);
                if !held.iter().any(|text| text.contains(&LETTERS.concat())) {
                    found.insert(format!(
                        "{} at {width}: pressed at {},{}, the boxes hold {held:?}",
                        title_of(screen),
                        place.x,
                        place.y
                    ));
                }
                ui.hide().unwrap();
            }
        }
    }
    assert_none(found);
}

#[test]
#[ignore = "needs a display"]
fn every_layer_fits_a_low_window() {
    let mut found = BTreeSet::new();
    for width in TYPING_WIDTHS {
        for screen in screens().iter().filter(|screen| screen.layer.is_some()) {
            let (ui, _ctx) = shown(screen, width, LOW_HEIGHT);
            // A box that is part of a scrolled page may reach below the window.
            let in_pages = clips(&ui);
            for panel in all_of(&ui, "Panel") {
                let area = Area::of(&panel);
                let leaves = area.top < -SLACK || area.bottom > LOW_HEIGHT as f32 + SLACK;
                if leaves && !in_pages.contains_key(&key(&panel)) {
                    found.insert(format!(
                        "{} at {width}: from {} to {}",
                        title_of(screen),
                        area.top,
                        area.bottom
                    ));
                }
            }
            ui.hide().unwrap();
        }
    }
    assert_none(found);
}

/// The rows and tiles that show, each by the part of it in sight, from the top left on. One cut
/// off by half or more is left out.
fn openers_in_sight(ui: &AppWindow, height: u32) -> Vec<Area> {
    let clips = clips(ui);
    let window = Area {
        left: 0.0,
        top: 0.0,
        right: ui.window().size().width as f32,
        bottom: height as f32,
    };
    let mut in_sight: Vec<Area> = MENU_OPENERS
        .iter()
        .flat_map(|name| all_of(ui, name))
        .filter_map(|opener| {
            let drawn = Area::of(&opener);
            let clipped = clips
                .get(&key(&opener))
                .map_or(drawn, |&clip| drawn.common(clip))
                .common(window);
            let is_mostly_shown = !clipped.is_empty()
                && (clipped.bottom - clipped.top) * 2.0 >= drawn.bottom - drawn.top;
            is_mostly_shown.then_some(clipped)
        })
        .collect();
    in_sight.sort_by(|a, b| (a.top, a.left).partial_cmp(&(b.top, b.left)).unwrap());
    in_sight
}

/// Hovers the row or tile and presses the menu button it shows. Whether a menu opened.
fn open_menu_of(ui: &AppWindow, opener: Area) -> bool {
    ui.window().dispatch_event(WindowEvent::PointerMoved {
        position: opener.centre(),
    });
    settle();
    let button = all_of(ui, "Button")
        .into_iter()
        .chain(ElementHandle::find_by_element_id(
            ui,
            "MediaTile::menu-touch",
        ))
        .map(|button| Area::of(&button))
        .filter(|button| !button.is_empty() && opener.contains(*button))
        .max_by(|a, b| a.right.total_cmp(&b.right));
    let Some(button) = button else {
        return false;
    };
    click_at(ui, button.centre());
    settle();
    !all_of(ui, "FloatingMenu").is_empty()
}

fn menus_outside_the_window(ui: &AppWindow, height: u32) -> Vec<String> {
    let width = ui.window().size().width as f32;
    all_of(ui, "FloatingMenu")
        .iter()
        .map(Area::of)
        .filter(|menu| {
            menu.left < -SLACK
                || menu.top < -SLACK
                || menu.right > width + SLACK
                || menu.bottom > height as f32 + SLACK
        })
        .map(|menu| {
            format!(
                "menu leaves the window [{:.0},{:.0} {:.0},{:.0}]",
                menu.left, menu.top, menu.right, menu.bottom
            )
        })
        .collect()
}

#[test]
#[ignore = "needs a display"]
fn every_row_and_tile_menu_opens_inside_a_short_window() {
    let mut found = BTreeSet::new();
    let mut routes_with_a_menu = HashSet::new();
    for width in MENU_WIDTHS {
        for place in places() {
            let screen = Screen { place, layer: None };
            let (probe, _ctx) = shown(&screen, width, SHORT_HEIGHT);
            let count = openers_in_sight(&probe, SHORT_HEIGHT).len();
            probe.hide().unwrap();
            // A window each, as an open menu has to be closed again.
            for index in 0..count {
                let (ui, _ctx) = shown(&screen, width, SHORT_HEIGHT);
                let opener = openers_in_sight(&ui, SHORT_HEIGHT)[index];
                if open_menu_of(&ui, opener) {
                    routes_with_a_menu.insert(format!("{:?}", screen.place.route));
                }
                for fault in menus_outside_the_window(&ui, SHORT_HEIGHT) {
                    found.insert(format!(
                        "{} at {width}, row {index}: {fault}",
                        title_of(&screen)
                    ));
                }
                ui.hide().unwrap();
            }
        }
    }
    for route in ROUTES_WITH_MENUS {
        if !routes_with_a_menu.contains(&format!("{route:?}")) {
            found.insert(format!("{route:?}: no row or tile opened a menu"));
        }
    }
    assert_none(found);
}

/// The labels of the texts that a scrolled view of the page cuts off where `is_cut` says so: of
/// the text and of the part of the page the view shows.
fn cut_texts(ui: &AppWindow, is_cut: fn(Area, Area) -> bool) -> Vec<String> {
    let clips = clips(ui);
    ElementHandle::find_by_element_type_name(ui, "Text")
        .filter(|text| text.computed_opacity() != 0.0)
        .filter_map(|text| {
            let label = text.accessible_label().filter(|label| !label.is_empty())?;
            let drawn = Area::of(&text);
            let view = *clips.get(&key(&text))?;
            (!drawn.is_empty() && is_cut(drawn, view)).then(|| label.to_string())
        })
        .collect()
}

fn wheel_to_the_end(ui: &AppWindow, width: u32) {
    // A list that adds its rows as it is scrolled has a new end after each wheel, and a shelf
    // under the pointer may take the wheel, so it is turned at several heights.
    for _ in 0..WHEELS_TO_THE_END {
        for height in WHEEL_HEIGHTS {
            let position = LogicalPosition::new(width as f32 * 0.6, USUAL_HEIGHT as f32 * height);
            ui.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position,
                delta_x: 0.0,
                delta_y: WHEEL_TO_THE_END,
            });
        }
        settle();
    }
}

/// Every page in a window of a usual height starts with nothing of it above its view, and after
/// the wheel has gone as far as it goes nothing of it is left below.
#[test]
#[ignore = "needs a display"]
fn every_page_shows_its_header_and_scrolls_to_its_end() {
    let mut found = BTreeSet::new();
    for width in [1280, 700, 412] {
        for place in places() {
            let screen = Screen { place, layer: None };
            let (ui, _ctx) = shown(&screen, width, USUAL_HEIGHT);
            let name = format!("{} at {width}", title_of(&screen));
            let above = |text: Area, view: Area| text.top < view.top - SLACK;
            for label in cut_texts(&ui, above) {
                found.insert(format!(
                    "{name}: '{label}' is cut off above the page's view"
                ));
            }
            wheel_to_the_end(&ui, width);
            let below = |text: Area, view: Area| text.bottom > view.bottom + SLACK;
            for label in cut_texts(&ui, below) {
                found.insert(format!("{name}: '{label}' is out of reach at the end"));
            }
            ui.hide().unwrap();
        }
    }
    assert_none(found);
}

/// The title of every page title on the screen that has been cut.
fn cut_titles(ui: &AppWindow) -> Vec<String> {
    all_of(ui, "PageTitle")
        .iter()
        .filter_map(|page_title| {
            let title = page_title
                .query_descendants()
                .match_inherits("Text")
                .find_all()
                .into_iter()
                .next()?;
            let label = title.accessible_label().unwrap_or_default();
            let needs = label.chars().count() as f32 * NARROWEST_TITLE_LETTER;
            (title.size().width < needs)
                .then(|| format!("title '{label}' is cut to {:.0}", title.size().width))
        })
        .collect()
}

#[test]
#[ignore = "needs a display"]
fn fixed_titles_stay_whole_beside_a_long_detail() {
    let mut found = BTreeSet::new();
    let mut titles_seen = 0;
    for width in NAME_WIDTHS {
        let (ui, ctx) = window(width, USUAL_HEIGHT);
        for place in places() {
            open(&ui, &ctx, &place);
            titles_seen += all_of(&ui, "PageTitle").len();
            for fault in cut_titles(&ui) {
                found.insert(format!("{:?} at {width}: {fault}", place.route));
            }
        }
        open(&ui, &ctx, &Place::of(Route::Search));
        ui.global::<SharedChrome>().set_query(LONG_TEXT.into());
        ui.global::<SearchPage>()
            .invoke_query_edited(LONG_TEXT.into());
        settle();
        for fault in cut_titles(&ui) {
            found.insert(format!("Search for a long text at {width}: {fault}"));
        }
        ui.hide().unwrap();
    }
    assert!(titles_seen > 0, "no page has a PageTitle");
    assert_none(found);
}

const PHOTO_SIZES: [(u32, u32); 2] = [(1440, 960), (412, 915)];

/// Writes every screen as a PNG to $SNAPSHOT_DIR, one file per screen and size, to be looked at
/// next to the design.
#[test]
#[ignore = "needs a display"]
fn every_screen_is_photographed() {
    let directory =
        std::path::PathBuf::from(std::env::var("SNAPSHOT_DIR").expect("SNAPSHOT_DIR is set"));
    // The dark frames of the design are photographed by setting SNAPSHOT_DARK.
    let dark = std::env::var_os("SNAPSHOT_DARK").is_some();
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let suffix = if dark { "-dark" } else { "" };
    for (width, height) in PHOTO_SIZES {
        for (index, screen_to_open) in screens().iter().enumerate() {
            let (ui, _ctx) = shown(screen_to_open, width, height);
            ui.set_color_scheme(scheme);
            settle();
            let size = ui.window().size();
            let pixels = ui.window().take_snapshot().unwrap();
            let name: String = title_of(screen_to_open)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join("-");
            image::RgbaImage::from_raw(size.width, size.height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(directory.join(format!("{index:02}-{name}-{width}{suffix}.png")))
                .unwrap();
            ui.hide().unwrap();
        }
        for step in [
            Step::Opening,
            Step::Server,
            Step::SignIn,
            Step::Listenbrainz,
        ] {
            let (ui, _ctx) = window(width, height);
            ui.set_color_scheme(scheme);
            ui.global::<Chrome>().set_step(step);
            settle();
            let size = ui.window().size();
            let pixels = ui.window().take_snapshot().unwrap();
            image::RgbaImage::from_raw(size.width, size.height, pixels.as_bytes().to_vec())
                .unwrap()
                .save(directory.join(format!("onboarding-{step:?}-{width}{suffix}.png")))
                .unwrap();
            ui.hide().unwrap();
        }
    }
}
