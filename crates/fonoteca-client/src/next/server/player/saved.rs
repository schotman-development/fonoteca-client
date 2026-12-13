//! The queue kept on the server, for any app to carry on with, and the plays waiting for it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::next::server::player::State;
use crate::next::server::session::Session;
use crate::play::{
    INDEX_BASED_QUEUE, load_saved_queue, refuses_play_queues, remember_expanded_works,
};
use crate::prefs;
use crate::queue::Queue;
use crate::scrobble::Server;

type Shared = Rc<RefCell<State>>;

impl State {
    /// Takes the queue kept on the server the first time someone is seen signed in, waiting on
    /// the bar where it left off, and sends the plays that waited for the server.
    pub(super) fn restore_for_new_session(&mut self, shared: &Shared) {
        let Some(session) = self.session.clone() else {
            self.restored_for = None;
            return;
        };
        if self
            .restored_for
            .as_ref()
            .is_some_and(|client| Arc::ptr_eq(client, &session.client))
        {
            return;
        }
        self.restored_for = Some(session.client.clone());
        self.queue_is_refused = false;
        let sending = self.scrobbler.send_waiting(server_of(&session));
        slint::spawn_local(sending).expect("the event loop is running while songs play");
        restore(shared.clone(), session);
    }

    /// Tells the server that the queue is gone, once, when nothing is playing.
    pub(super) fn forget_saved_queue(&mut self, shared: &Shared) {
        if !std::mem::take(&mut self.saved_is_stale) {
            return;
        }
        save(self, shared, None, 0.0);
    }

    /// Sends the plays still waiting once more, and forgets them: their account is leaving.
    pub(super) fn forget_waiting_plays(&mut self, shared: &Shared) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let sending = self.scrobbler.send_last(server_of(&session));
        let shared = shared.clone();
        slint::spawn_local(async move {
            sending.await;
            if let Err(error) = shared.borrow_mut().scrobbler.forget(&session.account) {
                eprintln!("The plays waiting for the server weren't all forgotten: {error}");
            }
        })
        .expect("the event loop is running while songs play");
    }
}

fn server_of(session: &Session) -> Server {
    Server {
        client: session.client.clone(),
        account: session.account.clone(),
    }
}

/// Puts the queue kept on the server in place of what is queued, if nothing started meanwhile.
fn restore(shared: Shared, session: Rc<Session>) {
    slint::spawn_local(async move {
        let kept = match load_saved_queue(&session.client).await {
            Ok(Some(kept)) if !kept.entry.is_empty() => kept,
            Ok(_) => return,
            Err(error) if refuses_play_queues(&error) => {
                shared.borrow_mut().queue_is_refused = true;
                return;
            }
            Err(error) => {
                eprintln!("The queue kept on the server wasn't read: {error}");
                return;
            }
        };
        let mut songs = kept.entry;
        let covers = songs
            .iter_mut()
            .filter_map(|song| session.covers.localize(&mut song.cover_art))
            .collect::<Vec<_>>();
        session.covers.keep(covers).await;
        let mut state = shared.borrow_mut();
        let is_still_signed_in = state
            .session
            .as_ref()
            .is_some_and(|now| Rc::ptr_eq(now, &session));
        if !is_still_signed_in || state.engine.is_some() || !state.queue.is_empty() {
            return;
        }
        let index = kept.current.unwrap_or(0).min(songs.len() - 1);
        let seconds = kept.position.unwrap_or(0) as f64 / 1000.0;
        state.queue = Queue::new(songs);
        state.queue.expand_works(&prefs::load().expanded_works);
        state.resume = Some((index, seconds));
        state.current = Some(index);
    })
    .expect("the event loop is running while songs play");
}

/// Keeps the queue and where it is on the server, or clears the one kept there when `index` is
/// none and the queue is empty. A server that turned it down isn't asked again.
pub(super) fn save(state: &State, shared: &Shared, index: Option<usize>, seconds: f64) {
    let Some(client) = state.client().filter(|_| !state.queue_is_refused) else {
        return;
    };
    let current = match index.and_then(|index| state.queue.get(index).map(|song| (index, song))) {
        Some((index, song)) => Some((index, song.id.clone())),
        None if state.queue.is_empty() => None,
        // Nothing playing, as without a device, would lose where it was.
        None => return,
    };
    remember_expanded_works(&state.queue);
    let ids: Vec<String> = state.queue.songs().map(|song| song.id.clone()).collect();
    let position = current.is_some().then_some((seconds * 1000.0) as i64);
    let is_clearing = current.is_none();
    let shared = shared.clone();
    slint::spawn_local(async move {
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let saved = if client.supports(INDEX_BASED_QUEUE) {
            let index = current.map(|(index, _)| index);
            client.save_play_queue_by_index(&ids, index, position).await
        } else {
            let id = current.as_ref().map(|(_, id)| id.as_str());
            client.save_play_queue(&ids, id, position).await
        };
        // One lost on the way is made again with the next change. Only OpenSubsonic's servers
        // clear a queue, so turning that down says nothing of saving one.
        if let Err(error) = saved
            && !is_clearing
            && refuses_play_queues(&error)
        {
            shared.borrow_mut().queue_is_refused = true;
        }
    })
    .expect("the event loop is running while songs play");
}
