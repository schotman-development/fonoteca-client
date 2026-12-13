//! The sound devices there are now, which looking for takes a moment, so a list that was found is
//! kept and looked for again behind the scenes once it is a few seconds old.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::network_outputs;
use crate::next::source::settings::SoundDevice;

const LIST_STAYS_FRESH: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct SoundDevices {
    found: Rc<RefCell<Vec<SoundDevice>>>,
    looked_at: Cell<Option<Instant>>,
}

impl SoundDevices {
    /// The first time it waits for the answer; after that the list is at hand at once.
    pub fn list(&self) -> Vec<SoundDevice> {
        match self.looked_at.get() {
            None => *self.found.borrow_mut() = look(),
            Some(at) if at.elapsed() > LIST_STAYS_FRESH => self.look_again(),
            Some(_) => {}
        }
        self.looked_at.set(Some(Instant::now()));
        self.found.borrow().clone()
    }

    fn look_again(&self) {
        let (found, looking) = (self.found.clone(), tokio::task::spawn_blocking(look));
        slint::spawn_local(async move {
            if let Ok(devices) = looking.await {
                *found.borrow_mut() = devices;
            }
        })
        .expect("the event loop is running while the settings are shown");
    }
}

/// The devices sound presets can be linked to: those of the system, not those on the network.
fn look() -> Vec<SoundDevice> {
    playback::devices()
        .into_iter()
        .filter(|device| !network_outputs::is_network(&device.key))
        .map(|device| SoundDevice {
            key: device.key,
            name: device.title,
        })
        .collect()
}
