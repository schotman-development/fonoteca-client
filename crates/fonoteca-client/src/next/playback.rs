//! What the playback screens ask of the player beyond the bars: the queue, the outputs, the signal
//! path and the volume.

use std::ops::Range;

use playback::Step;

use crate::queue::Queue;

/// A sound device the music can go to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Output {
    pub name: &'static str,
    /// The line under the name, empty when there is nothing to add.
    pub detail: &'static str,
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
}

pub trait SoundPlayer {
    fn outputs(&self) -> Vec<Output>;
    /// The place in `outputs` of the one that plays.
    fn current_output(&self) -> usize;
    fn pick_output(&self, index: usize);
    fn signal_path(&self) -> Vec<Step>;
    fn toggle_mute(&self);
}
