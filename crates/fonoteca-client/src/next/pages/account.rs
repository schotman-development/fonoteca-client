//! The account page: who is signed in, and changing the password.

use std::cell::Cell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::browse::role_text;
use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::route::Place;
use crate::next::source::settings::AccountInfo;
use crate::next::ui::{AccountFactEntry, AccountPage, AppWindow, Route};
use crate::next::view::account;

pub struct Account {
    page: Rc<Page>,
}

impl Account {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    is_asking_for_password: Cell<bool>,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

impl Feature for Account {
    fn routes(&self) -> &'static [Route] {
        &[Route::Account]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let page = ui.global::<AccountPage>();
        page.on_change_password_clicked({
            let (state, ctx) = (self.page.clone(), ctx.clone());
            move || state.ask_for_password(&ctx, true)
        });
        page.on_password_cancelled({
            let (state, ctx) = (self.page.clone(), ctx.clone());
            move || state.ask_for_password(&ctx, false)
        });
        page.on_password_edited({
            let ctx = ctx.clone();
            move |new, repeated| {
                let Some(ui) = ctx.ui() else { return };
                let page = ui.global::<AccountPage>();
                let (problem, can_change) = account::password_check(&new, &repeated);
                page.set_password_problem(problem.into());
                page.set_can_change_password(can_change);
            }
        });
        page.on_password_changed({
            let (state, ctx) = (self.page.clone(), ctx.clone());
            move || state.change_password(&ctx)
        });
    }

    fn enter(&self, ctx: &Ctx, _place: &Place) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.ask_for_password(ctx, false);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let was_asking = self.page.is_asking_for_password.get();
        if was_asking {
            self.page.ask_for_password(ctx, false);
        }
        was_asking
    }
}

impl Page {
    fn load(self: &Rc<Self>, ctx: &Ctx) {
        let (page, ctx) = (self.clone(), ctx.clone());
        let generation = page.generation.get();
        slint::spawn_local(async move {
            let answer = async {
                let account = ctx.source.account().await?;
                let downloads = ctx.source.download_summary().await?;
                Ok::<_, crate::next::source::SourceError>((account, downloads.frees()))
            }
            .await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((account, frees)) => show(&ctx, &account, &frees),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when the account is asked for");
    }

    /// Opens or closes the dialog; both leave its boxes empty, so no password stays behind.
    fn ask_for_password(&self, ctx: &Ctx, is_asking: bool) {
        self.is_asking_for_password.set(is_asking);
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<AccountPage>();
        page.set_new_password("".into());
        page.set_repeat_password("".into());
        page.set_password_problem("".into());
        page.set_can_change_password(false);
        page.set_password_open(is_asking);
    }

    fn change_password(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<AccountPage>();
        let password = page.get_new_password();
        let (_, can_change) = account::password_check(&password, &page.get_repeat_password());
        if !self.is_asking_for_password.get() || !can_change {
            return;
        }
        self.ask_for_password(ctx, false);
        let ctx = ctx.clone();
        slint::spawn_local(async move {
            match ctx.source.change_password(&password).await {
                Ok(note) => ctx.show_done(&note),
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a button is pressed");
    }
}

fn show(ctx: &Ctx, info: &AccountInfo, frees: &str) {
    let Some(ui) = ctx.ui() else { return };
    let page = ui.global::<AccountPage>();
    let username = &info.user.username;
    page.set_initials(account::initials(username).into());
    page.set_headline(format!("Signed in as {username}").into());
    page.set_kept(info.sign_in_kept.as_str().into());
    let facts: Vec<_> = account::facts(
        &info.server_name,
        &info.server_address,
        &role_text(&info.user),
        info.listenbrainz_user.as_deref(),
    )
    .into_iter()
    .map(|(fact, value)| AccountFactEntry {
        fact: fact.into(),
        value: value.into(),
    })
    .collect();
    page.set_facts(ModelRc::new(VecModel::from(facts)));
    page.set_sign_out_label(account::sign_out_label(frees).into());
}
