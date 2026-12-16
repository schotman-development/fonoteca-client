//! A motion cover on a screen: the looping picture an album has in place of its sleeve, played by
//! the old app's rules.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::{ComponentHandle, Image, Timer, TimerMode};

use crate::browse::Motion;
use crate::next::ctx::Ctx;
use crate::next::ui::AppWindow;

type Show = fn(&AppWindow, Image);

#[derive(Default)]
pub struct MotionCover {
    album: RefCell<Option<String>>,
    /// A new one for each album, so that holding and running again can't revive the last one's.
    timer: RefCell<Timer>,
    is_held: Cell<bool>,
}

impl MotionCover {
    /// Moves the cover of `album`, drawn `logical` pixels wide, through `show`, which gets an
    /// empty picture where the still cover is to be seen. The same album again goes on as it was.
    pub fn play(self: &Rc<Self>, ctx: &Ctx, album: Option<String>, logical: f32, show: Show) {
        if *self.album.borrow() == album {
            return;
        }
        *self.album.borrow_mut() = album.clone();
        *self.timer.borrow_mut() = Timer::default();
        let Some(ui) = ctx.ui() else { return };
        show(&ui, Image::default());
        let Some(album) = album else { return };
        let pixels = (logical * ui.window().scale_factor()).ceil() as u32;
        let (cover, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = ctx.source.album_motion(&album, pixels).await;
            // Another album, or none, since it was asked.
            if cover.album.borrow().as_ref() != Some(&album) {
                return;
            }
            let motion = answer.ok().flatten().and_then(Motion::new);
            if let (Some(motion), Some(ui)) = (motion, ctx.ui()) {
                cover.run(&ui, motion, show);
            }
        })
        .expect("the event loop is running while a screen is shown");
    }

    fn run(&self, ui: &AppWindow, mut motion: Motion, show: Show) {
        show(ui, motion.first.clone());
        let weak = ui.as_weak();
        let timer = self.timer.borrow();
        timer.start(TimerMode::Repeated, motion.interval, move || {
            if let (Some(ui), Some(frame)) = (weak.upgrade(), motion.next_frame()) {
                show(&ui, frame);
            }
        });
        if self.is_held.get() {
            timer.stop();
        }
    }

    /// Runs the cover, or holds it on the frame it is at, as while the song is paused.
    pub fn set_moving(&self, is_moving: bool) {
        if self.is_held.replace(!is_moving) != is_moving {
            return;
        }
        if is_moving {
            self.timer.borrow().restart();
        } else {
            self.timer.borrow().stop();
        }
    }
}
