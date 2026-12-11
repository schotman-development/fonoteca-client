//! Moving between screens: the history, the back and forward buttons, Escape, and the sidebar and
//! bottom bar of every screen.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::{Feature, Features};
use crate::next::history::History;
use crate::next::route::{Place, bottom_bar_destination, sidebar_destination, title, trail};
use crate::next::ui::{AppWindow, Chrome, OnboardingPage, Route, SharedChrome, Step};

pub struct Nav {
    history: RefCell<History<Place>>,
    features: Features,
}

impl Nav {
    pub fn new(features: Features, first: Place) -> Self {
        Self {
            history: RefCell::new(History::starting_at(first)),
            features,
        }
    }

    /// Shows the first place without going anywhere; the app itself arrives by signing in.
    #[cfg(test)]
    pub fn start(&self, ctx: &Ctx) {
        let first = self.history.borrow().current().clone();
        self.arrive(ctx, &first);
    }

    /// Goes to `place` with nothing to go back to, as after signing in.
    pub fn restart(&self, ctx: &Ctx, place: Place) {
        let from = self.history.borrow().current().clone();
        self.leave(ctx, &from);
        *self.history.borrow_mut() = History::starting_at(place.clone());
        self.arrive(ctx, &place);
    }

    pub fn open(&self, ctx: &Ctx, place: Place) {
        let from = self.history.borrow().current().clone();
        if self.history.borrow_mut().visit(place.clone()) {
            self.leave(ctx, &from);
            self.arrive(ctx, &place);
        }
    }

    /// Opens what the trail's step at `index` leads to, from the screen shown.
    pub fn open_crumb(&self, ctx: &Ctx, index: usize) {
        let current = self.history.borrow().current().route;
        let named = self
            .feature_of(current)
            .and_then(|feature| feature.crumb_place(index));
        let place = named.or_else(|| {
            let reached = trail(current).get(index).copied();
            reached.filter(|&route| route != current).map(Place::of)
        });
        if let Some(place) = place {
            self.open(ctx, place);
        }
    }

    pub fn back(&self, ctx: &Ctx) {
        self.move_through_history(ctx, |history| history.back());
    }

    pub fn forward(&self, ctx: &Ctx) {
        self.move_through_history(ctx, |history| history.forward());
    }

    /// Escape and the system's Back: closes the command list or a popup if one is open, otherwise
    /// goes back.
    pub fn step_back(&self, ctx: &Ctx) {
        if let Some(ui) = ctx.ui() {
            let shared = ui.global::<SharedChrome>();
            if shared.get_commands_open() {
                shared.invoke_query_cleared();
                return;
            }
            // The library behind a step of signing in is not there to go back through.
            if ui.global::<Chrome>().get_step() != Step::Done {
                ui.global::<OnboardingPage>().invoke_back();
                return;
            }
        }
        let route = self.history.borrow().current().route;
        let closed = self
            .feature_of(route)
            .is_some_and(|feature| feature.close_overlay(ctx, route));
        if !closed {
            self.back(ctx);
        }
    }

    fn move_through_history(
        &self,
        ctx: &Ctx,
        step: impl FnOnce(&mut History<Place>) -> Option<Place>,
    ) {
        let from = self.history.borrow().current().clone();
        let to = step(&mut self.history.borrow_mut());
        if let Some(to) = to {
            self.leave(ctx, &from);
            self.arrive(ctx, &to);
        }
    }

    fn leave(&self, ctx: &Ctx, from: &Place) {
        if let Some(feature) = self.feature_of(from.route) {
            feature.leave(ctx, from.route);
        }
    }

    fn arrive(&self, ctx: &Ctx, place: &Place) {
        let Some(ui) = ctx.ui() else {
            return;
        };
        let chrome = ui.global::<Chrome>();
        let history = self.history.borrow();
        chrome.set_route(place.route);
        chrome.set_subject(place.subject.clone().unwrap_or_default().into());
        chrome.set_can_go_back(history.can_go_back());
        chrome.set_can_go_forward(history.can_go_forward());
        chrome.set_toast_message("".into());
        drop(history);
        let crumbs: Vec<_> = trail(place.route)
            .into_iter()
            .map(|route| title(route).into())
            .collect();
        let shared = ui.global::<SharedChrome>();
        shared.set_crumbs(ModelRc::new(VecModel::from(crumbs)));
        shared.set_commands_open(false);
        if let Some(feature) = self.feature_of(place.route) {
            feature.enter(ctx, place);
        }
    }

    fn feature_of(&self, route: Route) -> Option<&Rc<dyn Feature>> {
        self.features
            .iter()
            .find(|feature| feature.routes().contains(&route))
    }
}

/// Connects the callbacks every screen shares through `Chrome` and `SharedChrome`.
pub fn wire(ctx: &Ctx, ui: &AppWindow) {
    let chrome = ui.global::<Chrome>();
    let opens = |route: Route| {
        let ctx = ctx.clone();
        move || ctx.nav.open(&ctx, Place::of(route))
    };
    chrome.on_escape({
        let ctx = ctx.clone();
        move || ctx.nav.step_back(&ctx)
    });
    let shared = ui.global::<SharedChrome>();
    shared.on_back({
        let ctx = ctx.clone();
        move || ctx.nav.back(&ctx)
    });
    shared.on_forward({
        let ctx = ctx.clone();
        move || ctx.nav.forward(&ctx)
    });
    shared.on_settings(opens(Route::Settings));
    shared.on_account(opens(Route::Account));
    shared.on_search(opens(Route::Search));
    shared.on_playlists_more(opens(Route::Playlists));
    shared.on_root_clicked(opens(Route::Home));
    shared.on_player_opened(opens(Route::NowPlaying));
    shared.on_queue_clicked(opens(Route::Queue));
    shared.on_output_clicked(opens(Route::OutputDevices));
    shared.on_signal_path_clicked(opens(Route::SignalPath));
    shared.on_crumb_clicked({
        let ctx = ctx.clone();
        move |index| {
            if let Ok(index) = usize::try_from(index) {
                ctx.nav.open_crumb(&ctx, index);
            }
        }
    });
    shared.on_page_selected({
        let ctx = ctx.clone();
        move |page| {
            if let Some(route) = sidebar_destination(page) {
                ctx.nav.open(&ctx, Place::of(route));
            }
        }
    });
    shared.on_tab_selected({
        let ctx = ctx.clone();
        move |tab| {
            if let Some(route) = bottom_bar_destination(tab) {
                ctx.nav.open(&ctx, Place::of(route));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use i_slint_backend_testing::{init_no_event_loop, mock_elapsed_time};
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, LogicalSize};

    use super::*;
    use crate::next::keyboard;
    use crate::next::sample::{Sample, SamplePlayer};
    use crate::next::search_box;
    use crate::next::ui::SidebarPage;

    const IN_THE_SEARCH_BOX: LogicalPosition = LogicalPosition::new(550.0, 32.0);

    fn run_change_handlers() {
        mock_elapsed_time(Duration::from_millis(20));
    }

    fn let_the_keyboard_be_checked() {
        for _ in 0..10 {
            run_change_handlers();
        }
    }

    fn press(ui: &AppWindow, text: slint::SharedString) {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text });
        run_change_handlers();
    }

    fn started_on_genres_on_a_desktop() -> (AppWindow, Ctx) {
        let ui = AppWindow::new().unwrap();
        let ctx = Ctx::new(
            &ui,
            Nav::new(Vec::new(), Place::of(Route::Genres)),
            Sample::default(),
            SamplePlayer::new(),
        );
        wire(&ctx, &ui);
        keyboard::wire(&ui);
        search_box::wire(&ctx, &ui);
        ctx.nav.start(&ctx);
        ui.window().set_size(LogicalSize::new(1440.0, 900.0));
        ui.show().unwrap();
        run_change_handlers();
        (ui, ctx)
    }

    #[test]
    fn escape_still_works_after_leaving_a_page_from_its_search_box() {
        init_no_event_loop();
        let (ui, _ctx) = started_on_genres_on_a_desktop();
        let button = PointerEventButton::Left;
        let position = IN_THE_SEARCH_BOX;
        ui.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        ui.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        press(&ui, "p".into());
        let chrome = ui.global::<Chrome>();
        let shared = ui.global::<SharedChrome>();
        assert_eq!(shared.get_query(), "p", "the search box has focus");
        assert!(shared.get_commands_open());

        ui.global::<SharedChrome>()
            .invoke_page_selected(SidebarPage::Tags);
        let_the_keyboard_be_checked();
        assert_eq!(chrome.get_route(), Route::Tags);
        assert!(!shared.get_commands_open(), "leaving closes the list");

        press(&ui, Key::Escape.into());
        assert_eq!(chrome.get_route(), Route::Genres);
    }

    #[test]
    fn escape_closes_the_command_list_before_it_goes_back() {
        init_no_event_loop();
        let ui = AppWindow::new().unwrap();
        let ctx = Ctx::new(
            &ui,
            Nav::new(Vec::new(), Place::of(Route::Genres)),
            Sample::default(),
            SamplePlayer::new(),
        );
        wire(&ctx, &ui);
        search_box::wire(&ctx, &ui);
        ctx.nav.start(&ctx);
        ctx.nav.open(&ctx, Place::of(Route::Tracks));
        let chrome = ui.global::<Chrome>();
        let shared = ui.global::<SharedChrome>();
        shared.set_query("pl".into());
        chrome.invoke_query_edited("pl".into());
        assert!(shared.get_commands_open());

        chrome.invoke_escape();
        assert!(!shared.get_commands_open());
        assert_eq!(shared.get_query(), "");
        assert_eq!(chrome.get_route(), Route::Tracks);

        chrome.invoke_escape();
        assert_eq!(chrome.get_route(), Route::Genres);
    }
}
