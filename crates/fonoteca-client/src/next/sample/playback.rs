//! The sample player's queue, outputs and signal path, and the work its queue holds.

use std::ops::Range;
use std::path::PathBuf;

use opensubsonic::{Child, Movement, Work};
use playback::{Quality, Step};

use crate::next::playback::{Output, QueuePlayer, SoundPlayer};
use crate::next::sample::SamplePlayer;
use crate::queue::Queue;

const OUTPUTS: [Output; 4] = [
    Output {
        name: "Speakers",
        detail: "Mixed by the system",
        icon: "loudspeaker",
    },
    Output {
        name: "USB DAC",
        detail: "Up to 192 kHz, 24 bit",
        icon: "usb",
    },
    Output {
        name: "Headphones",
        detail: "",
        icon: "headphones",
    },
    Output {
        name: "Living room TV",
        detail: "No higher than 48 kHz",
        icon: "display",
    },
];
/// The one output that takes the sound as it is.
const UNTOUCHED_OUTPUT: usize = 1;
const VOLUME_LABEL: &str = "60%";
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
}

impl Sound {
    pub fn output(self) -> Output {
        OUTPUTS[self.output]
    }

    pub fn volume_label(self) -> &'static str {
        if self.is_muted {
            MUTED_LABEL
        } else {
            VOLUME_LABEL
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
        path.push(step(self.output().name, Quality::Lossless));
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
}

impl SoundPlayer for SamplePlayer {
    fn outputs(&self) -> Vec<Output> {
        OUTPUTS.to_vec()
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

    fn toggle_mute(&self) {
        let sound = self.sound.get();
        self.sound.set(Sound {
            is_muted: !sound.is_muted,
            ..sound
        });
    }
}
