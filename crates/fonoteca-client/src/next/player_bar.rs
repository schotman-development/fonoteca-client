//! The player bar and the mini player: what they show of the song playing and what their buttons do.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use playback::Quality;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel, Weak};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::tile::Covers;
use crate::next::player::{Now, Player, clock};
use crate::next::transport::Repeat;
use crate::next::ui::{
    AppWindow, Chrome, PlayingTrack, RepeatMode, Route, SharedChrome, SignalQuality,
};

/// Often enough for the seek bar to move smoothly.
const REFRESH_EVERY: Duration = Duration::from_millis(250);

pub struct PlayerBar {
    timer: Timer,
}

impl PlayerBar {
    pub fn new() -> Self {
        Self {
            timer: Timer::default(),
        }
    }
}

/// What is on screen, with what it was made from so an unchanged song is not sent again.
struct Bar {
    ui: Weak<AppWindow>,
    player: Rc<dyn Player>,
    covers: Covers,
    shown: RefCell<Option<Option<Now>>>,
}

impl Bar {
    /// Sets the chrome only when the player says something new: while paused nothing changes, so
    /// nothing on screen is asked to draw again.
    fn refresh(&self) {
        let now = self.player.now();
        if self.shown.borrow().as_ref() == Some(&now) {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Chrome>()
                .set_playing_track(self.playing_track(now.as_ref()));
            let shared = ui.global::<SharedChrome>();
            shared.set_shuffled(now.as_ref().is_some_and(|now| now.is_shuffled));
            shared.set_repeat(repeat_mode(
                now.as_ref().map_or(Repeat::Off, |now| now.repeat),
            ));
        }
        *self.shown.borrow_mut() = Some(now);
    }

    fn playing_track(&self, now: Option<&Now>) -> PlayingTrack {
        let Some(now) = now else {
            return PlayingTrack::default();
        };
        PlayingTrack {
            cover: self.covers.image(&now.cover),
            title: now.title.as_str().into(),
            artist: now.artist.as_str().into(),
            is_playing: now.is_playing,
            elapsed: clock(now.elapsed).into(),
            length: clock(now.length).into(),
            progress: now.progress(),
            peaks: ModelRc::new(VecModel::from(now.peaks.clone())),
            quality: signal_quality(now.quality),
            output_icon: now.output_icon.into(),
            output_label: now.output_label.as_str().into(),
            volume_label: now.volume_label.as_str().into(),
        }
    }
}

pub fn signal_quality(quality: Quality) -> SignalQuality {
    match quality {
        Quality::Lossless => SignalQuality::Lossless,
        Quality::Enhanced => SignalQuality::Enhanced,
        Quality::High => SignalQuality::HighQuality,
        Quality::Low => SignalQuality::LowQuality,
    }
}

pub fn repeat_mode(repeat: Repeat) -> RepeatMode {
    match repeat {
        Repeat::Off => RepeatMode::Off,
        Repeat::All => RepeatMode::All,
        Repeat::One => RepeatMode::One,
    }
}

impl Feature for PlayerBar {
    fn routes(&self) -> &'static [Route] {
        &[]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let bar = Rc::new(Bar {
            ui: ui.as_weak(),
            player: ctx.player.clone(),
            covers: Covers::default(),
            shown: RefCell::new(None),
        });
        let shared = ui.global::<SharedChrome>();
        let acts = |act: fn(&dyn Player)| {
            let bar = bar.clone();
            move || {
                act(bar.player.as_ref());
                bar.refresh();
            }
        };
        shared.on_play_pause(acts(|player| player.play_pause()));
        shared.on_previous(acts(|player| player.previous()));
        shared.on_next(acts(|player| player.next()));
        shared.on_shuffle_toggled(acts(|player| player.toggle_shuffle()));
        shared.on_repeat_cycled(acts(|player| player.cycle_repeat()));
        // The design draws no volume slider, so the button only mutes and unmutes.
        shared.on_volume_clicked(acts(|player| player.toggle_mute()));
        shared.on_seeked({
            let bar = bar.clone();
            move |fraction| {
                bar.player.seek(fraction);
                bar.refresh();
            }
        });
        bar.refresh();
        self.timer
            .start(TimerMode::Repeated, REFRESH_EVERY, move || bar.refresh());
    }
}
