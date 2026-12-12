//! The listener's volume: what the slider's level means as a gain.

/// How far below full scale the slider's lowest step above silence is, in dB.
const RANGE_DB: f32 = 60.0;

/// The level the listener set and whether it is muted, as the signal path and
/// the controls know it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    /// 0.0 to 1.0, on the slider's scale (see [`gain_for`]).
    pub level: f32,
    pub muted: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Volume {
            level: 1.0,
            muted: false,
        }
    }
}

impl Volume {
    /// The factor the samples are multiplied by.
    pub fn gain(self) -> f32 {
        if self.muted {
            0.0
        } else {
            gain_for(self.level)
        }
    }

    /// The samples reach the device as they are.
    pub fn is_unchanged(self) -> bool {
        self.gain() == 1.0
    }

    /// What the signal path says of it, none while the samples go through as
    /// they are.
    pub fn note(self) -> Option<String> {
        if self.is_unchanged() {
            None
        } else if self.muted {
            Some("muted".to_owned())
        } else {
            Some(format!("volume {} %", self.percent()))
        }
    }

    /// The level in whole percent, as the slider shows it.
    pub fn percent(self) -> u8 {
        (self.level.clamp(0.0, 1.0) * 100.0).round() as u8
    }
}

/// The amplitude factor for a slider `level` from 0.0 to 1.0: silence at 0,
/// unity at 1, and in between a straight line in dB over [`RANGE_DB`], so
/// that the lower half of the slider is as usable as the upper.
pub fn gain_for(level: f32) -> f32 {
    if level.is_nan() || level <= 0.0 {
        return 0.0;
    }
    10f32.powf(-RANGE_DB * (1.0 - level.min(1.0)) / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(gain: f32) -> f32 {
        20.0 * gain.log10()
    }

    #[test]
    fn the_curve_is_silent_at_zero_and_unity_at_full() {
        assert_eq!(gain_for(0.0), 0.0);
        assert_eq!(gain_for(1.0), 1.0);
        assert_eq!(gain_for(f32::NAN), 0.0);
        assert_eq!(gain_for(-3.0), 0.0);
        assert_eq!(gain_for(7.0), 1.0);
    }

    #[test]
    fn the_curve_spans_sixty_decibels() {
        assert!((db(gain_for(0.5)) + 30.0).abs() < 0.001);
        assert!((db(gain_for(0.1)) + 54.0).abs() < 0.001);
        assert!((db(gain_for(0.01)) + 59.4).abs() < 0.001);
    }

    #[test]
    fn only_a_gain_of_exactly_one_leaves_the_samples_as_they_are() {
        for level in [0.9999, 0.99, 0.9, 0.6] {
            let volume = Volume {
                level,
                muted: false,
            };
            assert!(!volume.is_unchanged(), "{level}");
            assert!(volume.note().is_some(), "{level}");
        }
    }

    #[test]
    fn half_the_slider_is_half_the_range_in_decibels() {
        assert!((db(gain_for(0.5)) + RANGE_DB / 2.0).abs() < 0.001);
    }

    #[test]
    fn the_curve_only_rises() {
        let gains: Vec<f32> = (0..=100)
            .map(|step| gain_for(step as f32 / 100.0))
            .collect();
        assert!(gains.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn mute_is_no_gain_whatever_the_level() {
        let muted = Volume {
            level: 0.8,
            muted: true,
        };
        assert_eq!(muted.gain(), 0.0);
        assert!(!muted.is_unchanged());
        assert!(Volume::default().is_unchanged());
        assert_eq!(
            Volume {
                level: 0.604,
                muted: false
            }
            .percent(),
            60
        );
    }
}
