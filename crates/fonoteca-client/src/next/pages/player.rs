//! Now playing, the queue, the lyrics, the output devices and the signal path.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use opensubsonic::Child;
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::motion::MotionCover;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::{Now, clock};
use crate::next::player_bar::{repeat_mode, signal_quality};
use crate::next::route::Place;
use crate::next::selection::{Pick, Rows};
use crate::next::selection_bar;
use crate::next::transport::Repeat;
use crate::next::ui::{
    AppWindow, Chrome, Form, LyricsContent, LyricsLineText, NowPlayingTrack, OutputDevice,
    PickList, PlayerPage, PlayerSource, QueueEntry, QueueEntryKind, QueueMenuEntry, QueueRowState,
    Route, SeekLook, ServerState, SharedChrome, SignalStep,
};
use crate::next::view::playback::{
    Action, Heading, Line, LineKind, LineState, Picked, QueueLines, SELECTION_ACTIONS, Words,
    heading, line_at, queue_lines, row_actions, words,
};
use crate::play::quality_name;
use crate::queue::{Queue as Songs, Shape};

/// Often enough for the line sung now to keep up with the song.
const REFRESH_EVERY: Duration = Duration::from_millis(250);
// ponytail: a drag counts rows at the design's least height, so wrapped rows and headings make it
// land a little early or late; have the screen report the gap under the pointer if that matters.
const DESKTOP_ROW_HEIGHT: f32 = 56.0;
const PHONE_ROW_HEIGHT: f32 = 64.0;

pub struct Player {
    page: Rc<Page>,
    timer: Timer,
}

impl Player {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
            timer: Timer::default(),
        }
    }
}

/// The models the page global holds for as long as the app runs, changed row by row so that the
/// rows on screen survive a refresh.
#[derive(Default)]
struct Models {
    entries: Rc<VecModel<QueueEntry>>,
    menu_entries: Rc<VecModel<QueueMenuEntry>>,
    lyrics_lines: Rc<VecModel<LyricsLineText>>,
    devices: Rc<VecModel<OutputDevice>>,
    steps: Rc<VecModel<SignalStep>>,
    peaks: Rc<VecModel<f32>>,
}

struct Menu {
    picked: Picked,
    actions: Vec<Action>,
    album_id: Option<String>,
}

#[derive(Clone, Copy)]
struct Drag {
    from: usize,
    slot: Option<usize>,
}

/// The words of one song, kept so that they are asked for once.
struct Lyrics {
    song_id: String,
    words: Words,
}

/// What the person has opened, picked or is dragging on the queue.
#[derive(Default)]
struct Queue {
    shown: QueueLines,
    menu: Option<Menu>,
    is_selection_menu_open: bool,
    drag: Option<Drag>,
}

#[derive(Default)]
struct Page {
    models: Models,
    covers: Covers,
    motion: Rc<MotionCover>,
    queue: RefCell<Queue>,
    lyrics: RefCell<Option<Lyrics>>,
    are_lyrics_hidden: Cell<bool>,
}

/// Sets the rows that differ, and the whole model only when their number changes.
fn update<Row: Clone + PartialEq + 'static>(model: &VecModel<Row>, rows: Vec<Row>) {
    if model.row_count() != rows.len() {
        model.set_vec(rows);
        return;
    }
    for (at, row) in rows.into_iter().enumerate() {
        if model.row_data(at).as_ref() != Some(&row) {
            model.set_row_data(at, row);
        }
    }
}

/// What is left of the song playing, None when it repeats.
fn playing_left(now: Option<&Now>) -> Option<Duration> {
    match now {
        Some(now) if now.repeat == Repeat::One => None,
        Some(now) => Some(now.length.saturating_sub(now.elapsed)),
        None => Some(Duration::ZERO),
    }
}

fn row_of(index: i32) -> Option<usize> {
    usize::try_from(index).ok()
}

impl Page {
    fn refresh(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let mut current_song = None;
        let mut current_heading = None;
        let now = ctx.player.now();
        let playing_left = playing_left(now.as_ref());
        ctx.player.read_queue(&mut |queue, current| {
            current_song = current.and_then(|at| queue.get(at)).cloned();
            current_heading = current.and_then(|at| heading(queue, at));
            if self.queue.borrow().drag.is_none() {
                let picked = queue_picks(ctx, queue);
                let mut shown = queue_lines(queue, current, &picked, playing_left);
                if picked.is_empty() && !ctx.selection.borrow().is_empty() {
                    mark_selectable(&mut shown);
                }
                ctx.selection
                    .borrow_mut()
                    .publish(PickList::Queue, 0, picks_of(&shown));
                self.queue.borrow_mut().shown = shown;
            }
        });
        if !ctx.selection.borrow().is_all_queue() {
            self.queue.borrow_mut().is_selection_menu_open = false;
        }
        let route = ui.global::<Chrome>().get_route();
        ui.global::<PlayerPage>().set_playing_song(
            current_song
                .as_ref()
                .map_or_else(Default::default, |song| song.id.as_str().into()),
        );
        self.show_queue(&ui);
        self.show_sound(ctx, &ui);
        self.show_track(&ui, now.as_ref(), current_heading);
        self.show_motion(
            ctx,
            current_song
                .as_ref()
                .filter(|_| route == Route::NowPlaying)
                .and_then(|song| song.album_id.clone()),
            now.as_ref().is_some_and(|now| now.is_playing),
        );
        if matches!(route, Route::NowPlaying | Route::Lyrics) {
            self.show_lyrics(
                ctx,
                current_song,
                now.map_or(Duration::ZERO, |now| now.elapsed),
            );
        }
    }

    /// The motion cover moves only while now playing is shown and the song plays.
    fn show_motion(&self, ctx: &Ctx, album: Option<String>, is_playing: bool) {
        self.motion.set_moving(is_playing);
        self.motion
            .play(ctx, album, crate::play::ART_SIZE, |ui, frame| {
                ui.global::<PlayerPage>().set_motion(frame);
            });
    }

    fn show_queue(&self, ui: &AppWindow) {
        let page = ui.global::<PlayerPage>();
        let mut state = self.queue.borrow_mut();
        let state = &mut *state;
        update(
            &self.models.entries,
            state
                .shown
                .lines
                .iter()
                .map(|line| self.entry(line))
                .collect(),
        );
        let menu_line = state.menu.as_ref().and_then(|menu| {
            state
                .shown
                .lines
                .iter()
                .position(|line| line.picked.as_ref() == Some(&menu.picked))
        });
        if menu_line.is_none() {
            state.menu = None;
        }
        page.set_menu_index(menu_line.map_or(-1, |at| at as i32));
        page.set_playing_line(state.shown.now_playing_line().map_or(-1, |at| at as i32));
        update(
            &self.models.menu_entries,
            state
                .menu
                .as_ref()
                .map_or_else(Vec::new, |menu| menu_entries(&menu.actions)),
        );
        page.set_selection_menu_open(state.is_selection_menu_open);
        let dragged = state.drag.and_then(|drag| {
            state
                .shown
                .lines
                .iter()
                .position(|line| line.listed == Some(drag.from))
        });
        let drop_before = state
            .drag
            .and_then(|drag| drag.slot)
            .map(|slot| state.shown.line_of_slot(slot));
        page.set_dragged(dragged.map_or(-1, |at| at as i32));
        page.set_drop_before(drop_before.map_or(-1, |at| at as i32));
    }

    fn entry(&self, line: &Line) -> QueueEntry {
        QueueEntry {
            kind: match line.kind {
                LineKind::Heading => QueueEntryKind::Heading,
                LineKind::Song => QueueEntryKind::Song,
                LineKind::Work => QueueEntryKind::Work,
                LineKind::Movement => QueueEntryKind::Movement,
                LineKind::More => QueueEntryKind::More,
            },
            title: line.title.as_str().into(),
            details: line.details.as_str().into(),
            cover: line
                .cover
                .as_ref()
                .map(|cover| self.covers.image(cover.as_ref()))
                .unwrap_or_default(),
            state: match line.state {
                LineState::Default => QueueRowState::Default,
                LineState::Playing => QueueRowState::Playing,
                LineState::Selectable => QueueRowState::Selectable,
                LineState::Selected => QueueRowState::Selected,
            },
            open: line.is_open,
        }
    }

    fn show_sound(&self, ctx: &Ctx, ui: &AppWindow) {
        let current = ctx.player.current_output();
        let devices = ctx.player.outputs().into_iter().enumerate();
        update(
            &self.models.devices,
            devices
                .map(|(at, output)| OutputDevice {
                    label: output.name.into(),
                    detail: output.detail.into(),
                    icon: output.icon.into(),
                    current: at == current,
                })
                .collect(),
        );
        let steps = ctx.player.signal_path().into_iter();
        update(
            &self.models.steps,
            steps
                .map(|step| SignalStep {
                    step: step.text.into(),
                    quality_label: quality_name(step.quality).into(),
                    quality: signal_quality(step.quality),
                })
                .collect(),
        );
        ui.global::<PlayerPage>()
            .set_lyrics_shown(!self.are_lyrics_hidden.get());
    }

    fn show_track(&self, ui: &AppWindow, now: Option<&Now>, heading: Option<Heading>) {
        let (Some(now), Some(heading)) = (now, heading) else {
            ui.global::<PlayerPage>()
                .set_track(NowPlayingTrack::default());
            return;
        };
        update(&self.models.peaks, now.peaks.clone());
        let chosen_look = ui.global::<SharedChrome>().get_seek_look();
        let source = if heading.is_live {
            PlayerSource::Live
        } else if heading.is_work {
            PlayerSource::Work
        } else {
            PlayerSource::Track
        };
        let seek_look = if heading.is_work && chosen_look == SeekLook::Waveform {
            SeekLook::MovementWaveform
        } else {
            chosen_look
        };
        ui.global::<PlayerPage>().set_track(NowPlayingTrack {
            source,
            cover: self.covers.image(&now.cover),
            title: heading.title.into(),
            names: heading.names.into(),
            album: heading.album.into(),
            part: heading.part.into(),
            favourite: heading.is_loved,
            playing: now.is_playing,
            shuffled: now.is_shuffled,
            repeat: repeat_mode(now.repeat),
            elapsed: clock(now.elapsed).into(),
            length: clock(now.length).into(),
            progress: now.progress(),
            peaks: ModelRc::from(self.models.peaks.clone()),
            seek_look,
            quality: signal_quality(now.quality),
            quality_label: quality_name(now.quality).into(),
            output_icon: now.output_icon.into(),
            output_label: now.output_label.as_str().into(),
            volume_percent: now.volume_percent.into(),
            volume_muted: now.is_muted,
            output_remote: now.is_remote_output,
        });
    }

    /// Asks for the words when the song changes, and marks the line sung at `position`.
    fn show_lyrics(self: &Rc<Self>, ctx: &Ctx, song: Option<Child>, position: Duration) {
        let is_known = self.lyrics.borrow().as_ref().map(|lyrics| &lyrics.song_id)
            == song.as_ref().map(|song| &song.id);
        if !is_known {
            self.ask_for_lyrics(ctx, song);
        }
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<PlayerPage>();
        let lyrics = self.lyrics.borrow();
        let words = lyrics.as_ref().map_or(&Words::None, |lyrics| &lyrics.words);
        let (content, lines, plain) = match words {
            Words::Looking => (LyricsContent::Looking, Vec::new(), ""),
            Words::Failed => (LyricsContent::Failed, Vec::new(), ""),
            Words::None => (LyricsContent::None, Vec::new(), ""),
            Words::Plain(text) => (LyricsContent::Plain, Vec::new(), text.as_str()),
            Words::Synced(timed) => {
                let current = line_at(timed, position);
                let lines = timed
                    .iter()
                    .enumerate()
                    .map(|(at, (_, text))| LyricsLineText {
                        text: text.as_str().into(),
                        current: current == Some(at),
                    })
                    .collect();
                (LyricsContent::Synced, lines, "")
            }
        };
        page.set_lyrics_content(content);
        page.set_lyrics_plain_text(plain.into());
        update(&self.models.lyrics_lines, lines);
    }

    fn ask_for_lyrics(self: &Rc<Self>, ctx: &Ctx, song: Option<Child>) {
        let Some(song) = song else {
            *self.lyrics.borrow_mut() = None;
            return;
        };
        // A station has no words to look for.
        let is_live = song.duration.is_none();
        *self.lyrics.borrow_mut() = Some(Lyrics {
            song_id: song.id.clone(),
            words: if is_live { Words::None } else { Words::Looking },
        });
        if is_live {
            return;
        }
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let found = match ctx.source.lyrics(&song).await {
                Ok(list) => words(&list),
                Err(error) => {
                    eprintln!("The lyrics of {}: {error}", song.id);
                    Words::Failed
                }
            };
            // The song may have moved on while the answer was on its way.
            let mut lyrics = page.lyrics.borrow_mut();
            if let Some(lyrics) = lyrics.as_mut().filter(|lyrics| lyrics.song_id == song.id) {
                lyrics.words = found;
            }
        })
        .expect("the event loop is running while a screen is shown");
    }

    fn seek_to_line(&self, ctx: &Ctx, index: i32) {
        let start = match self.lyrics.borrow().as_ref().map(|lyrics| &lyrics.words) {
            Some(Words::Synced(lines)) => row_of(index).and_then(|at| Some(lines.get(at)?.0)),
            _ => None,
        };
        let length = ctx.player.now().map(|now| now.length);
        if let (Some(start), Some(length)) = (start, length.filter(|length| !length.is_zero())) {
            ctx.player.seek(start.as_secs_f32() / length.as_secs_f32());
        }
    }

    fn line(&self, index: i32) -> Option<Line> {
        self.queue.borrow().shown.lines.get(row_of(index)?).cloned()
    }

    fn click_entry(&self, ctx: &Ctx, index: i32) {
        let Some(line) = self.line(index) else { return };
        let Some(picked) = line.picked else { return };
        // While picking, a row's click picks it, and a movement's does nothing.
        if ctx.selection.borrow().is_empty() {
            ctx.player.jump_to(picked.songs.start);
        }
    }

    fn open_menu(&self, ctx: &Ctx, index: i32) {
        let Some(line) = self.line(index) else { return };
        let Some(picked) = line.picked else { return };
        let mut album_id = None;
        ctx.player.read_queue(&mut |queue, _| {
            album_id = queue
                .get(picked.songs.start)
                .and_then(|song| song.album_id.clone());
        });
        let mut state = self.queue.borrow_mut();
        let is_already_next = line.listed == Some(state.shown.playing_rows());
        let was_open = state.menu.take().is_some_and(|menu| menu.picked == picked);
        if !was_open {
            state.menu = Some(Menu {
                actions: row_actions(line.state, is_already_next, album_id.is_some()),
                picked,
                album_id,
            });
        }
    }

    fn pick_from_menu(&self, ctx: &Ctx, index: i32) {
        let Some(menu) = self.queue.borrow_mut().menu.take() else {
            return;
        };
        let Some(&action) = row_of(index).and_then(|at| menu.actions.get(at)) else {
            return;
        };
        let songs = menu.picked.songs.clone();
        match action {
            Action::PlayNow => ctx.player.jump_to(songs.start),
            Action::PlayNext => ctx.player.play_next(vec![songs]),
            Action::Remove => ctx.player.remove(vec![songs]),
            Action::Select => selection_bar::toggle(ctx, &[Pick::QueueEntry(menu.picked)]),
            // Only a selection offers these.
            Action::MoveToEnd | Action::AddToPlaylist | Action::Tags => {}
            Action::GoToAlbum => {
                if let Some(album_id) = menu.album_id {
                    ctx.nav.open(ctx, Place::about(Route::Album, album_id));
                }
            }
        }
    }

    fn toggle_work(&self, ctx: &Ctx, index: i32) {
        let key = self.line(index).and_then(|line| {
            let row = self.queue.borrow().shown.listed.get(line.listed?)?.clone();
            match row.shape {
                Shape::Work { key, .. } => Some(key),
                Shape::Song | Shape::Movement => None,
            }
        });
        if let Some(key) = key {
            ctx.player.toggle_work(key);
        }
    }

    fn press_grip(&self, index: i32) {
        let Some(line) = self.line(index) else { return };
        let mut state = self.queue.borrow_mut();
        let playing_rows = state.shown.playing_rows();
        // Only what is still to come can be moved.
        state.drag = line
            .listed
            .filter(|&from| from >= playing_rows)
            .map(|from| Drag { from, slot: None });
    }

    fn move_grip(&self, ui: &AppWindow, distance: f32) {
        let row_height = match ui.global::<Chrome>().get_form() {
            Form::Phone => PHONE_ROW_HEIGHT,
            Form::Desktop => DESKTOP_ROW_HEIGHT,
        };
        let mut state = self.queue.borrow_mut();
        let Some(mut drag) = state.drag else { return };
        drag.slot = state.shown.drop_slot(drag.from, distance / row_height);
        state.drag = Some(drag);
    }

    fn release_grip(&self, ctx: &Ctx) {
        let moved = {
            let mut state = self.queue.borrow_mut();
            let drag = state.drag.take();
            drag.and_then(|drag| state.shown.drop_move(drag.from, drag.slot?))
        };
        if let Some((from, onto)) = moved {
            ctx.player.move_onto(from, onto);
        }
    }

    /// Closes the topmost of what is open over the queue. False when nothing is.
    fn close_topmost(&self) -> bool {
        let mut state = self.queue.borrow_mut();
        if state.menu.take().is_some() {
            return true;
        }
        std::mem::take(&mut state.is_selection_menu_open)
    }

    fn toggle_lyrics(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let chrome = ui.global::<Chrome>();
        if chrome.get_route() == Route::Lyrics {
            ctx.nav.back(ctx);
        } else if chrome.get_form() == Form::Phone {
            // A phone's lyrics are a sheet of their own.
            ctx.nav.open(ctx, Place::of(Route::Lyrics));
        } else {
            self.are_lyrics_hidden.set(!self.are_lyrics_hidden.get());
        }
    }

    /// A callback that does `act` and then shows what came of it.
    fn acting<Argument: 'static>(
        self: &Rc<Self>,
        ctx: &Ctx,
        act: impl Fn(&Page, &Ctx, Argument) + 'static,
    ) -> impl FnMut(Argument) + 'static {
        let (page, ctx) = (self.clone(), ctx.clone());
        move |argument| {
            act(&page, &ctx, argument);
            page.refresh(&ctx);
        }
    }

    fn wire_playing(self: &Rc<Self>, ctx: &Ctx, player: &PlayerPage<'_>) {
        player.on_closed({
            let ctx = ctx.clone();
            move || ctx.nav.back(&ctx)
        });
        player.on_eq_clicked({
            let ctx = ctx.clone();
            move || ctx.nav.open(&ctx, Place::of(Route::SettingSound))
        });
        let mut toggles = self.acting(ctx, |page, ctx, ()| page.toggle_lyrics(ctx));
        player.on_lyrics_toggled(move || toggles(()));
        player.on_line_clicked(self.acting(ctx, Page::seek_to_line));
        let mut retries = self.acting(ctx, |page, _, ()| *page.lyrics.borrow_mut() = None);
        player.on_retried(move || retries(()));
        let mut loves = self.acting(ctx, |_, ctx, ()| ctx.player.toggle_loved());
        player.on_favourite_toggled(move || loves(()));
        player.on_device_picked({
            let ctx = ctx.clone();
            move |index| {
                if let Some(at) = row_of(index) {
                    ctx.player.pick_output(at);
                    ctx.nav.back(&ctx);
                }
            }
        });
    }

    fn wire_queue(self: &Rc<Self>, ctx: &Ctx, player: &PlayerPage<'_>) {
        player.on_entry_clicked(self.acting(ctx, Page::click_entry));
        let mut opens = self.acting(ctx, Page::open_menu);
        player.on_menu_clicked({
            let ctx = ctx.clone();
            move |index, y| {
                if let Some(ui) = ctx.ui() {
                    ui.global::<PlayerPage>().set_menu_y(y);
                }
                opens(index);
            }
        });
        let mut dismisses = self.acting(ctx, |page, _, ()| {
            page.close_topmost();
        });
        player.on_menu_dismissed(move || dismisses(()));
        player.on_menu_picked(self.acting(ctx, Page::pick_from_menu));
        player.on_toggle_clicked(self.acting(ctx, Page::toggle_work));
        player.on_grip_pressed(self.acting(ctx, |page, _, index| page.press_grip(index)));
        let mut moves = self.acting(ctx, |page, ctx, distance| {
            if let Some(ui) = ctx.ui() {
                page.move_grip(&ui, distance);
            }
        });
        player.on_grip_moved(move |_, distance| moves(distance));
        player.on_grip_released(self.acting(ctx, |page, ctx, _: i32| page.release_grip(ctx)));
        let mut clears = self.acting(ctx, |_, ctx, ()| ctx.player.clear_others());
        player.on_cleared(move || clears(()));
    }

    fn wire_selection(self: &Rc<Self>, ctx: &Ctx, player: &PlayerPage<'_>) {
        let mut removes = self.acting(ctx, |_, ctx, ()| {
            selection_bar::act_on_queue(ctx, Action::Remove);
        });
        player.on_selection_remove_clicked(move || removes(()));
        let mut opens = self.acting(ctx, |page, ctx, ()| {
            // The queue's own menu acts on queue rows; with other things picked, theirs.
            if !ctx.selection.borrow().is_all_queue() {
                selection_bar::open_menu(ctx);
                return;
            }
            // Asked at each opening: what the server offers is known only once signed in.
            if let Some(ui) = ctx.ui() {
                let has_tags = ui.global::<ServerState>().get_has_tags();
                let offered = SELECTION_ACTIONS.len() - usize::from(!has_tags);
                ui.global::<PlayerPage>()
                    .set_selection_menu_entries(ModelRc::new(VecModel::from(menu_entries(
                        &SELECTION_ACTIONS[..offered],
                    ))));
            }
            let mut state = page.queue.borrow_mut();
            state.is_selection_menu_open = !state.is_selection_menu_open;
        });
        player.on_selection_menu_clicked(move || opens(()));
        player.on_selection_menu_picked(self.acting(ctx, |page, ctx, index| {
            page.queue.borrow_mut().is_selection_menu_open = false;
            if let Some(&action) = row_of(index).and_then(|at| SELECTION_ACTIONS.get(at)) {
                selection_bar::act_on_queue(ctx, action);
            }
        }));
        let mut clears = self.acting(ctx, |_, ctx, ()| {
            selection_bar::clear(ctx);
        });
        player.on_selection_cleared(move || clears(()));
    }
}

/// The queue rows picked that are still where they were, letting go of the others.
fn queue_picks(ctx: &Ctx, queue: &Songs) -> Vec<Picked> {
    let mut selection = ctx.selection.borrow_mut();
    selection.retain(|pick| match pick {
        Pick::QueueEntry(picked) => picked.is_still_in(queue),
        _ => true,
    });
    selection
        .picks()
        .iter()
        .filter_map(|pick| match pick {
            Pick::QueueEntry(picked) => Some(picked.clone()),
            _ => None,
        })
        .collect()
}

/// With only other pages' things picked, the queue's rows show they can be picked too.
fn mark_selectable(shown: &mut QueueLines) {
    for line in &mut shown.lines {
        if line.picked.is_some() && line.state == LineState::Default {
            line.state = LineState::Selectable;
        }
    }
}

/// What each line stands for: a song or work row, but not the playing one or a movement.
fn picks_of(shown: &QueueLines) -> Rows {
    shown
        .lines
        .iter()
        .map(|line| match &line.picked {
            Some(picked) if line.kind != LineKind::Movement && line.state != LineState::Playing => {
                vec![Pick::QueueEntry(picked.clone())]
            }
            _ => Vec::new(),
        })
        .collect()
}

fn menu_entries(actions: &[Action]) -> Vec<QueueMenuEntry> {
    actions
        .iter()
        .map(|&action| QueueMenuEntry {
            label: action.label().into(),
            icon: action.icon().into(),
            removes: action == Action::Remove,
        })
        .collect()
}

impl Feature for Player {
    fn routes(&self) -> &'static [Route] {
        &[
            Route::NowPlaying,
            Route::Queue,
            Route::Lyrics,
            Route::OutputDevices,
            Route::SignalPath,
        ]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let player = ui.global::<PlayerPage>();
        let models = &self.page.models;
        player.set_entries(ModelRc::from(models.entries.clone()));
        player.set_menu_entries(ModelRc::from(models.menu_entries.clone()));
        player.set_lyrics_lines(ModelRc::from(models.lyrics_lines.clone()));
        player.set_devices(ModelRc::from(models.devices.clone()));
        player.set_steps(ModelRc::from(models.steps.clone()));
        self.page.wire_playing(ctx, &player);
        self.page.wire_queue(ctx, &player);
        self.page.wire_selection(ctx, &player);
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.refresh(ctx);
        let (page, ctx) = (self.page.clone(), ctx.clone());
        self.timer
            .start(TimerMode::Repeated, REFRESH_EVERY, move || {
                page.refresh(&ctx)
            });
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.timer.stop();
        self.page.motion.play(ctx, None, 0.0, |ui, frame| {
            ui.global::<PlayerPage>().set_motion(frame);
        });
        *self.page.queue.borrow_mut() = Queue::default();
        self.page.are_lyrics_hidden.set(false);
        if let Some(ui) = ctx.ui() {
            self.page.show_queue(&ui);
        }
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.refresh(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, route: Route) -> bool {
        let closed = route == Route::Queue && self.page.close_topmost();
        if closed {
            self.page.refresh(ctx);
        }
        closed
    }
}
