//! Opens every route at every width the layout has to fit and measures what is drawn: no text or
//! control leaves the window sideways, none covers another, and no field is squeezed away.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::{ComponentHandle, PhysicalSize, Timer};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::sample::Sample;
use crate::next::ui::{AlbumPage, AppWindow, Chrome, Route, SearchPage, SharedChrome};

const WIDTHS: [u32; 7] = [412, 700, 800, 900, 1000, 1100, 1280];
const HEIGHT: u32 = 1000;
/// Rounding of the layout, which is neither an overlap nor a way out of the window.
const SLACK: f32 = 1.0;
/// A box to type in that is narrower than this shows nothing of what is typed.
const NARROWEST_FIELD: f32 = 120.0;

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
/// are meant to be scrolled that way.
fn scroll_clips(ui: &AppWindow) -> HashMap<String, Area> {
    let mut clips = HashMap::new();
    for view in ElementHandle::find_by_element_type_name(ui, "Flickable") {
        let mut clip = Area::of(&view);
        if !view.id().is_some_and(|id| id.ends_with("::strip")) {
            (clip.left, clip.right) = (f32::MIN, f32::MAX);
        }
        for inside in view.query_descendants().find_all() {
            let kept = clips.entry(key(&inside)).or_insert(clip);
            *kept = kept.common(clip);
        }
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
        .chain(ElementHandle::find_by_element_type_name(ui, "Panel"))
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
    let clips = scroll_clips(ui);
    let covers = covers(ui);
    let mut pieces = Vec::new();
    for (type_name, kind) in [
        ("Text", Kind::Text),
        ("TextInput", Kind::Control),
        ("TouchArea", Kind::Control),
    ] {
        for element in ElementHandle::find_by_element_type_name(ui, type_name) {
            let label = element.accessible_label().unwrap_or_default();
            if element.computed_opacity() == 0.0 || (kind == Kind::Text && label.is_empty()) {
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
    faults
}

fn button_count(ui: &AppWindow) -> usize {
    ElementQuery::from_root(ui)
        .match_descendants()
        .match_inherits("Button")
        .find_all()
        .len()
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
fn every_route_fits_every_width() {
    let ui = AppWindow::new().unwrap();
    let ctx = crate::next::wire(&ui, Sample::default());
    ctx.nav.start(&ctx);
    ui.show().unwrap();
    // The player's screens and the bars show a song.
    open(&ui, &ctx, &Place::about(Route::Album, "sample-0"));
    ui.global::<AlbumPage>().invoke_play_clicked();

    let mut found = BTreeSet::new();
    // The buttons a screen has at the widest desktop width: a narrower one that has fewer has
    // pushed some off the window, where they are no longer among its elements.
    let mut buttons = HashMap::new();
    for width in WIDTHS.into_iter().rev() {
        ui.window().set_size(PhysicalSize::new(width, HEIGHT));
        for (index, place) in places().iter().enumerate() {
            open(&ui, &ctx, place);
            assert_eq!(ui.window().size().width, width);
            let complaint = ui.global::<Chrome>().get_toast_message();
            assert_eq!(complaint, "", "{:?} shows nothing real", place.route);
            let screen = format!(
                "{:?} {} at {width}",
                place.route,
                place.subject.as_deref().unwrap_or_default()
            );
            for fault in faults(&ui, width as f32) {
                found.insert(format!("{screen}: {fault}"));
            }
            let count = button_count(&ui);
            let widest = *buttons.entry(index).or_insert(count);
            if width >= 700 && count < widest {
                found.insert(format!("{screen}: {count} buttons of {widest}"));
            }
        }
    }
    let found: Vec<_> = found.into_iter().collect();
    assert!(
        found.is_empty(),
        "{} faults:\n{}",
        found.len(),
        found.join("\n")
    );
}
