//! What the playback screens ask of the player beyond the bars: the queue, the outputs, the signal
//! path and the volume.

use std::ops::Range;

use playback::Step;

use crate::queue::Queue;

/// A sound device the music can go to.
#[derive(Clone, PartialEq, Debug)]
pub struct Output {
    pub name: String,
    /// The line under the name, empty when there is nothing to add.
    pub detail: String,
    pub icon: &'static str,
}

pub trait QueuePlayer {
    /// Shows `read` the queue and the place of the current song in it.
    fn read_queue(&self, read: &mut dyn FnMut(&Queue, Option<usize>));
    fn jump_to(&self, at: usize);
    fn play_next(&self, picked: Vec<Range<usize>>);
    fn move_onto(&self, from: Range<usize>, onto: Range<usize>);
    fn remove(&self, picked: Vec<Range<usize>>);
    /// Takes out every song but the current one.
    fn clear_others(&self);
    fn toggle_work(&self, key: u64);
    /// Loves the current song, or takes the love back.
    fn toggle_loved(&self);
    /// Keeps a love or a rating given outside the queue on the queued copies of the song.
    fn remember_loved(&self, id: &str, loved: bool);
    fn remember_rating(&self, id: &str, stars: u8);
}

pub trait SoundPlayer {
    fn outputs(&self) -> Vec<Output>;
    /// The place in `outputs` of the one that plays.
    fn current_output(&self) -> usize;
    fn pick_output(&self, index: usize);
    fn signal_path(&self) -> Vec<Step>;
    fn toggle_mute(&self);
    /// Sets the output's volume from 0 to 100, which ends a mute.
    fn set_volume(&self, percent: i32);
    /// Takes up the sound processing, leveling and seek bar the settings now ask for.
    fn settings_changed(&self);
}
