//! Which sound device the engine plays on, how loud, and the signal path it reports.

use playback::{OutputDevice, OutputKind, Step, Volume};

use crate::next::playback::{Output, SoundPlayer};
use crate::next::server::player::ServerPlayer;
use crate::play::SYSTEM_DEFAULT_KEY;
use crate::{prefs, volume};

const UNLISTED_NAME: &str = "Default output";
const MUTED_LABEL: &str = "Muted";

pub struct Sound {
    devices: Vec<OutputDevice>,
    chosen: usize,
    volume: Volume,
    is_listed: bool,
}

impl Sound {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            chosen: 0,
            volume: volume::of_output(&prefs::load(), SYSTEM_DEFAULT_KEY),
            is_listed: false,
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
        let saved = prefs::load().output_device;
        let system = playback::system_output(&self.devices);
        let position_of = |wanted: &Option<String>| {
            self.devices.iter().position(|device| {
                wanted
                    .as_ref()
                    .is_some_and(|id| *id == device.id || device.same_as.contains(id))
            })
        };
        self.chosen = position_of(&saved).or(position_of(&system)).unwrap_or(0);
        self.volume = volume::of_output(&prefs::load(), self.key());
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

    /// Keeps `volume` as this output's.
    fn set_volume(&mut self, volume: Volume) {
        self.volume = volume;
        let mut saved = prefs::load();
        volume::keep(&mut saved, self.key(), volume);
        prefs::save(&saved);
    }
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
        state.sound.list();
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
        let Some(device) = state.sound.devices.get(index).cloned() else {
            return;
        };
        state.sound.chosen = index;
        let mut saved = prefs::load();
        saved.output_device = Some(device.id.clone());
        let volume = volume::of_output(&saved, &device.key);
        prefs::save(&saved);
        state.sound.volume = volume;
        if let Some(engine) = &state.engine {
            engine.set_volume(volume);
            engine.set_device(Some(device.id));
        }
    }

    fn signal_path(&self) -> Vec<Step> {
        self.state().status.path.clone()
    }

    fn toggle_mute(&self) {
        let mut guard = self.state();
        let state = &mut *guard;
        let volume = volume::mute_toggled(state.sound.volume);
        state.sound.set_volume(volume);
        if let Some(engine) = &state.engine {
            engine.set_volume(volume);
        }
    }
}
