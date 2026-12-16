//! What plays the music. The player bar and mini player ask a `Player` and never know whether it
//! is the audio engine or the sample one.

use std::path::PathBuf;
use std::time::Duration;

use opensubsonic::Child;
use playback::Quality;

use crate::next::playback::{QueuePlayer, SoundPlayer};
use crate::next::transport::Repeat;
use crate::radio::Station;

/// What the bars show of the song that is playing.
#[derive(Clone, PartialEq, Debug)]
pub struct Now {
    pub title: String,
    pub artist: String,
    pub cover: PathBuf,
    pub is_playing: bool,
    pub elapsed: Duration,
    pub length: Duration,
    pub peaks: Vec<f32>,
    pub is_shuffled: bool,
    pub repeat: Repeat,
    pub output_icon: &'static str,
    pub output_label: String,
    pub volume_label: String,
    pub volume_percent: u8,
    pub is_muted: bool,
    /// Whether the output is a device on the network.
    pub is_remote_output: bool,
    /// The worst step of the signal path.
    pub quality: Quality,
}

impl Now {
    /// How far into the song, from 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.length.is_zero() {
            return 0.0;
        }
        (self.elapsed.as_secs_f32() / self.length.as_secs_f32()).min(1.0)
    }
}

/// Something the player has to tell the person, as it happens outside any page.
#[derive(Clone, PartialEq, Debug)]
pub struct Notice {
    pub is_error: bool,
    pub text: String,
}

/// Where songs added to the queue go.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum QueuePlace {
    /// Right after the song that plays.
    Next,
    Last,
}

pub trait Player: QueuePlayer + SoundPlayer {
    /// None when nothing is queued.
    fn now(&self) -> Option<Now>;
    fn play_pause(&self);
    fn previous(&self);
    fn next(&self);
    /// `fraction` is from 0 to 1 of the song.
    fn seek(&self, fraction: f32);
    fn toggle_shuffle(&self);
    fn cycle_repeat(&self);
    /// Stops, and forgets the queue.
    fn clear(&self);
    /// Plays `songs` in place of the queue, starting with the one at `from`.
    fn play_songs(&self, songs: Vec<Child>, from: usize);
    /// Adds `songs` to the queue.
    fn add_songs(&self, songs: Vec<Child>, place: QueuePlace);
    /// Replaces the queue with what `link` names (`song:`, `album:` or `artist:` and an id) and
    /// the songs that sound like it.
    fn start_radio(&self, link: String);
    /// What there is to say since the last look.
    fn take_notice(&self) -> Option<Notice>;
    /// Plays a live radio station in place of the queue.
    fn play_station(&self, station: &Station);
}

/// A time as the bars write it: minutes and seconds, such as 3:05.
pub fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_reads_as_minutes_and_two_digit_seconds() {
        assert_eq!(clock(Duration::from_secs(5)), "0:05");
        assert_eq!(clock(Duration::from_secs(185)), "3:05");
        assert_eq!(clock(Duration::from_millis(59_999)), "0:59");
    }
}
