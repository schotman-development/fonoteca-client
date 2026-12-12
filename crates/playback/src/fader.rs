//! Scaling the samples on their way to the device, and the ramp between two
//! gains. Pure: `output::fill` only hands it the bytes.

use cpal::SampleFormat;

use crate::volume::Volume;

/// How long a change of gain takes. Longer than a click lasts, shorter than
/// anything that would be heard as a fade.
const RAMP_SECONDS: f32 = 0.015;
/// The loudest a float sample goes; anything beyond is clipped.
const FLOAT_FULL_SCALE: f32 = 1.0;
const I24_MAX: f64 = 8_388_607.0;
const I24_MIN: f64 = -8_388_608.0;

/// Takes the gain from where it is to where it was told to go, a little each
/// frame, and scales the samples with it.
pub struct Fader {
    current: f32,
    target: f32,
    dither: Dither,
}

impl Default for Fader {
    fn default() -> Self {
        Fader {
            current: 1.0,
            target: 1.0,
            dither: Dither::default(),
        }
    }
}

impl Fader {
    /// Has the gain go to that of `volume`: over the ramp while sound is
    /// being heard, at once when it is not, so the first sound after a
    /// device change is already at its level.
    pub fn set(&mut self, volume: Volume, audible: bool) {
        self.target = volume.gain();
        if !audible {
            self.current = self.target;
        }
    }

    /// Scales the interleaved samples in `bytes`, as the device takes them.
    /// Left alone while the gain is 1, so bit-perfect output stays so.
    pub fn apply(&mut self, sample: SampleFormat, channels: usize, rate: u32, bytes: &mut [u8]) {
        if self.current == 1.0 && self.target == 1.0 {
            return;
        }
        let width = sample.sample_size();
        let step = 1.0 / (RAMP_SECONDS * rate as f32);
        for frame in bytes.chunks_exact_mut(width * channels) {
            self.advance(step);
            if self.current == 1.0 {
                continue;
            }
            for one in frame.chunks_exact_mut(width) {
                scale(sample, one, self.current, &mut self.dither);
            }
        }
    }

    /// The gain the samples are being scaled by now.
    #[cfg(test)]
    pub fn current(&self) -> f32 {
        self.current
    }

    /// One frame nearer the target, never past it.
    fn advance(&mut self, step: f32) {
        let gap = self.target - self.current;
        self.current = if gap.abs() <= step {
            self.target
        } else {
            self.current + step.copysign(gap)
        };
    }
}

/// Scales one sample of `format` by `gain`, in place. Integers are dithered
/// so that quiet passages stay smooth, and everything is clamped to the range
/// of its format. A format the player never opens is left as it is.
fn scale(format: SampleFormat, bytes: &mut [u8], gain: f32, dither: &mut Dither) {
    match format {
        SampleFormat::F32 => {
            let value = f32::from_ne_bytes(bytes.try_into().expect("four bytes"));
            let scaled = (value * gain).clamp(-FLOAT_FULL_SCALE, FLOAT_FULL_SCALE);
            bytes.copy_from_slice(&scaled.to_ne_bytes());
        }
        SampleFormat::I16 => {
            let value = f64::from(i16::from_ne_bytes(bytes.try_into().expect("two bytes")));
            let scaled = scale_integer(
                value,
                gain,
                dither,
                f64::from(i16::MIN),
                f64::from(i16::MAX),
            );
            bytes.copy_from_slice(&(scaled as i16).to_ne_bytes());
        }
        SampleFormat::I24 => {
            let value = f64::from(i32::from_ne_bytes(bytes.try_into().expect("four bytes")));
            let scaled = scale_integer(value, gain, dither, I24_MIN, I24_MAX);
            bytes.copy_from_slice(&(scaled as i32).to_ne_bytes());
        }
        SampleFormat::I32 => {
            let value = f64::from(i32::from_ne_bytes(bytes.try_into().expect("four bytes")));
            let scaled = scale_integer(
                value,
                gain,
                dither,
                f64::from(i32::MIN),
                f64::from(i32::MAX),
            );
            bytes.copy_from_slice(&(scaled as i32).to_ne_bytes());
        }
        _ => {}
    }
}

fn scale_integer(value: f64, gain: f32, dither: &mut Dither, min: f64, max: f64) -> f64 {
    // Dither would make silence noise, and keep a DAC that mutes on digital
    // zero from doing so.
    if gain == 0.0 {
        return 0.0;
    }
    (value * f64::from(gain) + dither.next())
        .round()
        .clamp(min, max)
}

/// Triangular noise of one step either way, from a small generator that
/// needs nothing from the system, so the audio callback never waits on it.
struct Dither(u32);

impl Default for Dither {
    fn default() -> Self {
        Dither(0x9E37_79B9)
    }
}

impl Dither {
    fn uniform(&mut self) -> f64 {
        // Marsaglia's xorshift32.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX)
    }

    /// In (-1, 1), most likely 0.
    fn next(&mut self) -> f64 {
        self.uniform() - self.uniform()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volume::gain_for;

    const MINUS_SIX_DB: f32 = 0.501_187_2;

    fn fader_at(gain: f32) -> Fader {
        let mut fader = Fader::default();
        fader.set(
            Volume {
                level: 1.0,
                muted: false,
            },
            false,
        );
        fader.target = gain;
        fader.current = gain;
        fader
    }

    fn i16s(bytes: &[u8]) -> Vec<i16> {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_ne_bytes(*b))
            .collect()
    }

    fn i32s(bytes: &[u8]) -> Vec<i32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| i32::from_ne_bytes(*b))
            .collect()
    }

    fn f32s(bytes: &[u8]) -> Vec<f32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_ne_bytes(*b))
            .collect()
    }

    fn bytes<const N: usize>(samples: impl IntoIterator<Item = [u8; N]>) -> Vec<u8> {
        samples.into_iter().flatten().collect()
    }

    #[test]
    fn full_volume_leaves_every_byte_as_it_was() {
        let original: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
        for sample in [
            SampleFormat::I16,
            SampleFormat::I24,
            SampleFormat::I32,
            SampleFormat::F32,
        ] {
            let mut played = original.clone();
            Fader::default().apply(sample, 2, 44_100, &mut played);
            assert_eq!(played, original);
        }
    }

    #[test]
    fn a_float_at_minus_six_db_is_half() {
        let mut played = bytes([0.8f32, -0.4].map(f32::to_ne_bytes));
        fader_at(MINUS_SIX_DB).apply(SampleFormat::F32, 2, 44_100, &mut played);
        let heard = f32s(&played);
        assert!((heard[0] - 0.8 * MINUS_SIX_DB).abs() < 1e-6);
        assert!((heard[1] + 0.4 * MINUS_SIX_DB).abs() < 1e-6);
    }

    #[test]
    fn integers_at_minus_six_db_are_within_a_step_of_half() {
        let exact = |value: i32| (f64::from(value) * f64::from(MINUS_SIX_DB)).round();
        let mut sixteen = bytes([20_000i16, -20_000].map(i16::to_ne_bytes));
        fader_at(MINUS_SIX_DB).apply(SampleFormat::I16, 2, 44_100, &mut sixteen);
        for (heard, original) in i16s(&sixteen).into_iter().zip([20_000, -20_000]) {
            let heard = f64::from(heard);
            assert!((heard - exact(original)).abs() <= 1.0, "{heard}");
        }
        for format in [SampleFormat::I24, SampleFormat::I32] {
            let originals = [4_000_000i32, -4_000_000];
            let mut played = bytes(originals.map(i32::to_ne_bytes));
            fader_at(MINUS_SIX_DB).apply(format, 2, 44_100, &mut played);
            for (heard, original) in i32s(&played).into_iter().zip(originals) {
                let heard = f64::from(heard);
                assert!((heard - exact(original)).abs() <= 1.0, "{heard}");
            }
        }
    }

    #[test]
    fn samples_stay_inside_the_range_of_their_format() {
        let mut sixteen = bytes([i16::MAX, i16::MIN].map(i16::to_ne_bytes));
        fader_at(0.9999).apply(SampleFormat::I16, 2, 44_100, &mut sixteen);
        let heard = i16s(&sixteen);
        assert!(heard[0] >= i16::MAX - 4 && heard[1] <= i16::MIN + 4);

        let mut floats = bytes([3.0f32, -3.0].map(f32::to_ne_bytes));
        fader_at(0.99).apply(SampleFormat::F32, 2, 44_100, &mut floats);
        let heard = f32s(&floats);
        assert_eq!(heard, [1.0, -1.0]);

        let mut twenty_four = bytes([8_388_607i32, -8_388_608].map(i32::to_ne_bytes));
        fader_at(0.9999).apply(SampleFormat::I24, 2, 44_100, &mut twenty_four);
        let heard = i32s(&twenty_four);
        assert!(heard[0] <= 8_388_607 && heard[1] >= -8_388_608);
    }

    #[test]
    fn a_scaled_sample_past_24_bits_is_held_at_full_scale() {
        // A gain over 1, which no volume gives: at 1 and below, dither never
        // rounds a 24 bit sample past its range. 16 and 32 bits would not
        // tell, as the cast back to the integer saturates by itself.
        for full_scale in [8_388_607i32, -8_388_608] {
            let mut sample = full_scale.to_ne_bytes();
            scale(SampleFormat::I24, &mut sample, 2.0, &mut Dither::default());
            assert_eq!(i32::from_ne_bytes(sample), full_scale);
        }
    }

    #[test]
    fn the_dither_has_no_bias_and_stays_inside_one_step() {
        let mut dither = Dither::default();
        let draws: Vec<f64> = (0..200_000).map(|_| dither.next()).collect();
        assert!(draws.iter().all(|draw| draw.abs() < 1.0));
        let mean = draws.iter().sum::<f64>() / draws.len() as f64;
        assert!(mean.abs() < 0.005, "mean {mean}");
        let spread = draws.iter().map(|draw| draw * draw).sum::<f64>() / draws.len() as f64;
        // Two uniforms differenced: variance 1/6, where one would be 1/12.
        assert!((spread - 1.0 / 6.0).abs() < 0.005, "variance {spread}");
    }

    #[test]
    fn a_ramp_up_to_full_volume_ends_with_the_samples_as_they_were() {
        let original: Vec<u8> = (0..4_000u32)
            .flat_map(|n| (((n * 37) % 20_000) as i16).to_ne_bytes())
            .collect();
        let mut fader = fader_at(0.2);
        fader.set(Volume::default(), true);
        let mut played = original.clone();
        fader.apply(SampleFormat::I16, 1, 44_100, &mut played);
        let (before, after) = (i16s(&original), i16s(&played));
        assert!(
            before[1..50].iter().zip(&after[1..50]).any(|(a, b)| a != b),
            "it ramps"
        );
        assert_eq!(fader.current(), 1.0);
        assert_eq!(
            before[3_000..],
            after[3_000..],
            "once at full it is left alone"
        );
    }

    #[test]
    fn a_gain_of_zero_is_digital_silence() {
        let mut played: Vec<u8> = (0..400u16).map(|n| (n * 7) as u8).collect();
        fader_at(0.0).apply(SampleFormat::I16, 2, 44_100, &mut played);
        assert!(played.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn silence_stays_silent_at_any_gain() {
        let mut played = vec![0u8; 400];
        fader_at(0.01).apply(SampleFormat::I16, 2, 44_100, &mut played);
        // Dither alone may move a zero by one step.
        assert!(i16s(&played).iter().all(|sample| sample.abs() <= 1));
    }

    #[test]
    fn a_change_reaches_its_target_within_the_ramp_and_not_beyond() {
        let rate = 44_100u32;
        let ramp_frames = (RAMP_SECONDS * rate as f32).ceil() as usize + 1;
        for (from, to) in [(1.0, 0.0), (0.0, 1.0), (0.3, 0.7), (0.7, 0.3)] {
            let mut fader = fader_at(from);
            fader.target = to;
            let mut seen = Vec::new();
            for _ in 0..ramp_frames + 10 {
                fader.advance(1.0 / (RAMP_SECONDS * rate as f32));
                seen.push(fader.current);
            }
            assert_eq!(seen[ramp_frames - 1], to, "{from} to {to}");
            let (low, high) = (from.min(to), from.max(to));
            assert!(seen.iter().all(|gain| (low..=high).contains(gain)));
        }
    }

    #[test]
    fn a_change_while_nothing_is_heard_is_at_once() {
        let mut fader = Fader::default();
        fader.set(
            Volume {
                level: 0.5,
                muted: false,
            },
            false,
        );
        assert_eq!(fader.current, gain_for(0.5));
        fader.set(
            Volume {
                level: 1.0,
                muted: false,
            },
            true,
        );
        assert_eq!(fader.current, gain_for(0.5));
        assert_eq!(fader.target, 1.0);
    }

    #[test]
    fn a_ramp_in_the_samples_does_not_jump() {
        let mut fader = fader_at(1.0);
        fader.set(
            Volume {
                level: 0.0,
                muted: true,
            },
            true,
        );
        let mut played = bytes((0..2_000).map(|_| 10_000i16.to_ne_bytes()));
        fader.apply(SampleFormat::I16, 1, 44_100, &mut played);
        let heard: Vec<i32> = i16s(&played).into_iter().map(i32::from).collect();
        let largest_jump = heard
            .windows(2)
            .map(|pair| (pair[0] - pair[1]).abs())
            .max()
            .unwrap();
        assert!(largest_jump < 100, "{largest_jump}");
        assert!(heard[1_999].abs() <= 1);
    }
}
