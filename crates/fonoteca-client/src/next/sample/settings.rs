//! An invented account, server and settings, kept only while the app runs so that a sample run
//! never touches the preferences of the real app.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use opensubsonic::{ScanStatus, User};
use serde_json::{from_value, json};

use crate::next::sample::Sample;
use crate::next::source::Reply;
use crate::next::source::settings::{AccountInfo, SettingsSource, SoundDevice};
use crate::offline::{Item, Summary};
use crate::prefs::{DevicePreset, EqBand, Equalizer, Prefs, Sound, SoundPreset};

const DEVICES: [(&str, &str); 3] = [
    ("sample-speakers", "Speakers"),
    ("sample-dac", "USB DAC"),
    ("sample-headphones", "Headphones"),
];
/// The one account the sample server knows is this user's, at this address.
pub const SERVER_ADDRESS: &str = "https://music.example.org";
pub const USERNAME: &str = "sample";
const LIBRARY_ITEMS: i64 = 9_557;
/// How many items each look at a running scan finds scanned since the last.
const SCANNED_PER_LOOK: i64 = 4_000;
const BYTES_PER_SONG: u64 = 9 << 20;
/// Shorter tokens are the ones the sample ListenBrainz refuses.
const SHORTEST_TOKEN: usize = 8;

pub struct Kept {
    preferences: RefCell<Prefs>,
    scanned: Cell<Option<i64>>,
    listenbrainz_user: RefCell<Option<String>>,
}

impl Kept {
    /// Nothing connected yet, as before the first sign-in.
    pub fn unconnected() -> Self {
        Self {
            listenbrainz_user: RefCell::new(None),
            ..Self::default()
        }
    }
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            preferences: RefCell::new(sample_preferences()),
            scanned: Cell::new(None),
            listenbrainz_user: RefCell::new(Some("sample-listener".into())),
        }
    }
}

fn sample_preferences() -> Prefs {
    let band = |filter, frequency, gain, q| EqBand {
        filter,
        frequency,
        gain,
        q,
    };
    let headphones = Sound {
        headroom: 5,
        crossfeed: 1,
        eq_on: true,
        eq: Equalizer {
            preamp: -6.2,
            bands: vec![
                band(1, 105.0, 5.5, 0.7),
                band(0, 2_500.0, -3.1, 1.4),
                band(2, 10_000.0, -4.0, 0.7),
            ],
        },
        ..Sound::default()
    };
    let linked = DevicePreset {
        device_name: DEVICES[2].1.into(),
        preset: "Headphones".into(),
    };
    Prefs {
        sound: headphones.clone(),
        sound_preset: Some("Headphones".into()),
        sound_presets: vec![SoundPreset {
            name: "Headphones".into(),
            sound: headphones,
        }],
        device_presets: [(DEVICES[2].0.to_owned(), linked)].into(),
        ..Prefs::default()
    }
}

impl SettingsSource for Sample {
    fn preferences(&self) -> Prefs {
        self.settings.preferences.borrow().clone()
    }

    fn keep_preferences(&self, preferences: &Prefs) {
        *self.settings.preferences.borrow_mut() = preferences.clone();
    }

    fn sound_devices(&self) -> Vec<SoundDevice> {
        DEVICES
            .iter()
            .map(|&(key, name)| SoundDevice {
                key: key.into(),
                name: name.into(),
            })
            .collect()
    }

    fn account(&self) -> Reply<'_, AccountInfo> {
        Box::pin(async {
            let user: User = from_value(json!({
                "username": USERNAME, "scrobblingEnabled": true, "adminRole": true,
                "settingsRole": true, "downloadRole": true, "uploadRole": false,
                "playlistRole": true, "coverArtRole": false, "commentRole": false,
                "podcastRole": false, "streamRole": true, "jukeboxRole": false,
                "shareRole": true, "videoConversionRole": false,
            }))
            .expect("a sample user has what a user needs");
            Ok(AccountInfo {
                server_name: "Sample server".into(),
                server_address: SERVER_ADDRESS.into(),
                user,
                listenbrainz_user: self.settings.listenbrainz_user.borrow().clone(),
                sign_in_kept: "Sample data: nothing is saved.".into(),
            })
        })
    }

    fn scan_status(&self) -> Reply<'_, ScanStatus> {
        Box::pin(async {
            let scanned = self.settings.scanned.get().map(|scanned| {
                let further = scanned + SCANNED_PER_LOOK;
                (further < LIBRARY_ITEMS).then_some(further)
            });
            self.settings.scanned.set(scanned.flatten());
            Ok(ScanStatus {
                scanning: self.settings.scanned.get().is_some(),
                count: Some(self.settings.scanned.get().unwrap_or(LIBRARY_ITEMS)),
            })
        })
    }

    fn start_scan(&self) -> Reply<'_, ScanStatus> {
        Box::pin(async {
            self.settings.scanned.set(Some(0));
            Ok(ScanStatus {
                scanning: true,
                count: Some(0),
            })
        })
    }

    fn download_summary(&self) -> Reply<'_, Summary> {
        Box::pin(async {
            let items = self.downloads.items();
            let songs = items
                .iter()
                .flat_map(Item::songs)
                .map(|song| song.id.as_str())
                .collect::<HashSet<_>>()
                .len();
            Ok(Summary {
                used: songs as u64 * BYTES_PER_SONG,
                songs,
                missing: 0,
                halted: None,
                originals_only: false,
                waiting_for_wifi: false,
            })
        })
    }

    fn connect_listenbrainz<'a>(&'a self, token: &'a str) -> Reply<'a, bool> {
        Box::pin(async move {
            let accepted = token.len() >= SHORTEST_TOKEN;
            if accepted {
                *self.settings.listenbrainz_user.borrow_mut() = Some("sample-listener".into());
            }
            Ok(accepted)
        })
    }

    fn forget_listenbrainz(&self) -> Reply<'_, ()> {
        Box::pin(async {
            *self.settings.listenbrainz_user.borrow_mut() = None;
            Ok(())
        })
    }

    fn change_password<'a>(&'a self, _password: &'a str) -> Reply<'a, String> {
        Box::pin(async { Ok("Sample data: no password was changed.".into()) })
    }
}
