//! What the sound processing page shows of the settings, and what its selects and preset menu
//! offer and change.

use crate::eq_graph;
use crate::next::source::settings::SoundDevice;
use crate::next::view::settings::Offer;
use crate::prefs::{EqBand, Prefs};
use crate::sound::{NO_PRESET, band, decimal, links_line, number};
use crate::sound_presets;

/// In the order sound.rs takes them.
const HEADROOM: [&str; 8] = [
    "None",
    "−1 dB",
    "−2 dB",
    "−3 dB",
    "−4.5 dB",
    "−6 dB",
    "−9 dB",
    "−12 dB",
];
const CROSSFEED: [&str; 4] = ["Off", "Light", "Medium", "Strong"];
const UPSAMPLING: [&str; 2] = ["Off", "To the highest multiple of the file's rate"];
const FILTERS: [&str; 5] = ["Peak", "Low shelf", "High shelf", "Low pass", "High pass"];
/// Enough for the curve to look smooth at the widest the graph gets.
const CURVE_STEPS: usize = 64;
const UNSAVED_NOTE: &str = "Unsaved changes, lost when the sound device changes.";

fn entry(labels: &[&'static str], saved: i32) -> usize {
    usize::try_from(saved).unwrap_or(0).min(labels.len() - 1)
}

pub fn headroom_label(saved: &Prefs) -> &'static str {
    HEADROOM[entry(&HEADROOM, saved.sound.headroom)]
}

pub fn headroom_offer(saved: &Prefs) -> Offer {
    Offer {
        title: "Headroom",
        labels: HEADROOM.map(String::from).to_vec(),
        checked: Some(entry(&HEADROOM, saved.sound.headroom)),
    }
}

pub fn pick_headroom(row: usize, saved: &mut Prefs) {
    if row < HEADROOM.len() {
        saved.sound.headroom = row as i32;
    }
}

pub fn crossfeed_label(saved: &Prefs) -> &'static str {
    CROSSFEED[entry(&CROSSFEED, saved.sound.crossfeed)]
}

pub fn upsampling_label(saved: &Prefs) -> &'static str {
    UPSAMPLING[entry(&UPSAMPLING, saved.sound.upsampling)]
}

pub fn filter_label(band: &EqBand) -> &'static str {
    FILTERS[entry(&FILTERS, band.filter)]
}

/// A select of the page that opens a list; the headroom's is drawn by the screen itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Select {
    Preset,
    Crossfeed,
    Upsampling,
    /// The filter of the band at this row.
    Filter(usize),
}

pub fn offer(select: Select, saved: &Prefs) -> Offer {
    let fixed = |title, labels: &[&'static str], chosen| Offer {
        title,
        labels: labels.iter().map(|label| label.to_string()).collect(),
        checked: Some(entry(labels, chosen)),
    };
    match select {
        Select::Preset => {
            let names = saved.sound_presets.iter().map(|preset| preset.name.clone());
            let labels: Vec<String> = std::iter::once(NO_PRESET.to_owned()).chain(names).collect();
            let chosen = saved.sound_preset.as_deref().unwrap_or(NO_PRESET);
            Offer {
                title: "Preset",
                checked: labels.iter().position(|label| label == chosen),
                labels,
            }
        }
        Select::Crossfeed => fixed("Crossfeed", &CROSSFEED, saved.sound.crossfeed),
        Select::Upsampling => fixed("Upsampling", &UPSAMPLING, saved.sound.upsampling),
        Select::Filter(row) => {
            let chosen = saved.sound.eq.bands.get(row).map_or(0, |band| band.filter);
            fixed("Filter", &FILTERS, chosen)
        }
    }
}

/// Saves the `row`th entry of what `select` offers; a row it has not got changes nothing.
pub fn pick(select: Select, row: usize, saved: &mut Prefs) {
    if row >= offer(select, saved).labels.len() {
        return;
    }
    match select {
        Select::Preset => {
            // The first entry is no preset.
            let name = row
                .checked_sub(1)
                .and_then(|index| saved.sound_presets.get(index))
                .map(|preset| preset.name.clone());
            sound_presets::choose(saved, name.as_deref());
        }
        Select::Crossfeed => saved.sound.crossfeed = row as i32,
        Select::Upsampling => saved.sound.upsampling = row as i32,
        Select::Filter(at) => {
            if let Some(band) = saved.sound.eq.bands.get_mut(at) {
                band.filter = row as i32;
            }
        }
    }
}

pub fn preset_name(saved: &Prefs) -> &str {
    saved.sound_preset.as_deref().unwrap_or(NO_PRESET)
}

/// The notes under the preset: whether it changed, and what it is linked to.
pub fn preset_notes(saved: &Prefs) -> [String; 2] {
    let unsaved = if sound_presets::unsaved(saved) {
        UNSAVED_NOTE
    } else {
        ""
    };
    let links = saved
        .sound_preset
        .as_deref()
        .map_or_else(String::new, |name| {
            let devices: Vec<&str> = sound_presets::linked(saved, name)
                .map(|(_, link)| link.device_name.as_str())
                .collect();
            links_line(&devices)
        });
    [unsaved.to_owned(), links]
}

#[derive(Clone, PartialEq, Debug)]
pub enum PresetAction {
    Save,
    SaveAs,
    Rename,
    Link(SoundDevice),
    /// Shows the devices it can be linked to.
    ChooseLink,
    /// Shows the devices it is linked to.
    ChooseUnlink,
    Unlink(String),
    Delete,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineKind {
    Plain,
    Submenu,
    Danger,
}

#[derive(PartialEq, Debug)]
pub struct MenuLine {
    pub label: String,
    pub icon: &'static str,
    pub kind: LineKind,
    pub action: PresetAction,
}

fn line(label: impl Into<String>, icon: &'static str, action: PresetAction) -> MenuLine {
    let kind = match action {
        PresetAction::ChooseLink | PresetAction::ChooseUnlink => LineKind::Submenu,
        PresetAction::Delete => LineKind::Danger,
        _ => LineKind::Plain,
    };
    MenuLine {
        label: label.into(),
        icon,
        kind,
        action,
    }
}

/// The devices the preset picked is not linked to, the one in use apart from the others.
fn linkable<'a>(
    saved: &Prefs,
    devices: &'a [SoundDevice],
) -> (Option<&'a SoundDevice>, Vec<&'a SoundDevice>) {
    let picked = saved.sound_preset.as_deref().unwrap_or_default();
    let in_use = saved
        .output_device
        .as_deref()
        .or_else(|| devices.first().map(|device| device.key.as_str()));
    let (here, others): (Vec<_>, Vec<_>) = devices
        .iter()
        .filter(|device| sound_presets::linked(saved, picked).all(|(key, _)| *key != device.key))
        .partition(|device| Some(device.key.as_str()) == in_use);
    (here.first().copied(), others)
}

/// The preset menu's lines.
pub fn preset_menu(saved: &Prefs, devices: &[SoundDevice]) -> Vec<MenuLine> {
    let save_as = line("Save as new preset", "plus", PresetAction::SaveAs);
    let Some(picked) = saved.sound_preset.as_deref() else {
        return vec![save_as];
    };
    let mut lines = Vec::new();
    if sound_presets::unsaved(saved) {
        lines.push(line("Save changes", "check", PresetAction::Save));
    }
    lines.push(save_as);
    lines.push(line("Rename preset", "edit", PresetAction::Rename));
    let (here, others) = linkable(saved, devices);
    if let Some(here) = here {
        let label = format!("Link to {}", here.name);
        lines.push(line(label, "loudspeaker", PresetAction::Link(here.clone())));
    }
    if !others.is_empty() {
        lines.push(line(
            "Link a device",
            "loudspeaker",
            PresetAction::ChooseLink,
        ));
    }
    if sound_presets::linked(saved, picked).next().is_some() {
        lines.push(line("Unlink a device", "x", PresetAction::ChooseUnlink));
    }
    lines.push(line("Delete preset", "trash", PresetAction::Delete));
    lines
}

/// The devices behind the menu's line that does `chooser`.
pub fn device_menu(
    chooser: &PresetAction,
    saved: &Prefs,
    devices: &[SoundDevice],
) -> Vec<MenuLine> {
    match chooser {
        PresetAction::ChooseLink => linkable(saved, devices)
            .1
            .into_iter()
            .map(|device| {
                line(
                    device.name.clone(),
                    "loudspeaker",
                    PresetAction::Link(device.clone()),
                )
            })
            .collect(),
        PresetAction::ChooseUnlink => {
            let picked = saved.sound_preset.as_deref().unwrap_or_default();
            sound_presets::linked(saved, picked)
                .map(|(key, link)| {
                    line(
                        link.device_name.clone(),
                        "x",
                        PresetAction::Unlink(key.clone()),
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Where a band's point is, held to the graph.
#[derive(PartialEq, Debug)]
pub struct Point {
    pub hertz: f32,
    pub gain: f32,
}

pub fn points(saved: &Prefs) -> Vec<Point> {
    saved
        .sound
        .eq
        .bands
        .iter()
        .map(|saved| {
            let (x, y) = eq_graph::point(&band(saved));
            Point {
                hertz: eq_graph::frequency_at(x) as f32,
                gain: eq_graph::gain_at(y) as f32,
            }
        })
        .collect()
}

/// The bands' total gain at evenly spaced places along the frequency axis, held to the graph.
pub fn curve(saved: &Prefs) -> Vec<f32> {
    let bands: Vec<_> = saved.sound.eq.bands.iter().map(band).collect();
    (0..=CURVE_STEPS)
        .map(|step| {
            let frequency = eq_graph::frequency_at(step as f64 / CURVE_STEPS as f64);
            let gain = eq_graph::total_response(&bands, frequency);
            eq_graph::gain_at(eq_graph::fraction_of_gain(gain)) as f32
        })
        .collect()
}

/// Moves the point of the band at `row` to a frequency and gain on the graph.
pub fn move_point(row: usize, hertz: f64, gain: f64, saved: &mut Prefs) {
    let Some(edited) = saved.sound.eq.bands.get_mut(row) else {
        return;
    };
    let moved = eq_graph::moved(
        &band(edited),
        eq_graph::fraction_of_frequency(hertz),
        eq_graph::fraction_of_gain(gain),
    );
    edited.frequency = moved.frequency;
    edited.gain = moved.gain;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BandNumber {
    Hertz,
    Gain,
    Q,
}

/// Saves a number typed for the band at `row`; what is not yet a number changes nothing.
pub fn type_band_number(row: usize, which: BandNumber, typed: &str, saved: &mut Prefs) {
    let (Some(edited), Some(value)) = (saved.sound.eq.bands.get_mut(row), number(typed)) else {
        return;
    };
    match which {
        BandNumber::Hertz => edited.frequency = value,
        BandNumber::Gain => edited.gain = value,
        BandNumber::Q => edited.q = value,
    }
}

/// The band at `row` in words, as under the graph.
pub fn band_words(row: usize, saved: &Prefs) -> String {
    let Some(picked) = saved.sound.eq.bands.get(row) else {
        return String::new();
    };
    let gain = if band(picked).filter.has_gain() {
        format!(", {} dB", decimal(picked.gain))
    } else {
        String::new()
    };
    format!(
        "Band {}: {}, {} Hz{gain}, Q {}",
        row + 1,
        filter_label(picked),
        decimal(picked.frequency),
        decimal(picked.q)
    )
}

/// The row picked once the band at `removed` is gone: the same band, or none when it was that one.
pub fn picked_after_removal(picked: Option<usize>, removed: usize) -> Option<usize> {
    match picked {
        Some(row) if row == removed => None,
        Some(row) if row > removed => Some(row - 1),
        picked => picked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices() -> Vec<SoundDevice> {
        ["speakers", "dac"]
            .map(|name| SoundDevice {
                key: name.into(),
                name: name.into(),
            })
            .to_vec()
    }

    fn labels(lines: &[MenuLine]) -> Vec<&str> {
        lines.iter().map(|line| line.label.as_str()).collect()
    }

    fn one_band() -> Prefs {
        let mut saved = Prefs::default();
        saved.sound.eq.bands.push(crate::sound::NEW_BAND);
        saved
    }

    #[test]
    fn the_preset_menu_offers_what_can_be_done_to_the_preset_picked() {
        let mut saved = Prefs::default();
        assert_eq!(
            labels(&preset_menu(&saved, &devices())),
            ["Save as new preset"]
        );
        sound_presets::save_as(&mut saved, "Desk");
        assert_eq!(
            labels(&preset_menu(&saved, &devices())),
            [
                "Save as new preset",
                "Rename preset",
                "Link to speakers",
                "Link a device",
                "Delete preset"
            ]
        );
        sound_presets::link(&mut saved, "speakers", "speakers");
        saved.sound.crossfeed = 1;
        assert_eq!(
            labels(&preset_menu(&saved, &devices())),
            [
                "Save changes",
                "Save as new preset",
                "Rename preset",
                "Link a device",
                "Unlink a device",
                "Delete preset"
            ]
        );
        let unlink = device_menu(&PresetAction::ChooseUnlink, &saved, &devices());
        assert_eq!(unlink[0].action, PresetAction::Unlink("speakers".into()));
        let link = device_menu(&PresetAction::ChooseLink, &saved, &devices());
        assert_eq!(labels(&link), ["dac"]);
        assert_eq!(
            preset_notes(&saved),
            [UNSAVED_NOTE.to_owned(), "Linked to speakers.".to_owned()]
        );
    }

    #[test]
    fn the_preset_select_starts_with_no_preset() {
        let mut saved = Prefs::default();
        saved.sound.headroom = 2;
        sound_presets::save_as(&mut saved, "Desk");
        assert_eq!(offer(Select::Preset, &saved).labels, [NO_PRESET, "Desk"]);
        pick(Select::Preset, 0, &mut saved);
        assert_eq!((preset_name(&saved), saved.sound.headroom), (NO_PRESET, 0));
        pick(Select::Preset, 1, &mut saved);
        assert_eq!(
            (preset_name(&saved), headroom_label(&saved)),
            ("Desk", "−2 dB")
        );
    }

    #[test]
    fn typed_and_dragged_numbers_reach_the_band() {
        let mut saved = one_band();
        type_band_number(0, BandNumber::Gain, "-", &mut saved);
        type_band_number(3, BandNumber::Gain, "4", &mut saved);
        assert_eq!(saved, one_band());
        type_band_number(0, BandNumber::Gain, "3,5", &mut saved);
        assert_eq!(band_words(0, &saved), "Band 1: Peak, 1000 Hz, 3.5 dB, Q 1");
        move_point(0, 200.4, 40.0, &mut saved);
        assert_eq!(band_words(0, &saved), "Band 1: Peak, 200 Hz, 15 dB, Q 1");
        pick(Select::Filter(0), 4, &mut saved);
        assert_eq!(band_words(0, &saved), "Band 1: High pass, 200 Hz, Q 1");
        assert_eq!(
            points(&saved)[0].gain,
            0.0,
            "a pass sits on the line of no gain"
        );
    }

    #[test]
    fn the_curve_is_flat_without_bands_and_stays_on_the_graph() {
        assert!(curve(&Prefs::default()).iter().all(|&gain| gain == 0.0));
        let mut saved = one_band();
        saved.sound.eq.bands[0].gain = 90.0;
        let curve = curve(&saved);
        assert_eq!(curve.len(), CURVE_STEPS + 1);
        assert_eq!(curve.iter().copied().fold(0.0, f32::max), 15.0);
    }

    #[test]
    fn the_picked_band_stays_picked_when_one_before_it_goes() {
        assert_eq!(picked_after_removal(Some(2), 0), Some(1));
        assert_eq!(picked_after_removal(Some(1), 1), None);
        assert_eq!(picked_after_removal(Some(0), 1), Some(0));
        assert_eq!(picked_after_removal(None, 0), None);
    }
}
