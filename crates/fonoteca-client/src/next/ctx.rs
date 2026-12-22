//! What a callback needs to reach the rest of the app. Cheap to clone into every closure.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, Weak};

use crate::next::menu::Menus;
use crate::next::nav::Nav;
use crate::next::player::Player;
use crate::next::selection::Selection;
use crate::next::source::Source;
use crate::next::ui::{AppWindow, Chrome, ToastMeaning};

#[derive(Clone)]
pub struct Ctx {
    ui: Weak<AppWindow>,
    pub nav: Rc<Nav>,
    pub menus: Rc<Menus>,
    pub source: Rc<dyn Source>,
    pub player: Rc<dyn Player>,
    /// What the person picked, on every page.
    pub selection: Rc<RefCell<Selection>>,
}

impl Ctx {
    pub fn new(
        ui: &AppWindow,
        nav: Nav,
        source: impl Source + 'static,
        player: impl Player + 'static,
    ) -> Self {
        Self {
            ui: ui.as_weak(),
            nav: Rc::new(nav),
            menus: Rc::default(),
            source: Rc::new(source),
            player: Rc::new(player),
            selection: Rc::default(),
        }
    }

    /// None once the window is gone, as it can be when an answer arrives late.
    pub fn ui(&self) -> Option<AppWindow> {
        self.ui.upgrade()
    }

    /// Tells the person what went wrong, until they go to another screen.
    pub fn show_error(&self, message: &str) {
        self.show_toast(ToastMeaning::Error, message);
    }

    /// Tells the person what was done, until they go to another screen.
    pub fn show_done(&self, message: &str) {
        self.show_toast(ToastMeaning::Done, message);
    }

    fn show_toast(&self, meaning: ToastMeaning, message: &str) {
        let Some(ui) = self.ui() else {
            return;
        };
        let chrome = ui.global::<Chrome>();
        chrome.set_toast_meaning(meaning);
        chrome.set_toast_message(message.into());
    }
}
