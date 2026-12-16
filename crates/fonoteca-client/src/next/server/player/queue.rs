//! The queue as the screens edit it: each change goes to the engine as the move it was.

use std::ops::Range;

use crate::next::playback::QueuePlayer;
use crate::next::server::loves;
use crate::next::server::player::ServerPlayer;
use crate::play::remember_expanded_works;
use crate::queue::Queue;

impl QueuePlayer for ServerPlayer {
    fn read_queue(&self, read: &mut dyn FnMut(&Queue, Option<usize>)) {
        self.tick();
        let state = self.state();
        read(&state.queue, state.current);
    }

    fn jump_to(&self, at: usize) {
        let mut guard = self.state();
        let state = &mut *guard;
        match &state.engine {
            Some(engine) if at < state.queue.len() => {
                engine.jump(at);
                state.current = Some(at);
            }
            Some(_) => {}
            None => state.begin((at, 0.0), false),
        }
    }

    fn play_next(&self, picked: Vec<Range<usize>>) {
        let mut state = self.state();
        let Some(current) = state.current else { return };
        let moved = state.queue.move_many_after(&picked, current);
        state.requeued(moved);
    }

    fn move_onto(&self, from: Range<usize>, onto: Range<usize>) {
        let mut state = self.state();
        let moved = state.queue.move_onto(from, onto);
        state.requeued(moved);
    }

    fn remove(&self, picked: Vec<Range<usize>>) {
        let mut state = self.state();
        let moved = state.queue.remove_many(&picked);
        state.requeued(moved);
    }

    fn clear_others(&self) {
        let mut state = self.state();
        let Some(current) = state.current else { return };
        let moved = state.queue.keep_only(current);
        state.requeued(moved);
    }

    fn toggle_work(&self, key: u64) {
        let mut state = self.state();
        state.queue.toggle_work(key);
        // Kept for the queue on the server to open the same works at the next start.
        remember_expanded_works(&state.queue);
    }

    fn toggle_loved(&self) {
        let mut state = self.state();
        let session = state.session.clone();
        let (Some(client), Some(song)) = (state.client(), state.current_song()) else {
            return;
        };
        let (id, is_loved) = (song.id.clone(), song.starred.is_none());
        state.queue.set_loved(&id, is_loved);
        slint::spawn_local(async move {
            let ids = [id.as_str()];
            let done = if is_loved {
                client.star(&ids, &[], &[]).await
            } else {
                client.unstar(&ids, &[], &[]).await
            };
            match done {
                Ok(()) => {
                    if let Some(session) = session {
                        loves::sync(session);
                    }
                }
                Err(error) => eprintln!("The song's love wasn't kept on the server: {error}"),
            }
        })
        .expect("the event loop is running while songs play");
    }

    fn remember_loved(&self, id: &str, loved: bool) {
        self.state().queue.set_loved(id, loved);
    }

    fn remember_rating(&self, id: &str, stars: u8) {
        self.state().queue.set_rating(id, stars.into());
    }
}
