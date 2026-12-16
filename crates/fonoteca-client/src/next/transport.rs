//! Which song of the queue is playing, how far into it, and what the transport buttons do.
//! No clock and no audio, so the caller says how much time has passed.

use std::ops::Range;
use std::time::Duration;

use opensubsonic::Child;

use crate::next::player::QueuePlace;
use crate::queue::{Moved, Queue};

/// Pressing Previous later than this into a song restarts it instead of going to the one before.
const RESTART_AFTER: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycled(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

pub struct Transport {
    queue: Queue,
    at: usize,
    position: Duration,
    playing: bool,
    repeat: Repeat,
}

impl Transport {
    pub fn new(songs: Vec<Child>) -> Self {
        Self {
            queue: Queue::new(songs),
            at: 0,
            position: Duration::ZERO,
            playing: false,
            repeat: Repeat::Off,
        }
    }

    /// `songs` already playing, from the one at `at`.
    pub fn playing_from(songs: Vec<Child>, at: usize) -> Self {
        let mut transport = Self::new(songs);
        transport.at = at;
        transport.play_pause();
        transport
    }

    pub fn current(&self) -> Option<&Child> {
        self.queue.get(self.at)
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// Where the current song is in the queue.
    pub fn current_index(&self) -> Option<usize> {
        self.current().map(|_| self.at)
    }

    pub fn jump_to(&mut self, at: usize) {
        if at < self.queue.len() {
            self.at = at;
            self.position = Duration::ZERO;
            self.playing = true;
        }
    }

    pub fn move_onto(&mut self, from: Range<usize>, onto: Range<usize>) {
        let moved = self.queue.move_onto(from, onto);
        self.follow(&moved);
    }

    /// Moves `picked` to play right after the current song, in the order they were in.
    pub fn play_next(&mut self, mut picked: Vec<Range<usize>>) {
        picked.sort_by_key(|songs| songs.start);
        // The last goes first, so that each one before it lands ahead of it.
        while let Some(songs) = picked.pop() {
            if songs.contains(&self.at) {
                continue;
            }
            let moved = self.queue.move_after(songs, self.at);
            self.follow(&moved);
            for other in &mut picked {
                if let Some(&Some(start)) = moved.get(other.start) {
                    *other = start..start + other.len();
                }
            }
        }
    }

    pub fn remove(&mut self, mut picked: Vec<Range<usize>>) {
        // From the end, so that the places before stay as they were.
        picked.sort_by_key(|songs| std::cmp::Reverse(songs.start));
        for songs in picked {
            let moved = self.queue.remove(songs);
            self.follow(&moved);
        }
    }

    /// Puts `songs` in right after the current song, or at the end of the queue.
    pub fn add(&mut self, songs: Vec<Child>, place: QueuePlace) {
        let at = match place {
            QueuePlace::Next => self.at + 1,
            QueuePlace::Last => self.queue.len(),
        };
        let moved = self.queue.insert(at, songs, None);
        self.follow(&moved);
    }

    /// Takes out every song but the current one.
    pub fn clear_others(&mut self) {
        let moved = self.queue.keep_only(self.at);
        self.follow(&moved);
    }

    pub fn toggle_work(&mut self, key: u64) {
        self.queue.toggle_work(key);
    }

    pub fn remember_loved(&mut self, id: &str, loved: bool) {
        self.queue.set_loved(id, loved);
    }

    pub fn remember_rating(&mut self, id: &str, stars: u8) {
        self.queue.set_rating(id, stars.into());
    }

    pub fn toggle_loved(&mut self) {
        let Some(song) = self.current() else { return };
        let (id, loved) = (song.id.clone(), song.starred.is_none());
        self.queue.set_loved(&id, loved);
    }

    /// Keeps to the current song through a change of the queue. A song taken out gives its place
    /// to the first after it that stayed; with none after it, the queue waits at its start.
    fn follow(&mut self, moved: &Moved) {
        if moved.get(self.at).copied().flatten().is_none() {
            self.position = Duration::ZERO;
        }
        match moved
            .get(self.at..)
            .into_iter()
            .flatten()
            .find_map(|&at| at)
        {
            Some(at) => self.at = at,
            None => {
                self.at = 0;
                self.playing = false;
            }
        }
    }

    pub fn position(&self) -> Duration {
        self.position
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn is_shuffled(&self) -> bool {
        self.queue.shuffled()
    }

    pub fn repeat(&self) -> Repeat {
        self.repeat
    }

    pub fn play_pause(&mut self) {
        self.playing = !self.playing && self.current().is_some();
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = self.repeat.cycled();
    }

    /// Goes to the next song, or stops after the last one unless the queue repeats.
    pub fn next(&mut self) {
        self.position = Duration::ZERO;
        if self.at + 1 < self.queue.len() {
            self.at += 1;
        } else if self.repeat == Repeat::All {
            self.at = 0;
        } else {
            self.playing = false;
        }
    }

    pub fn previous(&mut self) {
        if self.position > RESTART_AFTER || self.at == 0 {
            self.position = Duration::ZERO;
        } else {
            self.at -= 1;
            self.position = Duration::ZERO;
        }
    }

    /// `fraction` is from 0 to 1 of the song.
    pub fn seek(&mut self, fraction: f32) {
        if let Some(song) = self.current() {
            self.position = length_of(song).mul_f32(fraction.clamp(0.0, 1.0));
        }
    }

    /// Plays on for `elapsed`, moving through as many songs as that covers.
    pub fn advance(&mut self, elapsed: Duration) {
        if !self.playing {
            return;
        }
        self.position += elapsed;
        while let Some(length) = self.current().map(length_of) {
            // A song of unknown length never ends here, or repeating it would never return.
            if length.is_zero() || self.position < length {
                return;
            }
            let leftover = self.position - length;
            if self.repeat == Repeat::One {
                self.position = leftover;
                continue;
            }
            self.next();
            if !self.playing {
                return;
            }
            self.position = leftover;
        }
    }

    /// Shuffling keeps the song that is playing first; `seed` decides the order of the rest.
    pub fn set_shuffled(&mut self, shuffled: bool, seed: u64) {
        let moved = if shuffled {
            self.queue.shuffle(Some(self.at), seed)
        } else {
            self.queue.unshuffle()
        };
        if let Some(&Some(at)) = moved.get(self.at) {
            self.at = at;
        }
    }
}

/// How long `song` lasts, zero where the server doesn't say.
pub fn length_of(song: &Child) -> Duration {
    Duration::from_secs(
        song.duration
            .and_then(|s| u64::try_from(s).ok())
            .unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, seconds: i64) -> Child {
        Child {
            id: title.into(),
            title: title.into(),
            duration: Some(seconds),
            ..Child::default()
        }
    }

    fn transport() -> Transport {
        Transport::new(vec![song("a", 10), song("b", 10), song("c", 10)])
    }

    fn title(transport: &Transport) -> &str {
        &transport.current().unwrap().title
    }

    fn titles(transport: &Transport) -> Vec<&str> {
        transport.queue.songs().map(|song| &*song.title).collect()
    }

    #[test]
    fn songs_added_go_after_the_current_one_or_to_the_end_and_it_keeps_playing() {
        let mut transport = transport();
        transport.jump_to(1);
        transport.add(vec![song("x", 10)], QueuePlace::Next);
        transport.add(vec![song("y", 10)], QueuePlace::Last);
        assert_eq!(titles(&transport), ["a", "b", "x", "c", "y"]);
        assert_eq!(title(&transport), "b");
    }

    #[test]
    fn a_song_of_unknown_length_plays_on_even_when_repeated() {
        let mut transport = Transport::new(vec![song("a", 0), song("b", 10)]);
        transport.cycle_repeat();
        transport.cycle_repeat();
        transport.play_pause();
        transport.advance(Duration::from_secs(5));
        assert_eq!(title(&transport), "a");
        assert_eq!(transport.position(), Duration::from_secs(5));
    }

    #[test]
    fn time_only_passes_while_playing() {
        let mut transport = transport();
        transport.advance(Duration::from_secs(4));
        assert_eq!(transport.position(), Duration::ZERO);
        transport.play_pause();
        transport.advance(Duration::from_secs(4));
        assert_eq!(transport.position(), Duration::from_secs(4));
    }

    #[test]
    fn a_finished_song_leads_to_the_next_with_the_time_left_over() {
        let mut transport = transport();
        transport.play_pause();
        transport.advance(Duration::from_secs(25));
        assert_eq!(title(&transport), "c");
        assert_eq!(transport.position(), Duration::from_secs(5));
    }

    #[test]
    fn the_last_song_stops_unless_the_queue_repeats() {
        let mut transport = transport();
        transport.play_pause();
        transport.advance(Duration::from_secs(40));
        assert!(!transport.is_playing());
        assert_eq!(title(&transport), "c");

        let mut repeating = self::transport();
        repeating.cycle_repeat();
        repeating.play_pause();
        repeating.advance(Duration::from_secs(35));
        assert_eq!(title(&repeating), "a");
        assert_eq!(repeating.position(), Duration::from_secs(5));
    }

    #[test]
    fn repeating_one_song_starts_it_again() {
        let mut transport = transport();
        transport.cycle_repeat();
        transport.cycle_repeat();
        transport.play_pause();
        transport.advance(Duration::from_secs(12));
        assert_eq!(title(&transport), "a");
        assert_eq!(transport.position(), Duration::from_secs(2));
    }

    #[test]
    fn previous_restarts_a_song_that_has_played_a_while() {
        let mut transport = transport();
        transport.next();
        transport.seek(0.5);
        transport.previous();
        assert_eq!(
            (title(&transport), transport.position()),
            ("b", Duration::ZERO)
        );
        transport.previous();
        assert_eq!(title(&transport), "a");
        transport.previous();
        assert_eq!(title(&transport), "a");
    }

    #[test]
    fn seeking_stays_inside_the_song() {
        let mut transport = transport();
        transport.seek(7.0);
        assert_eq!(transport.position(), Duration::from_secs(10));
        transport.seek(-1.0);
        assert_eq!(transport.position(), Duration::ZERO);
    }

    #[test]
    fn shuffling_keeps_the_song_and_plays_every_song_once() {
        let mut transport = transport();
        transport.next();
        transport.set_shuffled(true, 42);
        assert_eq!(title(&transport), "b");
        let mut seen = titles(&transport);
        seen.sort();
        assert_eq!(seen, ["a", "b", "c"]);
        transport.set_shuffled(false, 0);
        assert_eq!(title(&transport), "b");
        assert_eq!(titles(&transport), ["a", "b", "c"]);
    }

    #[test]
    fn playing_from_a_song_starts_there_with_the_rest_after_it() {
        let mut transport = Transport::playing_from(vec![song("a", 10), song("b", 10)], 1);
        assert_eq!((title(&transport), transport.is_playing()), ("b", true));
        transport.previous();
        assert_eq!(title(&transport), "a");
        assert!(!Transport::playing_from(vec![song("a", 10)], 5).is_playing());
    }

    #[test]
    fn taking_out_the_current_song_goes_to_the_next_that_stayed() {
        let mut transport = transport();
        transport.play_pause();
        transport.remove(vec![0..1, 1..2]);
        assert_eq!((title(&transport), transport.is_playing()), ("c", true));
        let last_left = 0..1;
        transport.remove(vec![last_left]);
        assert!(transport.current().is_none());
        assert!(!transport.is_playing());
    }

    #[test]
    fn taking_out_the_last_song_playing_waits_at_the_start() {
        let mut transport = transport();
        transport.jump_to(2);
        let last = 2..3;
        transport.remove(vec![last]);
        assert_eq!((title(&transport), transport.is_playing()), ("a", false));
    }

    #[test]
    fn songs_played_next_keep_their_order_after_the_current_one() {
        let mut transport = Transport::new(["a", "b", "c", "d", "e"].map(|t| song(t, 10)).to_vec());
        transport.jump_to(1);
        transport.play_next(vec![4..5, 0..1, 1..2]);
        assert_eq!(titles(&transport), ["b", "a", "e", "c", "d"]);
        assert_eq!(title(&transport), "b");
    }

    #[test]
    fn clearing_keeps_only_the_current_song() {
        let mut transport = transport();
        transport.jump_to(1);
        transport.clear_others();
        assert_eq!(titles(&transport), ["b"]);
        assert_eq!(title(&transport), "b");
    }

    #[test]
    fn loving_marks_the_current_song_and_unmarks_it_again() {
        let mut transport = transport();
        transport.toggle_loved();
        assert!(transport.current().unwrap().starred.is_some());
        transport.toggle_loved();
        assert!(transport.current().unwrap().starred.is_none());
    }

    #[test]
    fn an_empty_queue_cannot_play() {
        let mut transport = Transport::new(Vec::new());
        transport.play_pause();
        assert!(!transport.is_playing());
        assert!(transport.current().is_none());
    }
}
