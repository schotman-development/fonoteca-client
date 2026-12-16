//! macOS's media keys and Control Center, through the old app's two sides of them: `now_playing`
//! has the rules and `desktop_media` talks to the system. A station announces nothing: it has no
//! song in the queue.

use std::path::PathBuf;
use std::sync::Mutex;

use opensubsonic::Child;
use playback::Status;

use crate::desktop_media::SystemControls;
use crate::next::player::Player;
use crate::now_playing::{Action, Announcer, Command, Track, action};

use super::ServerPlayer;

/// Pressed on a thread of the system's, done at the player's next look.
static PRESSED: Mutex<Vec<Command>> = Mutex::new(Vec::new());

pub struct MediaKeys(Announcer<SystemControls>);

impl MediaKeys {
    pub fn listen() -> Self {
        crate::desktop_media::listen(|command| {
            if let Ok(mut pressed) = PRESSED.lock() {
                pressed.push(command);
            }
        });
        Self(Announcer::default())
    }

    /// `is_heard` says whether an engine has the song.
    pub fn tell(&mut self, song: Option<&Child>, is_heard: bool, status: &Status) {
        let Some(song) = song else {
            return self.0.clear();
        };
        let cover = song.cover_art.as_deref().map(PathBuf::from);
        let track = Track {
            title: song.title.clone(),
            artist: song.artist.clone().unwrap_or_default(),
            album: song.album.clone().unwrap_or_default(),
            duration: song.duration.unwrap_or(0) as f64,
            // The covers of `next` are files already, once fetched.
            cover: cover.filter(|path| path.exists()),
            live: false,
        };
        let is_playing = is_heard && !status.paused && !status.ended;
        self.0
            .announce(&song.id, &track, is_playing, status.position);
    }
}

/// Does what was pressed since the last look, as the bar's own controls do it.
pub fn obey(player: &ServerPlayer) {
    let pressed = match PRESSED.lock() {
        Ok(mut pressed) => std::mem::take(&mut *pressed),
        Err(_) => return,
    };
    for command in pressed {
        let Some(now) = player.now() else { return };
        match action(command, !now.is_playing) {
            Some(Action::TogglePause) => player.play_pause(),
            Some(Action::Next) => player.next(),
            Some(Action::Previous) => player.previous(),
            Some(Action::Seek(seconds)) if !now.length.is_zero() => {
                player.seek((seconds / now.length.as_secs_f64()) as f32)
            }
            Some(Action::Seek(_)) | None => {}
        }
    }
}
