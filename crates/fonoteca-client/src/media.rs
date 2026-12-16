//! What plays, told to Android: a notification and the lock screen show it
//! with buttons, and the foreground service behind them keeps the app
//! playing with the screen off. Those buttons, a headset's and a watch's
//! come back as the bar's.

use std::sync::{Mutex, RwLock};

use jni::objects::{Global, JClass, JObject, JValue};
use jni::sys::{jdouble, jint};
use jni::{Env, JavaVM, NativeMethod, jni_sig, jni_str, native_method};
use slint::ComponentHandle;

use crate::AppWindow;
use crate::now_playing::{Command, NowPlaying, Track};

/// The activity, whose Java side runs the service, and the window the
/// buttons act on: those of the app's latest start. Android may start it
/// again in the same process, with a new activity, once the last one went.
pub(crate) static ACTIVITY: RwLock<Option<Global<JObject<'static>>>> = RwLock::new(None);
static WINDOW: Mutex<Option<slint::Weak<AppWindow>>> = Mutex::new(None);
/// What the rewritten UI does with a button, in place of the old window's.
static LISTENER: Mutex<Option<Box<dyn Fn(Command) + Send>>> = Mutex::new(None);

/// The buttons, numbered as PlaybackService.java numbers them.
const PLAY: jint = 0;
const PAUSE: jint = 1;
const NEXT: jint = 2;
const PREVIOUS: jint = 3;
const SEEK: jint = 4;

// jni 0.22's macro calls an atomic method that newer Rust renamed.
#[allow(deprecated)]
const COMMAND: NativeMethod = native_method! {
    static fn command(button: jint, seconds: jdouble),
};

/// Keeps the activity for later calls and hands MainActivity.command its
/// Rust side. Runs as the app starts.
pub fn init(env: &mut Env, activity: &JObject) -> jni::errors::Result<()> {
    let class = env.get_object_class(activity)?;
    // Safety: COMMAND's macro checked its function against its signature.
    unsafe { env.register_native_methods(&class, &[COMMAND])? };
    *ACTIVITY.write().unwrap() = Some(env.new_global_ref(activity)?);
    Ok(())
}

pub fn wire(ui: &AppWindow) {
    *WINDOW.lock().unwrap() = Some(ui.as_weak());
}

/// Has the buttons go to `on_command`, on the Java side's thread, as the
/// desktop's media keys do.
pub fn listen(on_command: impl Fn(Command) + Send + 'static) {
    *LISTENER.lock().unwrap() = Some(Box::new(on_command));
}

/// What the notification shows, told as the desktop's controls are.
#[derive(Default)]
pub struct SystemControls {
    /// Where the notification's own clock was last set, which it counts on from.
    last: std::cell::RefCell<Option<Shown>>,
}

struct Shown {
    track: Track,
    playing: bool,
    position: f64,
    at: std::time::Instant,
}

/// How far the player may be from where the notification counts before it is set again.
const DRIFT_ALLOWED: f64 = 2.0;

impl SystemControls {
    fn put(&self, track: &Track, playing: bool, position: f64) {
        show(
            &track.title,
            &track.artist,
            playing,
            track.duration,
            position,
        );
        *self.last.borrow_mut() = Some(Shown {
            track: track.clone(),
            playing,
            position,
            at: std::time::Instant::now(),
        });
    }
}

impl NowPlaying for SystemControls {
    fn show(&self, track: &Track, playing: bool, position: f64) {
        self.put(track, playing, position);
    }

    // Asked at every look of the player: only a change of state or a seek is worth a call.
    fn set_state(&self, playing: bool, position: f64) {
        let last = self.last.borrow();
        let Some(shown) = last.as_ref() else { return };
        let counted = if shown.playing {
            shown.position + shown.at.elapsed().as_secs_f64()
        } else {
            shown.position
        };
        if shown.playing != playing || (counted - position).abs() > DRIFT_ALLOWED {
            let track = shown.track.clone();
            drop(last);
            self.put(&track, playing, position);
        }
    }

    fn clear(&self) {
        *self.last.borrow_mut() = None;
        hide();
    }
}

/// Shows `title` by `artists` as playing or paused, `seconds` into
/// `duration`.
pub fn show(title: &str, artists: &str, playing: bool, duration: f64, seconds: f64) {
    call(|env, activity| {
        let (title, artists) = (env.new_string(title)?, env.new_string(artists)?);
        env.call_method(
            activity,
            jni_str!("showPlaying"),
            jni_sig!("(Ljava/lang/String;Ljava/lang/String;ZJJ)V"),
            &[
                JValue::Object(&title),
                JValue::Object(&artists),
                JValue::Bool(playing),
                JValue::Long((duration * 1000.0) as i64),
                JValue::Long((seconds * 1000.0) as i64),
            ],
        )?;
        Ok(())
    });
}

/// Takes the notification down and lets the app be stopped in the
/// background again.
pub fn hide() {
    call(|env, activity| {
        env.call_method(activity, jni_str!("hidePlaying"), jni_sig!("()V"), &[])?;
        Ok(())
    });
}

fn call(f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<()>) {
    let activity = ACTIVITY.read().unwrap();
    let (Some(activity), Ok(vm)) = (activity.as_ref(), JavaVM::singleton()) else {
        return;
    };
    // The notification is a convenience: playing goes on without it.
    if let Err(problem) = vm.attach_current_thread(|env| f(env, activity)) {
        eprintln!("Android's media controls: {problem}");
    }
}

/// A button pressed, on the Java side's thread.
fn command<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    button: jint,
    seconds: jdouble,
) -> jni::errors::Result<()> {
    if let Some(listener) = LISTENER.lock().unwrap().as_ref() {
        match button {
            PLAY => listener(Command::Play),
            PAUSE => listener(Command::Pause),
            NEXT => listener(Command::Next),
            PREVIOUS => listener(Command::Previous),
            SEEK => listener(Command::Seek(seconds)),
            _ => {}
        }
        return Ok(());
    }
    let Some(window) = WINDOW.lock().unwrap().clone() else {
        return Ok(());
    };
    let _ = window.upgrade_in_event_loop(move |ui| match button {
        // A headset's play while playing changes nothing.
        PLAY | PAUSE if ui.get_playing_paused() == (button == PLAY) => ui.invoke_toggle_pause(),
        NEXT => ui.invoke_next_track(),
        PREVIOUS => ui.invoke_previous_track(),
        SEEK => ui.invoke_seek(seconds as f32),
        _ => {}
    });
    Ok(())
}
