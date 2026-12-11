//! What the settings pages say, and what their selects offer and change.

use crate::offline::LIMITS_GB;
use crate::prefs::{Prefs, StreamQuality};
use crate::quality::{BITRATES, within_lists};

const LEVELING: [&str; 3] = ["Off", "By track", "By album"];
/// In the order of quality.rs's formats; the first has no bitrate.
const FORMATS: [&str; 4] = ["Original", "MP3", "Opus", "AAC"];
const SAMPLE_PEAK_COUNT: usize = 120;
/// How far the songs on Appearance's seek bars have played.
pub const SAMPLE_PROGRESS: f32 = 0.4;

/// A select of the settings pages that opens a list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Select {
    Leveling,
    /// The desktop's one choice of format and bitrate together.
    Streaming,
    WifiFormat,
    WifiBitrate,
    MobileFormat,
    MobileBitrate,
    DownloadQuality,
    SizeLimit,
}

/// What an open select lists.
#[derive(PartialEq, Debug)]
pub struct Offer {
    pub title: &'static str,
    pub labels: Vec<String>,
    pub checked: Option<usize>,
}

pub fn offer(select: Select, saved: &Prefs) -> Offer {
    let of = |title, labels: Vec<String>, checked: usize| Offer {
        title,
        checked: (checked < labels.len()).then_some(checked),
        labels,
    };
    match select {
        Select::Leveling => of(
            "Volume leveling",
            LEVELING.map(String::from).to_vec(),
            held(saved.leveling, LEVELING.len()),
        ),
        Select::Streaming => combined_offer("Streaming", saved.wifi_quality),
        Select::DownloadQuality => combined_offer("Download quality", saved.download_quality),
        Select::WifiFormat => format_offer("Format on wifi", saved.wifi_quality),
        Select::MobileFormat => format_offer("Format on mobile data", saved.mobile_quality),
        Select::WifiBitrate => bitrate_offer("Bitrate on wifi", saved.wifi_quality),
        Select::MobileBitrate => bitrate_offer("Bitrate on mobile data", saved.mobile_quality),
        Select::SizeLimit => of(
            "Size limit",
            (0..LIMITS_GB.len()).map(limit_label).collect(),
            held(saved.download_limit, LIMITS_GB.len()),
        ),
    }
}

/// Saves the `row`th entry of what `select` offers; a row it has not got changes nothing.
pub fn pick(select: Select, row: usize, saved: &mut Prefs) {
    if row >= offer(select, saved).labels.len() {
        return;
    }
    let entry = row as i32;
    match select {
        Select::Leveling => saved.leveling = entry,
        Select::Streaming => saved.wifi_quality = combined()[row],
        Select::DownloadQuality => saved.download_quality = combined()[row],
        Select::WifiFormat => saved.wifi_quality.format = entry,
        Select::MobileFormat => saved.mobile_quality.format = entry,
        Select::WifiBitrate => saved.wifi_quality.bitrate = entry,
        Select::MobileBitrate => saved.mobile_quality.bitrate = entry,
        Select::SizeLimit => saved.download_limit = entry,
    }
}

fn held(entry: i32, count: usize) -> usize {
    usize::try_from(entry).unwrap_or(0).min(count - 1)
}

/// Every choice of format and bitrate: the original, then each format at each bitrate.
fn combined() -> Vec<StreamQuality> {
    let original = std::iter::once(StreamQuality::default());
    let converted = (1..FORMATS.len() as i32).flat_map(|format| {
        (0..BITRATES.len() as i32).map(move |bitrate| StreamQuality { format, bitrate })
    });
    original.chain(converted).collect()
}

fn combined_offer(title: &'static str, chosen: StreamQuality) -> Offer {
    let chosen = within_lists(chosen);
    Offer {
        title,
        labels: combined().into_iter().map(quality_label).collect(),
        // The original has no bitrate, whatever one is saved beside it.
        checked: combined()
            .iter()
            .position(|choice| quality_label(*choice) == quality_label(chosen)),
    }
}

fn format_offer(title: &'static str, chosen: StreamQuality) -> Offer {
    Offer {
        title,
        labels: FORMATS.map(String::from).to_vec(),
        checked: Some(within_lists(chosen).format as usize),
    }
}

fn bitrate_offer(title: &'static str, chosen: StreamQuality) -> Offer {
    Offer {
        title,
        labels: BITRATES.map(bitrate_text).to_vec(),
        checked: Some(within_lists(chosen).bitrate as usize),
    }
}

fn bitrate_text(kilobits: u32) -> String {
    format!("{kilobits} kbit/s")
}

pub fn leveling_label(saved: &Prefs) -> &'static str {
    LEVELING[held(saved.leveling, LEVELING.len())]
}

pub fn format_label(choice: StreamQuality) -> &'static str {
    FORMATS[within_lists(choice).format as usize]
}

/// Empty for the original, which has none.
pub fn bitrate_label(choice: StreamQuality) -> String {
    let choice = within_lists(choice);
    if choice.format == 0 {
        return String::new();
    }
    bitrate_text(BITRATES[choice.bitrate as usize])
}

pub fn quality_label(choice: StreamQuality) -> String {
    let bitrate = bitrate_label(choice);
    if bitrate.is_empty() {
        return format_label(choice).to_owned();
    }
    format!("{}, {bitrate}", format_label(choice))
}

pub fn limit_label(entry: usize) -> String {
    match LIMITS_GB[entry.min(LIMITS_GB.len() - 1)] {
        0 => "No limit".to_owned(),
        gigabytes => format!("{gigabytes} GB"),
    }
}

pub fn size_limit_label(saved: &Prefs) -> String {
    limit_label(held(saved.download_limit, LIMITS_GB.len()))
}

pub fn listenbrainz_status(user: Option<&str>) -> String {
    match user {
        Some(user) => format!("A token is set, for {user}. It stays when you sign out."),
        None => "No token is set.".to_owned(),
    }
}

/// A made-up waveform for Appearance to show the seek bars' looks with.
pub fn sample_peaks() -> Vec<f32> {
    (0..SAMPLE_PEAK_COUNT)
        .map(|step| 0.55 + 0.3 * (step as f32 * 0.23).sin() * (step as f32 * 0.05).cos())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_choice_of_streaming_sets_format_and_bitrate_together() {
        let mut saved = Prefs::default();
        let offered = offer(Select::Streaming, &saved);
        assert_eq!(offered.labels.len(), 1 + 3 * BITRATES.len());
        assert_eq!(offered.labels[..2], ["Original", "MP3, 320 kbit/s"]);
        assert_eq!(offered.checked, Some(0));
        let opus_128 = offered
            .labels
            .iter()
            .position(|label| label == "Opus, 128 kbit/s")
            .unwrap();
        pick(Select::Streaming, opus_128, &mut saved);
        assert_eq!(quality_label(saved.wifi_quality), "Opus, 128 kbit/s");
        assert_eq!(offer(Select::Streaming, &saved).checked, Some(opus_128));
        assert_eq!(quality_label(saved.download_quality), "Original");
    }

    #[test]
    fn the_original_has_no_bitrate_whatever_is_saved_beside_it() {
        let saved = Prefs {
            mobile_quality: StreamQuality {
                format: 0,
                bitrate: 4,
            },
            ..Prefs::default()
        };
        assert_eq!(bitrate_label(saved.mobile_quality), "");
        assert_eq!(quality_label(saved.mobile_quality), "Original");
    }

    #[test]
    fn a_pick_outside_the_list_changes_nothing_and_a_wild_entry_is_held() {
        let mut saved = Prefs::default();
        pick(Select::Leveling, 3, &mut saved);
        pick(Select::SizeLimit, usize::MAX, &mut saved);
        assert_eq!(saved, Prefs::default());
        saved.leveling = 40;
        saved.download_limit = -2;
        assert_eq!(leveling_label(&saved), "By album");
        assert_eq!(size_limit_label(&saved), "No limit");
        pick(Select::SizeLimit, 2, &mut saved);
        assert_eq!(size_limit_label(&saved), "5 GB");
    }
}
