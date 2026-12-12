//! The volume each output remembers, and what the slider and the mute
//! button do to it. Pure: `play` reads and writes the prefs and tells the
//! player.

use playback::Volume;

use crate::network_outputs::is_network;
use crate::prefs::{Prefs, SavedVolume};

const FULL_PERCENT: u8 = 100;
/// Where a device on the network starts the first time: a receiver keeps no
/// level of its own for the app, and may be a TV or a party speaker.
const FIRST_NETWORK_PERCENT: u8 = 50;

/// The volume of the output with this `key`: as it was left, or the first
/// time full for a sound device and half for a device on the network.
pub fn of_output(prefs: &Prefs, key: &str) -> Volume {
    match prefs.volumes.get(key) {
        Some(saved) => Volume {
            level: level_of(saved.percent),
            muted: saved.muted,
        },
        None => Volume {
            level: level_of(if is_network(key) {
                FIRST_NETWORK_PERCENT
            } else {
                FULL_PERCENT
            }),
            muted: false,
        },
    }
}

/// Keeps `volume` as the output `key`'s.
pub fn keep(prefs: &mut Prefs, key: &str, volume: Volume) {
    let saved = SavedVolume {
        percent: volume.percent(),
        muted: volume.muted,
    };
    prefs.volumes.insert(key.to_owned(), saved);
}

/// The slider moved to `percent`: moving it ends a mute.
pub fn moved_to(percent: i32) -> Volume {
    let percent = percent.clamp(0, i32::from(FULL_PERCENT)) as u8;
    Volume {
        level: level_of(percent),
        muted: false,
    }
}

/// The mute button pressed.
pub fn mute_toggled(volume: Volume) -> Volume {
    Volume {
        muted: !volume.muted,
        ..volume
    }
}

/// Whether the listener moved a device's volume on the device itself: it
/// says something other than it said before, and other than what the slider
/// shows. What it says first is only where it was left, and what it still
/// says right after the slider moved is the old.
pub fn moved_on_device(before: Option<Volume>, heard: Volume, shown: Volume) -> bool {
    let same = |a: Volume, b: Volume| a.percent() == b.percent() && a.muted == b.muted;
    before.is_some_and(|before| !same(before, heard)) && !same(heard, shown)
}

fn level_of(percent: u8) -> f32 {
    f32::from(percent) / f32::from(FULL_PERCENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEAKER: &str = "alsa:default";
    const CAST: &str = "network:cast:9f8e";

    #[test]
    fn a_device_is_followed_only_when_it_says_something_new_that_the_slider_does_not_show() {
        let at = |percent: u8, muted: bool| Volume {
            level: f32::from(percent) / 100.0,
            muted,
        };
        let shown = at(40, false);
        assert!(
            !moved_on_device(None, at(70, false), shown),
            "its first word"
        );
        assert!(
            !moved_on_device(Some(at(70, false)), at(70, false), shown),
            "the old, still"
        );
        assert!(
            moved_on_device(Some(at(40, false)), at(25, false), shown),
            "its knob"
        );
        assert!(
            moved_on_device(Some(at(40, false)), at(40, true), shown),
            "its mute"
        );
        assert!(
            !moved_on_device(Some(at(70, false)), at(40, false), shown),
            "what was asked"
        );
    }

    #[test]
    fn an_output_starts_full_or_half_on_the_network_the_first_time() {
        let prefs = Prefs::default();
        assert_eq!(of_output(&prefs, SPEAKER), Volume::default());
        assert_eq!(
            of_output(&prefs, CAST),
            Volume {
                level: 0.5,
                muted: false
            }
        );
    }

    #[test]
    fn each_output_gets_back_the_volume_it_was_left_at() {
        let mut prefs = Prefs::default();
        keep(&mut prefs, SPEAKER, moved_to(40));
        keep(&mut prefs, CAST, mute_toggled(moved_to(70)));
        let read: Prefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(of_output(&read, SPEAKER), moved_to(40));
        assert_eq!(
            of_output(&read, CAST),
            Volume {
                level: 0.7,
                muted: true
            }
        );
        assert_eq!(of_output(&read, "alsa:other"), Volume::default());
    }

    #[test]
    fn moving_the_slider_unmutes_and_stays_in_range() {
        let muted = mute_toggled(moved_to(30));
        assert!(muted.muted && muted.percent() == 30);
        assert!(!moved_to(30).muted);
        assert_eq!(moved_to(-5).percent(), 0);
        assert_eq!(moved_to(500).percent(), 100);
        assert_eq!(mute_toggled(muted), moved_to(30));
    }
}
