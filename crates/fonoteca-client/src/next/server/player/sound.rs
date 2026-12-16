//! Which sound device the engine plays on, how loud, and the signal path it reports.

use std::time::Instant;

use slint::TimerMode;

use network_output::Device;

use playback::{OutputDevice, OutputKind, Step, Volume};

use crate::network_outputs::{self, is_network};
use crate::next::playback::{Output, SoundPlayer};
use crate::next::server::player::{ServerPlayer, engine};
use crate::play::{DEVICE_CATCHES_UP, SYSTEM_DEFAULT_KEY};
use crate::{prefs, sound_presets, volume};

const UNLISTED_NAME: &str = "Default output";
const MUTED_LABEL: &str = "Muted";

pub struct Sound {
    devices: Vec<OutputDevice>,
    networks: network_outputs::Finder,
    /// The device on the network played to, only for as long as it is there.
    target: Option<Device>,
    chosen: usize,
    volume: Volume,
    is_listed: bool,
    /// What the device on the network last said its volume is, to see it moved on the device.
    device_volume: Option<Volume>,
    /// The key of the output the sound processing last followed.
    followed: Option<String>,
    /// When the slider or the mute button last changed the volume.
    changed_at: Option<Instant>,
}

impl Sound {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            networks: network_outputs::Finder::default(),
            target: None,
            chosen: 0,
            volume: volume::of_output(&prefs::load(), SYSTEM_DEFAULT_KEY),
            is_listed: false,
            device_volume: None,
            followed: None,
            changed_at: None,
        }
    }

    /// Looks for the devices the first time it is asked, which takes a moment.
    pub fn list_once(&mut self) {
        if !self.is_listed {
            self.list();
        }
    }

    /// The devices there are now, the one saved or else the system's marked as the choice, and
    /// the volume it was left at.
    fn list(&mut self) {
        self.devices = playback::devices();
        self.is_listed = true;
        self.devices.extend(listed_networks(
            self.networks.devices(),
            self.target.as_ref(),
        ));
        let saved = prefs::load().output_device;
        let system = playback::system_output(&self.devices);
        let position_of = |wanted: &Option<String>| {
            self.devices.iter().position(|device| {
                wanted
                    .as_ref()
                    .is_some_and(|id| *id == device.id || device.same_as.contains(id))
            })
        };
        let target = self.target.as_ref().map(network_outputs::output_id);
        self.chosen = position_of(&target)
            .or(position_of(&saved))
            .or(position_of(&system))
            .unwrap_or(0);
        self.volume = volume::of_output(&prefs::load(), self.key());
        self.follow_preset();
    }

    /// Has the sound processing follow the output as it becomes another, by the old app's rule:
    /// the preset linked to it, or no processing at all.
    fn follow_preset(&mut self) {
        let Some(key) = self.device().map(|device| device.key.clone()) else {
            return;
        };
        if self.followed.as_ref() == Some(&key) {
            return;
        }
        let mut saved = prefs::load();
        sound_presets::use_device(&mut saved, &key);
        prefs::save(&saved);
        self.followed = Some(key);
    }

    /// Looks for devices on the network, or goes on looking, as long as they are asked for.
    pub fn search_networks(&mut self) {
        self.networks.keep_searching(Instant::now());
    }

    /// Ends the search once nobody has asked for a while and no device is played to.
    pub fn watch_networks(&mut self) {
        self.networks.look(Instant::now(), self.target.is_some());
    }

    pub fn target(&self) -> Option<&Device> {
        self.target.as_ref()
    }

    /// Makes the output at `index` the one played on, with the volume it was left at. A sound
    /// device is kept as the choice. None for a device that went away since it was listed.
    fn choose(&mut self, index: usize) -> Option<Choice> {
        let device = self.devices.get(index)?.clone();
        let target = if is_network(&device.id) {
            let known = self
                .networks
                .devices()
                .into_iter()
                .chain(self.target.clone());
            let found = known
                .into_iter()
                .find(|found| network_outputs::output_id(found) == device.id);
            Some(found?)
        } else {
            None
        };
        let moves_network = self.target.is_some() || target.is_some();
        self.target = target;
        self.chosen = index;
        let mut saved = prefs::load();
        if !moves_network || self.target.is_none() {
            saved.output_device = Some(device.id.clone());
        }
        self.volume = volume::of_output(&saved, &device.key);
        self.device_volume = None;
        prefs::save(&saved);
        self.follow_preset();
        Some(Choice {
            id: device.id,
            needs_new_engine: moves_network,
        })
    }

    fn device(&self) -> Option<&OutputDevice> {
        self.devices.get(self.chosen)
    }

    /// What the volume of this output is kept under.
    fn key(&self) -> &str {
        self.device()
            .map_or(SYSTEM_DEFAULT_KEY, |device| &device.key)
    }

    pub fn volume(&self) -> Volume {
        self.volume
    }

    pub fn icon(&self) -> &'static str {
        self.device()
            .map_or("speaker", |device| kind_icon(device.kind))
    }

    pub fn label(&self) -> String {
        self.device()
            .map_or(UNLISTED_NAME, |device| &device.name)
            .to_owned()
    }

    pub fn volume_label(&self) -> String {
        if self.volume.muted {
            MUTED_LABEL.into()
        } else {
            format!("{}%", self.volume.percent())
        }
    }

    pub fn is_remote(&self) -> bool {
        is_network(self.key())
    }

    /// Follows a device on the network whose volume was moved on the device itself, by its
    /// remote or its knob, and keeps what it says.
    pub fn follow_device(&mut self, heard: Option<Volume>) {
        let Some(heard) = heard else { return };
        let before = self.device_volume.replace(heard);
        let is_catching_up = self
            .changed_at
            .is_some_and(|at| at.elapsed() < DEVICE_CATCHES_UP);
        if !is_catching_up && volume::moved_on_device(before, heard, self.volume) {
            self.set_volume(heard);
        }
    }

    /// Keeps `volume` as this output's.
    fn set_volume(&mut self, volume: Volume) {
        self.volume = volume;
        let mut saved = prefs::load();
        volume::keep(&mut saved, self.key(), volume);
        prefs::save(&saved);
    }
}

/// What a choice of output calls for.
struct Choice {
    id: String,
    needs_new_engine: bool,
}

/// The devices found on the network as outputs, and the one played to even when it is no longer
/// found, so that the choice stays where it is.
fn listed_networks(mut found: Vec<Device>, target: Option<&Device>) -> Vec<OutputDevice> {
    if let Some(target) = target.filter(|target| found.iter().all(|d| d.id != target.id)) {
        found.push(target.clone());
    }
    found.iter().map(network_outputs::output_device).collect()
}

/// The icon of an output's kind; one of no known kind gets the plain sound device.
fn kind_icon(kind: OutputKind) -> &'static str {
    match kind {
        OutputKind::Unknown => "speaker",
        OutputKind::Speaker => "loudspeaker",
        OutputKind::Headphones => "headphones",
        OutputKind::Headset => "headset",
        OutputKind::Bluetooth => "bluetooth",
        OutputKind::Usb => "usb",
        OutputKind::Hdmi => "display",
        OutputKind::Network(playback::NetworkProtocol::Cast) => "cast",
        OutputKind::Network(playback::NetworkProtocol::AirPlay) => "airplay",
    }
}

impl SoundPlayer for ServerPlayer {
    fn outputs(&self) -> Vec<Output> {
        let mut state = self.state();
        state.sound.search_networks();
        state.sound.list();
        state.apply_dsp();
        state
            .sound
            .devices
            .iter()
            .map(|device| Output {
                name: device.name.clone(),
                detail: device.detail.clone(),
                icon: kind_icon(device.kind),
            })
            .collect()
    }

    fn current_output(&self) -> usize {
        let mut state = self.state();
        state.sound.list_once();
        state.sound.chosen
    }

    fn pick_output(&self, index: usize) {
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(choice) = state.sound.choose(index) else {
            return;
        };
        let volume = state.sound.volume;
        state.apply_dsp();
        let Some(engine) = &state.engine else {
            return;
        };
        // Between sound devices the one engine moves; to or from a device on the network it is
        // another, which carries on from where the last was heard. A station stays where it is.
        if !choice.needs_new_engine || state.station.is_some() {
            engine.set_volume(volume);
            engine.set_device(Some(choice.id));
            return;
        }
        let heard = engine.status();
        engine.stop();
        let at = (heard.index.unwrap_or(0), heard.position);
        state.begin(at, heard.paused || heard.ended);
    }

    fn signal_path(&self) -> Vec<Step> {
        self.state().status.path.clone()
    }

    fn toggle_mute(&self) {
        self.change_volume(volume::mute_toggled);
    }

    fn set_volume(&self, percent: i32) {
        self.change_volume(|_| volume::moved_to(percent));
    }

    fn settings_changed(&self) {
        {
            let mut state = self.state();
            state.is_seek_bar_simple = prefs::load().simple_seek_bar;
            if let Some(engine) = &state.engine {
                engine.set_leveling(engine::leveling());
                engine.set_exclusive_devices(prefs::load().exclusive_devices);
            }
        }
        // Each new processing opens the track again where it is, so typing and dragging are
        // heard once they pause.
        let shared = self.state.clone();
        self.settle
            .start(TimerMode::SingleShot, crate::sound::SETTLE, move || {
                shared.borrow_mut().apply_dsp();
            });
    }
}

impl ServerPlayer {
    /// Changes the volume of the output chosen, keeps it for that output and has the engine
    /// use it.
    fn change_volume(&self, change: impl FnOnce(Volume) -> Volume) {
        let mut guard = self.state();
        let state = &mut *guard;
        let volume = change(state.sound.volume);
        state.sound.changed_at = Some(Instant::now());
        state.sound.set_volume(volume);
        if let Some(engine) = &state.engine {
            engine.set_volume(volume);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use network_output::Protocol;

    use super::*;
    use crate::next::server::player::State;

    fn kitchen() -> Device {
        Device {
            protocol: Protocol::Cast,
            id: "9f8e".into(),
            name: "Kitchen".into(),
            model: None,
            address: Ipv4Addr::LOCALHOST,
            port: 8009,
        }
    }

    #[test]
    fn a_new_output_takes_its_preset_and_the_engine_is_to_follow() {
        let mut state = State::new();
        state.sound.devices = listed_networks(vec![kitchen()], None);
        let key = state.sound.devices[0].key.clone();
        let mut saved = prefs::load();
        saved.sound.crossfeed = 2;
        sound_presets::save_as(&mut saved, "Kitchen");
        sound_presets::link(&mut saved, &key, "Kitchen");
        sound_presets::choose(&mut saved, None);
        prefs::save(&saved);
        state.apply_dsp();
        let plain = state.dsp.clone();

        state.sound.follow_preset();
        state.apply_dsp();
        assert_eq!(prefs::load().sound_preset.as_deref(), Some("Kitchen"));
        assert_ne!(state.dsp, plain, "the preset's crossfeed is to be heard");

        // The same output again leaves what was changed since.
        let mut saved = prefs::load();
        saved.sound.crossfeed = 0;
        prefs::save(&saved);
        state.sound.follow_preset();
        assert_eq!(prefs::load().sound.crossfeed, 0);
        sound_presets::delete(&mut saved);
        prefs::save(&saved);
    }

    #[test]
    fn the_device_played_to_stays_listed_after_the_search_loses_it() {
        let names = |listed: Vec<OutputDevice>| -> Vec<String> {
            listed.into_iter().map(|device| device.name).collect()
        };
        assert_eq!(
            names(listed_networks(Vec::new(), Some(&kitchen()))),
            ["Kitchen"]
        );
        assert_eq!(
            names(listed_networks(vec![kitchen()], Some(&kitchen()))),
            ["Kitchen"]
        );
        assert!(listed_networks(Vec::new(), None).is_empty());
    }
}
