//! Radio and auto play: queues songs that sound alike, by the old app's rules in `play::similar`.

use std::cell::RefCell;
use std::rc::Rc;

use opensubsonic::Child;

use crate::next::player::Notice;
use crate::next::server::player::State;
use crate::next::server::session::Session;
use crate::offline::Downloads;
use crate::play::similar::{
    Following, NOTHING_YET, RUN_OUT, SEARCHING, Seed, first_play_and_similar, not_fetched,
    similar_to,
};
use crate::prefs;
use crate::queue::Queue;

/// Replaces the queue with what `link` names and the songs like it. With none like it, the queue
/// stays as it is.
pub fn start_radio(shared: &Rc<RefCell<State>>, state: &mut State, link: String) {
    let Some(client) = state.client() else {
        return;
    };
    state.say(false, SEARCHING.into());
    let (session, shared) = (state.session.clone(), shared.clone());
    slint::spawn_local(async move {
        let mut found = first_play_and_similar(&client, &Downloads::load(), false, &link).await;
        if let (Some(session), Ok((first_play, similar))) = (&session, &mut found) {
            session.covers.keep_songs(first_play).await;
            session.covers.keep_songs(similar).await;
        }
        let mut state = shared.borrow_mut();
        // Signed out or in as another since it was asked.
        if !is_same_session(&state, &session) {
            return;
        }
        match found {
            Ok((first_play, similar)) => state.radio_arrived(first_play, similar),
            Err(error) => state.say(true, not_fetched(&error)),
        }
    })
    .expect("the event loop is running when a button is pressed");
}

fn is_same_session(state: &State, asked: &Option<Rc<Session>>) -> bool {
    match (&state.session, asked) {
        (Some(now), Some(then)) => Rc::ptr_eq(now, then),
        _ => false,
    }
}

impl State {
    pub fn say(&mut self, is_error: bool, text: String) {
        self.notice = Some(Notice { is_error, text });
    }

    fn radio_arrived(&mut self, first_play: Vec<Child>, similar: Vec<Child>) {
        let mut following = Following::radio(&first_play);
        let similar = following.fresh(similar);
        if similar.is_empty() {
            return self.say(false, NOTHING_YET.into());
        }
        // Unshuffled: the songs come in the order of their likeness.
        self.queue = Queue::from_page([first_play, similar].concat(), 0);
        self.following = following;
        self.say(false, "Radio started".into());
        self.begin((0, 0.0), false);
    }

    /// Asks for more songs like the last one queued when the radio runs low, or when auto play
    /// is on and the queue has played to its end.
    pub fn keep_going(&mut self, shared: &Rc<RefCell<State>>) {
        let Some(last) = self.start_asking() else {
            return;
        };
        let Some(client) = self.client() else {
            return;
        };
        let (session, shared) = (self.session.clone(), shared.clone());
        slint::spawn_local(async move {
            let mut found = similar_to(&client, &Seed::Song(last.id.clone())).await;
            if let (Some(session), Ok(songs)) = (&session, &mut found) {
                session.covers.keep_songs(songs).await;
            }
            top_up_arrived(&shared, &last, found);
        })
        .expect("the event loop is running while a song plays");
    }

    /// The last song queued, when it is time to ask for songs like it.
    fn start_asking(&mut self) -> Option<Child> {
        if self.engine.is_none() || self.station.is_some() || self.client().is_none() {
            return None;
        }
        let ahead = self
            .status
            .index
            .map_or(0, |at| self.queue.len().saturating_sub(at + 1));
        let ended = self.status.ended && self.status.stopped.is_none();
        // The setting is read from disk only once it could matter.
        if !self.following.wants_more(true, ahead, ended)
            || !self.following.radio && !prefs::load().auto_play()
        {
            return None;
        }
        let last = self.queue.songs().last()?.clone();
        self.following
            .heard
            .extend(self.queue.songs().map(|song| song.id.clone()));
        self.following.asking = true;
        Some(last)
    }
}

fn top_up_arrived(
    shared: &Rc<RefCell<State>>,
    asked_from: &Child,
    found: opensubsonic::Result<Vec<Child>>,
) {
    let mut state = shared.borrow_mut();
    state.following.asking = false;
    // Another queue, or more songs in this one, since: the answer is for a queue that is gone.
    if state.queue.songs().last().map(|song| &song.id) != Some(&asked_from.id) {
        return;
    }
    let songs = match found {
        Ok(found) => state.following.fresh(found),
        Err(error) => {
            state.following.run_out = true;
            return state.say(true, not_fetched(&error));
        }
    };
    if songs.is_empty() {
        state.following.run_out = true;
        return state.say(false, RUN_OUT.into());
    }
    if !state.following.radio {
        let text = format!("Playing songs that sound like {}.", asked_from.title);
        state.say(false, text);
    }
    state.append(songs);
}

impl State {
    /// Puts `songs` at the end of the queue, playing on from them when all of it was played.
    pub fn append(&mut self, songs: Vec<Child>) {
        let at = self.queue.len();
        let moved = self.queue.insert(at, songs, None);
        self.requeued(moved);
        if let Some(engine) = self.engine.as_ref().filter(|engine| engine.status().ended) {
            engine.jump(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::Login;
    use crate::next::playback::QueuePlayer;
    use crate::next::player::Player;
    use crate::next::server::player::ServerPlayer;
    use crate::next::server::session::Slot;

    /// A server that answers every request with one song to start from and two like it.
    fn server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let body = r#"{"subsonic-response": {"status": "ok", "version": "1.16.1",
            "openSubsonic": true, "openSubsonicExtensions": [],
            "tokenInfo": {"username": "a"},
            "song": {"id": "s1", "title": "First", "isDir": false, "coverArt": "al-1"},
            "similarSongs": {"song": [
                {"id": "s2", "title": "Alike", "isDir": false, "coverArt": "al-2"}]},
            "similarSongs2": {"song": []}}}"#;
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let mut line = String::new();
                while stream.read_line(&mut line).unwrap_or(0) > 2 {
                    line.clear();
                }
                let _ = write!(
                    stream.get_mut(),
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        address
    }

    #[test]
    #[ignore = "needs a display"]
    fn a_radios_songs_are_queued_with_their_covers_as_files() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _runtime = runtime.enter();
        let session = runtime
            .block_on(Session::open(&server(), Login::ApiKey("radio".into())))
            .unwrap();
        let slot = Slot::default();
        *slot.borrow_mut() = Some(Rc::new(session));
        let player = ServerPlayer::new(slot);
        // The bar's look, which takes note of who is signed in.
        player.now();
        player.start_radio("song:s1".into());
        slint::Timer::single_shot(Duration::from_secs(2), || {
            slint::quit_event_loop().expect("the event loop is running");
        });
        slint::run_event_loop_until_quit().expect("the event loop runs");
        let mut covers = Vec::new();
        player.read_queue(&mut |queue, _| {
            covers = queue
                .songs()
                .filter_map(|song| song.cover_art.clone())
                .collect();
        });
        assert_eq!(covers.len(), 2, "both songs are queued: {covers:?}");
        assert!(covers.iter().all(|cover| Path::new(cover).is_absolute()));
    }
}
