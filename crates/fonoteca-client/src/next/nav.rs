//! Moving between screens: the history, the back and forward buttons, Escape, and the sidebar and
//! bottom bar of every screen.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::{Feature, Features};
use crate::next::history::History;
use crate::next::route::{Place, bottom_bar_destination, sidebar_destination, title, trail};
use crate::next::selection_bar;
use crate::next::ui::{AppWindow, Chrome, Form, OnboardingPage, Route, SharedChrome, Step, Touch};

pub struct Nav {
    history: RefCell<History<Place>>,
    features: Features,
    /// The page a desktop's panel lies over, which is not left while it does.
    under: RefCell<Option<Place>>,
}

impl Nav {
    pub fn new(features: Features, first: Place) -> Self {
        Self {
            history: RefCell::new(History::starting_at(first)),
            features,
            under: RefCell::default(),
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
        if let Some(under) = self.under.take() {
            self.leave(ctx, &under);
        }
        *self.history.borrow_mut() = History::starting_at(place.clone());
        // What was picked may not be in the library signed in to now.
        ctx.selection.borrow_mut().clear();
        selection_bar::show_bar(ctx);
        self.arrive(ctx, &place);
    }

    /// Asks for the page shown anew, as after the server answers again.
    pub fn reload(&self, ctx: &Ctx) {
        let shown = self.history.borrow().current().clone();
        self.leave(ctx, &shown);
        self.arrive(ctx, &shown);
    }

    /// Has the page shown, and one under a panel, ask for their lists again after a song changed.
    /// Entering without leaving keeps what was picked and typed there.
    pub fn refresh(&self, ctx: &Ctx) {
        let shown = self.history.borrow().current().clone();
        let under = self.under.borrow().clone();
        for place in under.iter().chain([&shown]) {
            if let Some(feature) = self.feature_of(place.route) {
                feature.enter(ctx, place);
            }
        }
    }

    /// Has the page shown, and one under a panel, draw again what they hold, as after the
    /// selection changed.
    pub fn redraw(&self, ctx: &Ctx) {
        let shown = self.history.borrow().current().route;
        let under = self.under.borrow().as_ref().map(|under| under.route);
        for route in under.into_iter().chain([shown]) {
            if let Some(feature) = self.feature_of(route) {
                feature.redraw(ctx);
            }
        }
    }

    pub fn open(&self, ctx: &Ctx, place: Place) {
        let from = self.history.borrow().current().clone();
        if self.history.borrow_mut().visit(place.clone()) {
            self.switch(ctx, &from, &place);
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
            // The box over the page is the topmost thing.
            if ctx.menus.close(ctx) {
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
        if !closed && !selection_bar::clear(ctx) {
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
            self.switch(ctx, &from, &to);
        }
    }

    fn switch(&self, ctx: &Ctx, from: &Place, to: &Place) {
        if self.covers(ctx, from, to) {
            ctx.menus.close(ctx);
            if is_panel(from.route) {
                // One panel takes the place of another over the same page.
                if !self.is_one_feature(from.route, to.route) {
                    self.leave(ctx, from);
                }
            } else {
                *self.under.borrow_mut() = Some(from.clone());
            }
            return self.arrive(ctx, to);
        }
        let under = self.under.take();
        if under.as_ref() == Some(to) {
            // The page under the panel is still there, so a feature that serves both keeps what
            // it holds.
            if !self.is_one_feature(from.route, to.route) {
                self.leave(ctx, from);
            }
            return self.show(ctx, to);
        }
        self.leave(ctx, from);
        if let Some(under) = under {
            self.leave(ctx, &under);
        }
        self.arrive(ctx, to);
    }

    fn is_one_feature(&self, first: Route, second: Route) -> bool {
        match (self.feature_of(first), self.feature_of(second)) {
            (Some(first), Some(second)) => Rc::ptr_eq(first, second),
            _ => false,
        }
    }

    /// Whether `to` is a panel over `from`, or over the page under the panel `from` is.
    fn covers(&self, ctx: &Ctx, from: &Place, to: &Place) -> bool {
        let is_desktop = ctx
            .ui()
            .is_some_and(|ui| ui.global::<Chrome>().get_form() == Form::Desktop);
        let has_page_under = !is_panel(from.route) || self.under.borrow().is_some();
        is_desktop && is_panel(to.route) && has_page_under
    }

    fn leave(&self, ctx: &Ctx, from: &Place) {
        ctx.menus.close(ctx);
        if let Some(feature) = self.feature_of(from.route) {
            feature.leave(ctx, from.route);
        }
    }

    fn arrive(&self, ctx: &Ctx, place: &Place) {
        self.show(ctx, place);
        if let Some(feature) = self.feature_of(place.route) {
            feature.enter(ctx, place);
        }
    }

    /// Sets the chrome for `place`. Under a panel, the trail and subject stay the page's.
    fn show(&self, ctx: &Ctx, place: &Place) {
        let Some(ui) = ctx.ui() else {
            return;
        };
        let chrome = ui.global::<Chrome>();
        let history = self.history.borrow();
        let under = self.under.borrow().as_ref().map(|under| under.route);
        chrome.set_under(under.unwrap_or(Route::Queue));
        chrome.set_route(place.route);
        chrome.set_can_go_back(history.can_go_back());
        chrome.set_can_go_forward(history.can_go_forward());
        chrome.set_toast_message("".into());
        drop(history);
        let shared = ui.global::<SharedChrome>();
        shared.set_commands_open(false);
        if under.is_some() {
            return;
        }
        chrome.set_subject(place.subject.clone().unwrap_or_default().into());
        let mut trail = trail(place.route);
        // The design shows no crumb for a first screen.
        if trail.len() == 1 {
            trail.clear();
        }
        let crumbs: Vec<_> = trail.into_iter().map(|route| title(route).into()).collect();
        shared.set_crumbs(ModelRc::new(VecModel::from(crumbs)));
    }

    fn feature_of(&self, route: Route) -> Option<&Rc<dyn Feature>> {
        self.features
            .iter()
            .find(|feature| feature.routes().contains(&route))
    }
}

/// Whether a desktop draws `route` as a panel over the page it was opened from.
fn is_panel(route: Route) -> bool {
    matches!(
        route,
        Route::Queue | Route::OutputDevices | Route::SignalPath
    )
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
    let refresh = {
        let ctx = ctx.clone();
        move || {
            if ctx
                .ui()
                .is_some_and(|ui| ui.global::<Chrome>().get_step() == Step::Done)
            {
                ctx.source.expect_fresh();
                ctx.nav.reload(&ctx);
            }
        }
    };
    chrome.on_refresh(refresh.clone());
    let touch = ui.global::<Touch>();
    touch.on_refresh(refresh);
    // Every press on a phone is a finger's, the first one too.
    #[cfg(target_os = "android")]
    touch.set_finger(true);
    touch.on_back({
        let ctx = ctx.clone();
        move || ctx.nav.back(&ctx)
    });
    touch.on_forward({
        let ctx = ctx.clone();
        move || ctx.nav.forward(&ctx)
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
    use slint::{LogicalPosition, LogicalSize, Model};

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
    fn a_desktops_queue_lies_over_the_page_which_is_not_left() {
        init_no_event_loop();
        let (ui, ctx) = started_on_genres_on_a_desktop();
        let chrome = ui.global::<Chrome>();
        let shared = ui.global::<SharedChrome>();
        let crumbs = || shared.get_crumbs().iter().collect::<Vec<_>>();
        let before = crumbs();

        shared.invoke_queue_clicked();
        assert_eq!(chrome.get_route(), Route::Queue);
        assert_eq!(chrome.get_under(), Route::Genres);
        assert_eq!(crumbs(), before, "the page's trail stays");

        ctx.nav.back(&ctx);
        assert_eq!(chrome.get_route(), Route::Genres);
        assert_eq!(chrome.get_under(), Route::Queue);

        ctx.nav.forward(&ctx);
        assert_eq!(chrome.get_under(), Route::Genres);
        ctx.nav.open(&ctx, Place::about(Route::Genre, "Jazz"));
        assert_eq!(chrome.get_under(), Route::Queue);
        assert_ne!(crumbs(), before);
    }

    #[test]
    fn a_queue_opened_from_now_playing_keeps_that_page_under_it() {
        init_no_event_loop();
        let (ui, ctx) = started_on_genres_on_a_desktop();
        let chrome = ui.global::<Chrome>();
        ctx.nav.open(&ctx, Place::of(Route::NowPlaying));
        assert_eq!(chrome.get_page(), Route::NowPlaying);

        ui.global::<SharedChrome>().invoke_queue_clicked();
        assert_eq!(chrome.get_route(), Route::Queue);
        assert_eq!(chrome.get_under(), Route::NowPlaying);
        assert_eq!(chrome.get_page(), Route::NowPlaying);

        ctx.nav.back(&ctx);
        assert_eq!(chrome.get_route(), Route::NowPlaying);
        assert_eq!(chrome.get_page(), Route::NowPlaying);
    }

    #[test]
    fn a_desktops_output_devices_and_signal_path_lie_over_the_page() {
        init_no_event_loop();
        let (ui, ctx) = started_on_genres_on_a_desktop();
        let chrome = ui.global::<Chrome>();
        let shared = ui.global::<SharedChrome>();

        shared.invoke_output_clicked();
        assert_eq!(chrome.get_route(), Route::OutputDevices);
        assert_eq!(chrome.get_page(), Route::Genres);
        ctx.nav.back(&ctx);
        assert_eq!(chrome.get_route(), Route::Genres);

        shared.invoke_signal_path_clicked();
        assert_eq!(chrome.get_route(), Route::SignalPath);
        assert_eq!(chrome.get_page(), Route::Genres);

        // One panel opened from another keeps the page under both.
        shared.invoke_queue_clicked();
        shared.invoke_output_clicked();
        assert_eq!(chrome.get_route(), Route::OutputDevices);
        assert_eq!(chrome.get_page(), Route::Genres);
        ctx.nav.back(&ctx);
        ctx.nav.back(&ctx);
        assert_eq!(chrome.get_route(), Route::SignalPath);
        assert_eq!(chrome.get_page(), Route::Genres);
        ctx.nav.back(&ctx);
        assert_eq!(chrome.get_route(), Route::Genres);
        assert_eq!(chrome.get_page(), Route::Genres);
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
