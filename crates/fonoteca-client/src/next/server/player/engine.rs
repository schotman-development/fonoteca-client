//! The audio engine of one queue: where it fetches from and what it is set to when it starts.

use std::sync::Arc;

use network_output::Device;
use opensubsonic::Client;
use playback::Volume;

use crate::active::Active;
use crate::offline::Downloads;
use crate::play::{LEVELING, cache, fetch, new_player};
use crate::radio::{self, Station};
use crate::{browse, network_outputs, prefs, sound};

/// The engine for songs of `client`, or of the downloads kept on this device.
pub fn for_songs(client: Arc<Client>, target: Option<&Device>) -> Result<Active, String> {
    let downloads = Downloads::load();
    downloads.set_offline(client.sign_in_failed());
    let fetch = fetch(client, downloads);
    let Some(device) = target else {
        return Ok(local(fetch));
    };
    network_outputs::player(device, fetch, cache())
        .map(Active::Network)
        .map_err(|problem| format!("{} can't be played to: {problem}", device.name))
}

pub fn for_station(station: &Station) -> Active {
    local(radio::fetch(
        station.stream.clone(),
        cache(),
        browse::USER_AGENT,
    ))
}

/// On the sound device and with the sound processing the settings pick.
fn local(fetch: playback::Fetch) -> Active {
    let player = new_player(prefs::load().output_device, fetch);
    player.set_dsp(sound::dsp());
    player.set_exclusive_devices(prefs::load().exclusive_devices);
    Active::Local(player)
}

pub fn leveling() -> playback::Leveling {
    LEVELING[prefs::load().leveling.clamp(0, 2) as usize]
}

/// What a new engine is set to before it plays.
pub fn set_up(engine: &Active, volume: Volume, repeat: playback::Repeat) {
    engine.set_volume(volume);
    engine.set_leveling(leveling());
    engine.set_repeat(repeat);
}
