//! What plays the music for a signed-in account: the audio engine of the playback crate, the
//! queue, the plays told to the server and the queue kept on it. The bars and screens ask it
//! through `Player` and never know that the sample player is another one.

mod engine;
#[cfg(any(target_os = "macos", target_os = "android"))]
mod media_keys;
mod queue;
mod saved;
mod similar;
mod sound;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use opensubsonic::{Child, Client};
use playback::{Dsp, Quality, Status};

use crate::active::Active;
use crate::next::player::{Notice, Now, Player, QueuePlace};
use crate::next::server::session::{Session, Slot};
use crate::next::transport::{Repeat, length_of};
use crate::offline::Downloads;
use crate::play::similar::Following;
use crate::play::{SAVE_EVERY, page_queue, seed, tracks};
use crate::plays::{self, Play};
use crate::prefs;
use crate::queue::{Moved, Queue};
use crate::radio::{self, Station};
use crate::scrobble::{self, Scrobbler};
use crate::sound as processing;
use crate::waveform;

use self::sound::Sound;

/// What the line under a station's name says.
const LIVE_RADIO: &str = "Live radio";

/// Where a saved queue was left: the song, whether it was paused and the seconds into it.
type Left = (Option<usize>, bool, f64);

const NOTHING_KEPT: &str = "Your server isn't answering, and none of this is downloaded.";

pub struct ServerPlayer {
    session: Slot,
    state: Rc<RefCell<State>>,
    /// Waits for the sound settings to stop changing.
    settle: slint::Timer,
}

struct State {
    /// Who is signed in, as of the last look.
    session: Option<Rc<Session>>,
    queue: Queue,
    /// A live station plays in place of the queue, which is empty then.
    station: Option<Station>,
    /// None until a queue starts, and while a restored one waits.
    engine: Option<Active>,
    /// The last the engine said, once it had made all the changes of the queue it was asked.
    status: Status,
    /// The song of the queue the bars show.
    current: Option<usize>,
    /// How many changes of the queue the engine was handed.
    requeued: u64,
    repeat: Repeat,
    sound: Sound,
    scrobbler: Scrobbler,
    /// Where the queue kept on the server left off, until it plays.
    resume: Option<(usize, f64)>,
    saved: Option<Left>,
    /// Whether the server is to be told that the queue is gone.
    saved_is_stale: bool,
    /// Whether the server turned the saving of a queue down.
    queue_is_refused: bool,
    /// The client the queue was last taken from, to take it once per sign in.
    restored_for: Option<Arc<Client>>,
    /// The radio or auto play that goes on from the end of the queue.
    following: Following,
    notice: Option<Notice>,
    /// The sound processing the engine was last given.
    dsp: Dsp,
    is_seek_bar_simple: bool,
    /// The waveform of the song `peaks_of`, empty while it is on its way or where there is none.
    peaks: Vec<f32>,
    peaks_of: Option<String>,
    #[cfg(any(target_os = "macos", target_os = "android"))]
    media_keys: media_keys::MediaKeys,
}

impl ServerPlayer {
    pub fn new(session: Slot) -> Self {
        Self {
            session,
            state: Rc::new(RefCell::new(State::new())),
            settle: slint::Timer::default(),
        }
    }

    /// The state, after taking note of who is signed in.
    fn state(&self) -> std::cell::RefMut<'_, State> {
        let mut state = self.state.borrow_mut();
        state.session = self.session.borrow().clone();
        state
    }

    /// Takes what the engine says, tells the server what is heard and keeps the queue on it.
    fn tick(&self) {
        #[cfg(any(target_os = "macos", target_os = "android"))]
        media_keys::obey(self);
        let mut guard = self.state();
        let state = &mut *guard;
        state.restore_for_new_session(&self.state);
        // Once at start, so that the output's preset is taken up before anything is changed.
        if state.session.is_some() {
            state.sound.list_once();
        }
        state.sound.watch_networks();
        state.show_synced_hearts();
        #[cfg(any(target_os = "macos", target_os = "android"))]
        state.media_keys.tell(
            state.station.as_ref(),
            state.current.and_then(|at| state.queue.get(at)),
            state.engine.is_some() && state.status.index.is_some(),
            &state.status,
        );
        follow_waveform(&self.state, state);
        let Some(status) = state.engine.as_ref().map(Active::status) else {
            state.forget_saved_queue(&self.state);
            return;
        };
        if status.requeues != state.requeued {
            return;
        }
        state.current = status.index.or(state.current);
        let is_paused = status.paused || status.ended;
        state.tell_plays(&status, is_paused);
        let left = (status.index, is_paused, status.position);
        if state.station.is_none() && state.queue_is_due(left) {
            saved::save(state, &self.state, status.index, status.position);
            state.saved = Some(left);
        }
        state.sound.follow_device(status.device_volume);
        state.status = status;
        state.keep_going(&self.state);
    }
}

impl State {
    fn new() -> Self {
        Self {
            session: None,
            queue: Queue::default(),
            station: None,
            engine: None,
            status: Status::default(),
            current: None,
            requeued: 0,
            repeat: saved_repeat(prefs::load().repeat),
            sound: Sound::new(),
            scrobbler: Scrobbler::default(),
            resume: None,
            saved: None,
            saved_is_stale: false,
            queue_is_refused: false,
            restored_for: None,
            following: Following::default(),
            notice: None,
            dsp: processing::dsp(),
            is_seek_bar_simple: prefs::load().simple_seek_bar,
            peaks: Vec::new(),
            peaks_of: None,
            #[cfg(any(target_os = "macos", target_os = "android"))]
            media_keys: media_keys::MediaKeys::listen(),
        }
    }

    fn client(&self) -> Option<Arc<Client>> {
        self.session.as_ref().map(|session| session.client.clone())
    }

    fn current_song(&self) -> Option<&Child> {
        self.current.and_then(|index| self.queue.get(index))
    }

    /// Starts `queue` from `at`, in place of what played, `is_paused` or not.
    fn begin(&mut self, (start, seconds): (usize, f64), is_paused: bool) {
        let Some(client) = self.client().filter(|_| start < self.queue.len()) else {
            return;
        };
        self.station = None;
        // The last engine lets the device go first: one played on directly opens only once.
        self.engine = None;
        self.sound.list_once();
        let engine = match engine::for_songs(client, self.sound.target()) {
            Ok(engine) => engine,
            Err(problem) => return self.say(true, problem),
        };
        self.start(engine, tracks(&self.queue), (start, seconds), is_paused);
    }

    /// Starts the song `by` places from the one a restored queue waits at.
    fn begin_beside(&mut self, by: isize) {
        let Some(waiting) = self.current else { return };
        let beside = waiting
            .saturating_add_signed(by)
            .min(self.queue.len().saturating_sub(1));
        self.begin((beside, 0.0), false);
    }

    fn start(
        &mut self,
        engine: Active,
        songs: Vec<playback::Track>,
        at: (usize, f64),
        is_paused: bool,
    ) {
        engine::set_up(&engine, self.sound.volume(), engine_repeat(self.repeat));
        // A new engine takes what the settings ask for as it is made.
        self.dsp = processing::dsp();
        engine.play(songs, at.0, at.1);
        // Before any of it is heard: a track starts once some of it is in.
        engine.set_paused(is_paused);
        self.engine = Some(engine);
        self.current = Some(at.0);
        self.requeued = 0;
        self.resume = None;
        self.saved = None;
        self.status = Status::default();
    }

    /// Has the engine and the bars follow a change of the queue, where `moved` gives each song's
    /// place after it.
    fn requeued(&mut self, moved: Moved) {
        let place = |index: usize| moved.get(index).copied().flatten();
        // A song taken out gives its place to the first after it that stayed, as in the engine.
        let stayed = |index: usize| moved.get(index..).into_iter().flatten().find_map(|&at| at);
        let taken_out = self.current.is_some_and(|current| place(current).is_none());
        self.current = self.current.and_then(stayed);
        self.saved = None;
        if self.queue.is_empty() {
            return self.stop();
        }
        if taken_out && self.current.is_none() && self.engine.is_some() {
            // The song playing went with none after it: the queue waits from its start.
            return self.begin((0, 0.0), true);
        }
        if let Some((index, seconds)) = self.resume {
            self.resume = Some(match place(index) {
                Some(index) => (index, seconds),
                None => (stayed(index).unwrap_or(0), 0.0),
            });
            self.current = self.resume.map(|(index, _)| index);
        }
        if let Some(engine) = &self.engine {
            engine.requeue(tracks(&self.queue), moved);
            self.requeued += 1;
        }
    }

    /// Has what plays take up sound processing that changed.
    fn apply_dsp(&mut self) {
        let dsp = processing::dsp();
        if let Some(engine) = self.engine.as_ref().filter(|_| dsp != self.dsp) {
            engine.set_dsp(dsp.clone());
        }
        self.dsp = dsp;
    }

    /// Shows on the queue the hearts a sync with ListenBrainz set or took.
    fn show_synced_hearts(&mut self) {
        let Some(session) = &self.session else { return };
        for (id, is_loved) in session.loves.changed.borrow_mut().drain(..) {
            self.queue.set_loved(&id, is_loved);
        }
    }

    /// The songs that can be played, and where the one asked to start is among them: without
    /// the server, only those downloaded.
    fn playable(&mut self, songs: Vec<Child>, from: usize) -> (Vec<Child>, usize) {
        if !self.client().is_some_and(|client| client.sign_in_failed()) {
            return (songs, from);
        }
        let downloads = Downloads::load();
        let is_kept = |song: &Child| downloads.local(&song.id).is_some();
        let from = songs.iter().take(from).filter(|song| is_kept(song)).count();
        let kept: Vec<Child> = songs.into_iter().filter(is_kept).collect();
        if kept.is_empty() {
            self.say(true, NOTHING_KEPT.into());
        }
        let from = from.min(kept.len().saturating_sub(1));
        (kept, from)
    }

    /// Ends what plays and forgets the queue; the server is told it is gone on the next look.
    fn stop(&mut self) {
        self.engine = None;
        self.station = None;
        self.queue = Queue::default();
        self.following = Following::default();
        self.current = None;
        self.resume = None;
        self.saved = None;
        self.status = Status::default();
        self.saved_is_stale = true;
    }

    /// Tells the server what plays, and logs a play on this device once it counts.
    fn tell_plays(&mut self, status: &Status, is_paused: bool) {
        let (Some(session), None) = (&self.session, &self.station) else {
            return;
        };
        let song = status.index.and_then(|index| self.queue.get(index));
        let server = scrobble::Server {
            client: session.client.clone(),
            account: session.account.clone(),
        };
        let counted = self
            .scrobbler
            .observe(song, status.position, is_paused, Some(server));
        if let (Some(song), Some(listened_at)) = (song, counted) {
            let mut play = Play::of(song, listened_at);
            // The log is shared with the old app, which asks the server for the cover by id.
            session.covers.delocalize(&mut play.cover_art);
            plays::add(&session.account, play);
        }
    }

    /// Whether the queue on the server is out of date: the song or pause changed, or a while
    /// of playing has passed.
    fn queue_is_due(&self, (index, is_paused, position): Left) -> bool {
        self.saved
            .is_none_or(|(saved_index, saved_paused, saved_at)| {
                (saved_index, saved_paused) != (index, is_paused)
                    || !is_paused && (position - saved_at).abs() >= SAVE_EVERY
            })
    }
}

/// Asks for the waveform of the song the bar shows, once, on a server that has them.
fn follow_waveform(shared: &Rc<RefCell<State>>, state: &mut State) {
    let wanted = state
        .current_song()
        .filter(|_| !state.is_seek_bar_simple)
        .map(|song| song.id.clone());
    if wanted == state.peaks_of {
        return;
    }
    state.peaks.clear();
    state.peaks_of = wanted.clone();
    let client = state
        .client()
        .filter(|client| client.supports(waveform::EXTENSION));
    let (Some(client), Some(id)) = (client, wanted) else {
        return;
    };
    let shared = shared.clone();
    slint::spawn_local(async move {
        let levels = match client.get_waveform(&id).await {
            Ok(waveform) => waveform.level,
            // A song without one answers with an error, and keeps the plain bar.
            Err(error) => return eprintln!("The waveform of {id}: {error}"),
        };
        let mut state = shared.borrow_mut();
        if state.peaks_of.as_ref() == Some(&id) {
            state.peaks = peaks_of(&levels);
        }
    })
    .expect("the event loop is running while songs play");
}

/// The levels scaled so that the song's loudest fills the bar; none for a silent song.
fn peaks_of(levels: &[f32]) -> Vec<f32> {
    let Some(loudest) = waveform::loudest_level(levels) else {
        return Vec::new();
    };
    levels.iter().map(|level| level / loudest).collect()
}

/// The preferences number the modes in the order they cycle.
fn saved_repeat(number: i32) -> Repeat {
    match number {
        1 => Repeat::All,
        2 => Repeat::One,
        _ => Repeat::Off,
    }
}

/// What the engine does when a track ends.
fn engine_repeat(repeat: Repeat) -> playback::Repeat {
    match repeat {
        Repeat::Off => playback::Repeat::Off,
        Repeat::All => playback::Repeat::All,
        Repeat::One => playback::Repeat::One,
    }
}

impl Player for ServerPlayer {
    fn now(&self) -> Option<Now> {
        self.tick();
        let state = self.state.borrow();
        let (title, artist, cover, length) = match (&state.station, state.current_song()) {
            (Some(station), _) => (
                station.name.clone(),
                LIVE_RADIO.into(),
                PathBuf::new(),
                Duration::ZERO,
            ),
            (None, Some(song)) => (
                song.title.clone(),
                song.artist.clone().unwrap_or_default(),
                song.cover_art.as_deref().unwrap_or_default().into(),
                length_of(song),
            ),
            (None, None) => return None,
        };
        let is_heard = state.engine.is_some() && state.status.index.is_some();
        let elapsed = match (state.engine.is_some(), state.resume) {
            (false, Some((_, seconds))) => seconds,
            _ => state.status.position,
        };
        Some(Now {
            title,
            artist,
            cover,
            is_playing: is_heard && !state.status.paused && !state.status.ended,
            elapsed: Duration::from_secs_f64(elapsed.max(0.0)),
            length,
            peaks: state.peaks.clone(),
            is_shuffled: state.queue.shuffled(),
            repeat: state.repeat,
            output_icon: state.sound.icon(),
            output_label: state.sound.label(),
            volume_label: state.sound.volume_label(),
            volume_percent: state.sound.volume().percent(),
            is_muted: state.sound.volume().muted,
            is_remote_output: state.sound.is_remote(),
            quality: state.status.quality.unwrap_or(Quality::Lossless),
        })
    }

    fn play_pause(&self) {
        self.tick();
        let mut guard = self.state();
        let state = &mut *guard;
        match &state.engine {
            Some(engine) if state.status.ended => engine.jump(state.current.unwrap_or(0)),
            Some(engine) => engine.set_paused(!state.status.paused),
            None => {
                if let Some(at) = state.resume.or(state.current.map(|index| (index, 0.0))) {
                    state.begin(at, false);
                }
            }
        }
    }

    fn previous(&self) {
        let mut guard = self.state();
        let state = &mut *guard;
        match &state.engine {
            Some(engine) => engine.previous(),
            None => state.begin_beside(-1),
        }
    }

    fn next(&self) {
        let mut guard = self.state();
        let state = &mut *guard;
        match &state.engine {
            Some(engine) => engine.next(),
            None => state.begin_beside(1),
        }
    }

    fn seek(&self, fraction: f32) {
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(length) = state.current_song().map(length_of) else {
            return;
        };
        let seconds = length.as_secs_f64() * f64::from(fraction.clamp(0.0, 1.0));
        match (&state.engine, state.resume) {
            (Some(engine), _) => engine.seek(seconds),
            (None, Some((index, _))) => state.resume = Some((index, seconds)),
            (None, None) => {}
        }
    }

    fn toggle_shuffle(&self) {
        let mut state = self.state();
        let moved = if state.queue.shuffled() {
            state.queue.unshuffle()
        } else {
            let current = state.current;
            state.queue.shuffle(current, seed())
        };
        state.requeued(moved);
    }

    fn cycle_repeat(&self) {
        let mut state = self.state();
        state.repeat = state.repeat.cycled();
        let mut saved = prefs::load();
        saved.repeat = state.repeat as i32;
        prefs::save(&saved);
        if let Some(engine) = &state.engine {
            engine.set_repeat(engine_repeat(state.repeat));
        }
    }

    fn clear(&self) {
        // Without looking at who is signed in: the account is already gone, and it is the one
        // seen last whose waiting plays are sent.
        let mut state = self.state.borrow_mut();
        state.stop();
        // Nothing is told to the server of the queue: it belongs to the account, which goes.
        state.saved_is_stale = false;
        state.forget_waiting_plays(&self.state);
    }

    fn play_songs(&self, songs: Vec<Child>, from: usize) {
        let mut state = self.state();
        let (songs, from) = state.playable(songs, from);
        if songs.is_empty() {
            return;
        }
        let (queue, start) = page_queue(songs, from, state.queue.shuffled());
        state.queue = queue;
        state.following = Following::default();
        state.begin((start, 0.0), false);
    }

    fn add_songs(&self, songs: Vec<Child>, place: QueuePlace) {
        let mut state = self.state();
        if state.queue.is_empty() {
            drop(state);
            return self.play_songs(songs, 0);
        }
        let (songs, _) = state.playable(songs, 0);
        if songs.is_empty() {
            return;
        }
        let at = match (place, state.current) {
            (QueuePlace::Next, Some(current)) => current + 1,
            _ => state.queue.len(),
        };
        let moved = state.queue.insert(at, songs, None);
        state.following.reopen();
        state.requeued(moved);
        // With all of the queue played, it plays on from the songs added.
        if let Some(engine) = state.engine.as_ref().filter(|engine| engine.status().ended) {
            engine.jump(at);
        }
    }

    fn start_radio(&self, link: String) {
        similar::start_radio(&self.state, &mut self.state(), link);
    }

    fn take_notice(&self) -> Option<Notice> {
        self.state.borrow_mut().notice.take()
    }

    fn play_station(&self, station: &Station) {
        let mut state = self.state();
        state.engine = None;
        state.queue = Queue::default();
        state.following = Following::default();
        state.station = Some(station.clone());
        state.current = None;
        let engine = engine::for_station(station);
        state.start(engine, vec![radio::track(station)], (0, 0.0), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::next::playback::SoundPlayer;
    use crate::next::server::tests::fixture;

    fn song(id: &str) -> Child {
        Child {
            id: id.into(),
            title: id.into(),
            ..Child::default()
        }
    }

    fn state_with(ids: &[&str]) -> State {
        let mut state = State::new();
        state.queue = Queue::new(ids.iter().map(|id| song(id)).collect());
        state.current = Some(1);
        state
    }

    fn titles(state: &State) -> Vec<&str> {
        state.queue.songs().map(|song| song.id.as_str()).collect()
    }

    #[test]
    fn the_queue_is_due_for_the_server_at_a_new_song_a_pause_or_after_a_while_of_playing() {
        let mut state = State::new();
        assert!(state.queue_is_due((Some(0), false, 0.0)));
        state.saved = Some((Some(0), false, 10.0));
        assert!(!state.queue_is_due((Some(0), false, 11.0)));
        assert!(state.queue_is_due((Some(0), false, 10.0 + SAVE_EVERY)));
        assert!(state.queue_is_due((Some(1), false, 11.0)));
        assert!(state.queue_is_due((Some(0), true, 11.0)));
        state.saved = Some((Some(0), true, 10.0));
        assert!(!state.queue_is_due((Some(0), true, 500.0)));
    }

    #[test]
    fn a_waveform_is_scaled_to_the_songs_loudest_level() {
        assert_eq!(peaks_of(&[0.1, 0.4, 0.2]), [0.25, 1.0, 0.5]);
        assert!(peaks_of(&[0.0, 0.0]).is_empty());
    }

    #[test]
    fn a_song_taken_out_gives_its_place_to_the_next_that_stayed() {
        let mut state = state_with(&["a", "b", "c"]);
        let moved = state.queue.remove(1..2);
        state.requeued(moved);
        assert_eq!(titles(&state), ["a", "c"]);
        assert_eq!(state.current, Some(1));
    }

    #[test]
    fn a_queue_emptied_is_forgotten_and_the_server_is_to_be_told() {
        let mut state = state_with(&["a", "b"]);
        let moved = state.queue.remove(0..2);
        state.requeued(moved);
        assert_eq!(state.current, None);
        assert!(state.saved_is_stale);
    }

    #[test]
    fn a_queue_waiting_from_the_server_follows_the_songs_around_it() {
        let mut state = state_with(&["a", "b", "c"]);
        state.resume = Some((2, 30.0));
        let moved = state.queue.remove(0..1);
        state.requeued(moved);
        assert_eq!(state.resume, Some((1, 30.0)));
        assert_eq!(state.current, Some(1));
    }

    /// The whole way of a waveform, against a server that has them.
    #[test]
    #[ignore = "needs a display"]
    fn the_bar_gets_the_waveform_of_its_song_and_drops_it_for_the_simple_bar() {
        let (address, asked) = crate::loves::tests::serve(|line, _| {
            let body = if line.contains("getOpenSubsonicExtensions") {
                r#""openSubsonicExtensions":[{"name":"fonotecaWaveform","versions":[1]}]"#
            } else if line.contains("getWaveform") {
                r#""waveform":{"level":[0.2,0.8]}"#
            } else {
                r#""version":"1.16.1""#
            };
            (
                200,
                format!(r#"{{"subsonic-response":{{"status":"ok",{body}}}}}"#),
            )
        });
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let _window = crate::next::ui::AppWindow::new().unwrap();
        let slot = Slot::default();
        let player = ServerPlayer::new(slot.clone());
        let shown = Rc::new(RefCell::new(Vec::new()));
        let seen = shown.clone();
        slint::spawn_local(async move {
            let login = crate::Login::ApiKey("k".into());
            let session = Session::open(&address, login).await.expect("it answers");
            *slot.borrow_mut() = Some(Rc::new(session));
            {
                let mut state = player.state.borrow_mut();
                state.queue = Queue::new(vec![song("s1")]);
                state.current = Some(0);
                state.resume = Some((0, 0.0));
            }
            player.now();
            tokio::time::sleep(Duration::from_millis(500)).await;
            seen.borrow_mut().push(player.now().unwrap().peaks);
            let mut saved = prefs::load();
            saved.simple_seek_bar = true;
            prefs::save(&saved);
            player.settings_changed();
            seen.borrow_mut().push(player.now().unwrap().peaks);
            saved.simple_seek_bar = false;
            prefs::save(&saved);
            slint::quit_event_loop().unwrap();
        })
        .unwrap();
        slint::run_event_loop_until_quit().unwrap();
        assert_eq!(*shown.borrow(), [vec![0.25, 1.0], Vec::new()]);
        let asked = asked.lock().unwrap();
        let waveforms = asked.iter().filter(|line| line.contains("getWaveform"));
        assert_eq!(waveforms.count(), 1);
    }

    #[test]
    fn the_bar_shows_the_song_a_restored_queue_waits_at() {
        let album: opensubsonic::AlbumID3WithSongs = fixture("getAlbum.json", "album");
        let player = ServerPlayer::new(Slot::default());
        {
            let mut state = player.state.borrow_mut();
            state.queue = Queue::new(album.song);
            state.current = Some(1);
            state.resume = Some((1, 42.0));
        }
        let now = player.now().expect("a song waits");
        let state = player.state.borrow();
        let song = state.queue.get(1).expect("the album has two songs");
        assert_eq!(now.title, song.title);
        assert_eq!(now.elapsed, Duration::from_secs(42));
        assert_eq!(now.length, length_of(song));
        assert!(!now.is_playing);
    }
}
