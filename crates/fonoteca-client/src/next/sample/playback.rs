//! The sample player's queue, outputs and signal path, and the work its queue holds.

use std::ops::Range;
use std::path::PathBuf;

use opensubsonic::{Child, Movement, Work};
use playback::{Quality, Step};

use crate::next::playback::{Output, QueuePlayer, SoundPlayer};
use crate::next::sample::SamplePlayer;
use crate::queue::Queue;

/// Name, detail and icon of each output.
const OUTPUTS: [(&str, &str, &str); 4] = [
    ("Speakers", "Mixed by the system", "loudspeaker"),
    ("USB DAC", "Up to 192 kHz, 24 bit", "usb"),
    ("Headphones", "", "headphones"),
    ("Living room TV", "No higher than 48 kHz", "display"),
];
/// The one output that takes the sound as it is.
const UNTOUCHED_OUTPUT: usize = 1;
const FIRST_VOLUME: u8 = 60;
const MUTED_LABEL: &str = "Muted";

const WORK: &str = "Sonata in A minor";
const WORK_ID: &str = "sample-work";
const MOVEMENTS: [(&str, i64); 3] = [
    ("Allegro maestoso", 512),
    ("Andante cantabile", 431),
    ("Presto", 188),
];

/// What the sample player's sound settings are at.
#[derive(Clone, Copy, Default)]
pub struct Sound {
    output: usize,
    is_muted: bool,
    /// None until the slider is moved.
    percent: Option<u8>,
}

impl Sound {
    pub fn output(self) -> Output {
        let (name, detail, icon) = OUTPUTS[self.output];
        Output {
            name: name.into(),
            detail: detail.into(),
            icon,
        }
    }

    pub fn volume_percent(self) -> u8 {
        self.percent.unwrap_or(FIRST_VOLUME)
    }

    pub fn is_muted(self) -> bool {
        self.is_muted
    }

    pub fn volume_label(self) -> String {
        if self.is_muted {
            MUTED_LABEL.into()
        } else {
            format!("{}%", self.volume_percent())
        }
    }

    fn path(self) -> Vec<Step> {
        let step = |text: &str, quality| Step {
            text: text.into(),
            quality,
        };
        let mut path = vec![step("FLAC 44.1 kHz, 16 bit", Quality::Lossless)];
        if self.output != UNTOUCHED_OUTPUT {
            path.push(step("Volume leveling, -3.2 dB", Quality::Enhanced));
            path.push(step("Mixed by the system at 48 kHz", Quality::High));
        }
        path.push(step(OUTPUTS[self.output].0, Quality::Lossless));
        path
    }

    pub fn quality(self) -> Quality {
        self.path()
            .iter()
            .map(|step| step.quality)
            .min()
            .unwrap_or(Quality::Lossless)
    }
}

/// The movements of one work, which the queue keeps together.
pub fn work(cover: PathBuf) -> Vec<Child> {
    let count = MOVEMENTS.len() as i64;
    (1..)
        .zip(MOVEMENTS)
        .map(|(number, (name, seconds))| Child {
            id: format!("{WORK_ID}-{number}"),
            title: format!("{WORK}: {name}"),
            artist: Some("Ines Valcourt".into()),
            album: Some("Evening Sonatas".into()),
            album_id: Some(WORK_ID.into()),
            duration: Some(seconds),
            track: Some(number - 1),
            cover_art: Some(cover.display().to_string()),
            works: vec![Work {
                name: WORK.into(),
                music_brainz_id: None,
                composed: None,
            }],
            movements: vec![Movement {
                name: name.into(),
                number: Some(number),
                count: Some(count),
            }],
            ..Child::default()
        })
        .collect()
}

impl QueuePlayer for SamplePlayer {
    fn read_queue(&self, read: &mut dyn FnMut(&Queue, Option<usize>)) {
        let transport = self.catch_up();
        read(transport.queue(), transport.current_index());
    }

    fn jump_to(&self, at: usize) {
        self.catch_up().jump_to(at);
    }

    fn play_next(&self, picked: Vec<Range<usize>>) {
        self.catch_up().play_next(picked);
    }

    fn move_onto(&self, from: Range<usize>, onto: Range<usize>) {
        self.catch_up().move_onto(from, onto);
    }

    fn remove(&self, picked: Vec<Range<usize>>) {
        self.catch_up().remove(picked);
    }

    fn clear_others(&self) {
        self.catch_up().clear_others();
    }

    fn toggle_work(&self, key: u64) {
        self.catch_up().toggle_work(key);
    }

    fn toggle_loved(&self) {
        self.catch_up().toggle_loved();
    }

    fn remember_loved(&self, id: &str, loved: bool) {
        self.catch_up().remember_loved(id, loved);
    }

    fn remember_rating(&self, id: &str, stars: u8) {
        self.catch_up().remember_rating(id, stars);
    }
}

impl SoundPlayer for SamplePlayer {
    fn outputs(&self) -> Vec<Output> {
        (0..OUTPUTS.len())
            .map(|output| {
                Sound {
                    output,
                    ..Sound::default()
                }
                .output()
            })
            .collect()
    }

    fn current_output(&self) -> usize {
        self.sound.get().output
    }

    fn pick_output(&self, index: usize) {
        if index < OUTPUTS.len() {
            self.sound.set(Sound {
                output: index,
                ..self.sound.get()
            });
        }
    }

    fn signal_path(&self) -> Vec<Step> {
        self.sound.get().path()
    }

    fn set_volume(&self, percent: i32) {
        self.sound.set(Sound {
            percent: Some(percent.clamp(0, 100) as u8),
            is_muted: false,
            ..self.sound.get()
        });
    }

    fn settings_changed(&self) {}

    fn toggle_mute(&self) {
        let sound = self.sound.get();
        self.sound.set(Sound {
            is_muted: !sound.is_muted,
            ..sound
        });
    }
}
