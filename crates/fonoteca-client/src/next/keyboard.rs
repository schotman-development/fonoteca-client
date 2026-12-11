//! Keeps the keyboard alive. Slint hands keys to the focused item and its parents only, so once
//! that item is destroyed (a picker closing, the window narrowing, a step changing) no key reaches
//! the app, Escape included.

use slint::ComponentHandle;
// Slint has no public way to ask whether the focused item still exists.
use slint::private_unstable_api::re_exports::WindowInner;

use crate::next::ui::AppWindow;

pub fn wire(ui: &AppWindow) {
    let weak = ui.as_weak();
    ui.on_focus_checked(move || {
        let Some(ui) = weak.upgrade() else { return };
        let focused = WindowInner::from_pub(ui.window())
            .focus_item
            .borrow()
            .upgrade();
        if focused.is_none() {
            ui.invoke_take_keys();
        }
    });
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::Duration;

    use i_slint_backend_testing::{ElementHandle, init_no_event_loop, mock_elapsed_time};
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, LogicalSize};

    use super::*;
    use crate::next::ctx::Ctx;
    use crate::next::feature::Feature;
    use crate::next::nav::{self, Nav};
    use crate::next::pages;
    use crate::next::route::Place;
    use crate::next::sample::{Sample, SamplePlayer};
    use crate::next::search_box;
    use crate::next::ui::{AlbumsPage, Chrome, FilterPicker, Route, SharedChrome, Step};

    const DESKTOP: LogicalSize = LogicalSize::new(1280.0, 900.0);
    const PHONE: LogicalSize = LogicalSize::new(412.0, 900.0);
    const SEARCH_BOX: &str = "Search or run a command";

    /// Albums without asking for its albums, which needs an event loop, and a test process has
    /// only one: the old app's flow test takes it.
    struct AlbumsWithoutLoading(Rc<dyn Feature>);

    impl Feature for AlbumsWithoutLoading {
        fn routes(&self) -> &'static [Route] {
            self.0.routes()
        }

        fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
            self.0.wire(ctx, ui);
        }

        fn enter(&self, _ctx: &Ctx, _place: &Place) {}

        fn leave(&self, ctx: &Ctx, route: Route) {
            self.0.leave(ctx, route);
        }

        fn close_overlay(&self, ctx: &Ctx, route: Route) -> bool {
            self.0.close_overlay(ctx, route)
        }
    }

    /// Long enough for change handlers to run and the focus to be looked at.
    fn settle() {
        for _ in 0..20 {
            mock_elapsed_time(Duration::from_millis(10));
        }
    }

    /// Albums on a desktop, with Genres to go back to.
    fn started_on_albums() -> (AppWindow, Ctx) {
        init_no_event_loop();
        let ui = AppWindow::new().unwrap();
        let albums = pages::all()
            .into_iter()
            .find(|feature| feature.routes().contains(&Route::Albums))
            .expect("a feature serves Albums");
        let albums: Rc<dyn Feature> = Rc::new(AlbumsWithoutLoading(albums));
        let ctx = Ctx::new(
            &ui,
            Nav::new(vec![albums.clone()], Place::of(Route::Genres)),
            Sample::default(),
            SamplePlayer::new(),
        );
        nav::wire(&ctx, &ui);
        wire(&ui);
        search_box::wire(&ctx, &ui);
        albums.wire(&ctx, &ui);
        ctx.nav.start(&ctx);
        ctx.nav.open(&ctx, Place::of(Route::Albums));
        ui.window().set_size(DESKTOP);
        ui.show().unwrap();
        settle();
        (ui, ctx)
    }

    fn press(ui: &AppWindow, text: impl Into<slint::SharedString>) {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        settle();
    }

    fn click(ui: &AppWindow, label: &str) {
        let element = ElementHandle::find_by_accessible_label(ui, label)
            .next()
            .unwrap_or_else(|| panic!("nothing on screen says {label:?}"));
        let (start, size) = (element.absolute_position(), element.size());
        let position =
            LogicalPosition::new(start.x + size.width / 2.0, start.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        ui.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        ui.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        settle();
    }

    fn type_in_the_search_box(ui: &AppWindow) {
        click(ui, SEARCH_BOX);
        press(ui, "p");
        assert!(
            ui.global::<SharedChrome>().get_commands_open(),
            "the search box has focus"
        );
    }

    #[test]
    fn escape_still_works_after_a_picker_closes_with_its_search_field() {
        let (ui, _ctx) = started_on_albums();
        let albums = ui.global::<AlbumsPage>();
        click(&ui, "Filters");
        click(&ui, "Add rule");
        click(&ui, "Search fields");
        press(&ui, "a");
        assert_eq!(albums.get_picker_search(), "a", "the field has focus");

        press(&ui, Key::Escape);
        assert_eq!(albums.get_picker(), FilterPicker::None);
        assert!(albums.get_filters_open());
        press(&ui, Key::Escape);
        assert!(!albums.get_filters_open());
        press(&ui, Key::Escape);
        assert_eq!(ui.global::<Chrome>().get_route(), Route::Genres);
    }

    #[test]
    fn escape_still_works_after_narrowing_to_a_phone_takes_the_search_box() {
        let (ui, _ctx) = started_on_albums();
        let shared = ui.global::<SharedChrome>();
        type_in_the_search_box(&ui);

        ui.window().set_size(PHONE);
        settle();
        assert!(!shared.get_commands_open(), "a phone draws no command list");
        press(&ui, Key::Escape);
        assert_eq!(ui.global::<Chrome>().get_route(), Route::Genres);

        shared.set_query("pl".into());
        settle();
        assert!(!shared.get_commands_open(), "typing on a phone opens none");
    }

    #[test]
    fn escape_still_works_after_an_onboarding_step_replaces_the_screen() {
        let (ui, _ctx) = started_on_albums();
        type_in_the_search_box(&ui);

        ui.global::<Chrome>().set_step(Step::SignIn);
        settle();
        press(&ui, Key::Escape);
        assert!(!ui.global::<SharedChrome>().get_commands_open());
    }
}
