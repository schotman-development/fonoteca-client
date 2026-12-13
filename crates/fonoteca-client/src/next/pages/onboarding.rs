//! Getting from a first run to the library, one question at a time, and back out again. It owns no
//! route: while `Chrome.step` is not done its screens cover them all.

use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::ui::{
    AccountPage, AppWindow, Chrome, FoundServer, OnboardingPage, Route, ServerSearch, SharedChrome,
    SignInMethod, Step,
};
use crate::next::view::onboarding;

pub struct Onboarding {
    session: Rc<Session>,
}

impl Onboarding {
    pub fn new(sidebar: Rc<Sidebar>) -> Self {
        Self {
            session: Rc::new(Session {
                generation: Cell::default(),
                sidebar,
            }),
        }
    }
}

struct Session {
    /// Counts what was asked and every step taken, so that an answer the person did not wait for
    /// is dropped.
    generation: Cell<u64>,
    /// Filled once someone is signed in: before that a real source has no playlists to name.
    sidebar: Rc<Sidebar>,
}

/// Connects a callback of a global to a method of the session.
macro_rules! wire {
    ($session:expr, $ctx:expr, $global:ident . $on:ident, $method:ident) => {{
        let (session, ctx) = ($session.clone(), $ctx.clone());
        $global.$on(move || session.$method(&ctx));
    }};
}

impl Feature for Onboarding {
    fn routes(&self) -> &'static [Route] {
        &[]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let page = ui.global::<OnboardingPage>();
        let session = &self.session;
        wire!(session, ctx, page.on_begin, begin);
        wire!(session, ctx, page.on_look_again, look_for_servers);
        wire!(session, ctx, page.on_type_address, type_address);
        wire!(session, ctx, page.on_address_entered, check_address);
        wire!(session, ctx, page.on_back, back);
        wire!(session, ctx, page.on_sign_in, sign_in);
        wire!(
            session,
            ctx,
            page.on_connect_listenbrainz,
            connect_listenbrainz
        );
        wire!(session, ctx, page.on_skip_listenbrainz, finish);
        page.on_server_chosen({
            let (session, ctx) = (session.clone(), ctx.clone());
            move |index| session.choose_server(&ctx, index)
        });
        // Leaving is asked for on the account page, and is the other end of this flow.
        let account = ui.global::<AccountPage>();
        wire!(session, ctx, account.on_sign_out_clicked, sign_out);
        wire!(
            session,
            ctx,
            account.on_change_server_clicked,
            change_server
        );
    }
}

fn with_page(ctx: &Ctx, change: impl FnOnce(&OnboardingPage<'_>)) {
    if let Some(ui) = ctx.ui() {
        change(&ui.global::<OnboardingPage>());
    }
}

/// Shows a step with no error and no secret left over from the one before.
fn show_step(ctx: &Ctx, step: Step) {
    with_page(ctx, |page| {
        page.set_error("".into());
        page.set_api_key("".into());
        page.set_password("".into());
        page.set_token("".into());
    });
    if let Some(ui) = ctx.ui() {
        ui.global::<Chrome>().set_step(step);
    }
}

fn show_search(ctx: &Ctx, search: ServerSearch) {
    with_page(ctx, |page| page.set_search(search));
}

fn show_error(ctx: &Ctx, error: &str) {
    with_page(ctx, |page| page.set_error(error.into()));
}

impl Session {
    /// Waits for an answer and hands it on, unless something else was asked meanwhile.
    fn ask<Answer: 'static>(
        self: &Rc<Self>,
        answer: impl Future<Output = Answer> + 'static,
        then: impl FnOnce(&Rc<Self>, Answer) + 'static,
    ) {
        let generation = self.drop_answers();
        let session = self.clone();
        slint::spawn_local(async move {
            let answer = answer.await;
            if session.generation.get() == generation {
                then(&session, answer);
            }
        })
        .expect("the event loop is running while a person signs in");
    }

    fn drop_answers(&self) -> u64 {
        self.generation.set(self.generation.get() + 1);
        self.generation.get()
    }

    fn begin(self: &Rc<Self>, ctx: &Ctx) {
        show_step(ctx, Step::Opening);
        let (asked, ctx) = (ctx.clone(), ctx.clone());
        self.ask(
            async move { asked.source.kept_sign_in().await },
            move |session, kept| match kept {
                Ok(Some(address)) => {
                    with_page(&ctx, |page| page.set_address(address.into()));
                    session.finish(&ctx);
                }
                Ok(None) => session.ask_for_server(&ctx),
                Err(error) => {
                    session.ask_for_server(&ctx);
                    ctx.show_error(&error.to_string());
                }
            },
        );
    }

    fn ask_for_server(self: &Rc<Self>, ctx: &Ctx) {
        show_step(ctx, Step::Server);
        self.look_for_servers(ctx);
    }

    fn look_for_servers(self: &Rc<Self>, ctx: &Ctx) {
        show_search(ctx, ServerSearch::Looking);
        let (asked, ctx) = (ctx.clone(), ctx.clone());
        self.ask(
            async move { asked.source.find_servers().await },
            move |_, answer| {
                // A network that cannot be searched has no servers to offer either.
                let servers: Vec<_> = answer
                    .unwrap_or_default()
                    .into_iter()
                    .map(|server| FoundServer {
                        name: server.name.into(),
                        address: server.address.into(),
                    })
                    .collect();
                show_search(
                    &ctx,
                    if servers.is_empty() {
                        ServerSearch::NoneFound
                    } else {
                        ServerSearch::Found
                    },
                );
                with_page(&ctx, |page| {
                    page.set_servers(ModelRc::new(VecModel::from(servers)));
                });
            },
        );
    }

    fn choose_server(&self, ctx: &Ctx, index: i32) {
        let Some(ui) = ctx.ui() else { return };
        let servers = ui.global::<OnboardingPage>().get_servers();
        let chosen = usize::try_from(index)
            .ok()
            .and_then(|index| servers.row_data(index));
        if let Some(server) = chosen {
            self.ask_for_sign_in(ctx, &server.address);
        }
    }

    fn type_address(&self, ctx: &Ctx) {
        self.drop_answers();
        show_search(ctx, ServerSearch::Address);
    }

    fn check_address(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<OnboardingPage>();
        // Enter also reaches here while the button is off.
        if page.get_search() == ServerSearch::Checking {
            return;
        }
        let Some(address) = onboarding::server_address(&page.get_address()) else {
            return;
        };
        page.set_address(address.as_str().into());
        show_search(ctx, ServerSearch::Checking);
        let (asked, ctx, tried) = (ctx.clone(), ctx.clone(), address.clone());
        self.ask(
            async move { asked.source.check_server(&tried).await },
            move |session, answer| match answer {
                Ok(()) => {
                    show_search(&ctx, ServerSearch::Address);
                    session.ask_for_sign_in(&ctx, &address);
                }
                // The screen says what to check; the source's words add nothing to that.
                Err(_) => show_search(&ctx, ServerSearch::NoAnswer),
            },
        );
    }

    fn ask_for_sign_in(&self, ctx: &Ctx, address: &str) {
        self.drop_answers();
        with_page(ctx, |page| {
            page.set_address(address.into());
            page.set_connection_is_plain(onboarding::is_unencrypted(address));
        });
        show_step(ctx, Step::SignIn);
    }

    fn sign_in(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let page = ui.global::<OnboardingPage>();
        let auth = match page.get_method() {
            SignInMethod::ApiKey => onboarding::api_key_auth(&page.get_api_key()),
            SignInMethod::Password => {
                onboarding::password_auth(&page.get_username(), &page.get_password())
            }
        };
        let Some(auth) = auth else { return };
        let address = page.get_address().to_string();
        show_error(ctx, "");
        let (asked, ctx) = (ctx.clone(), ctx.clone());
        self.ask(
            async move {
                asked.source.sign_in(&address, &auth).await?;
                // A ListenBrainz token outlives the account it was entered for.
                let account = asked.source.account().await?;
                let has_listenbrainz = account.listenbrainz_user.is_some();
                Ok::<_, SourceError>((address, auth, has_listenbrainz))
            },
            move |session, answer| match answer {
                Ok((address, auth, has_listenbrainz)) => {
                    ctx.source.keep_sign_in(&address, &auth);
                    if has_listenbrainz {
                        session.finish(&ctx);
                    } else {
                        show_step(&ctx, Step::Listenbrainz);
                    }
                }
                Err(error) => show_error(&ctx, &error.to_string()),
            },
        );
    }

    fn connect_listenbrainz(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let token = ui.global::<OnboardingPage>().get_token().trim().to_owned();
        if token.is_empty() {
            return;
        }
        show_error(ctx, "");
        let (asked, ctx) = (ctx.clone(), ctx.clone());
        self.ask(
            async move { asked.source.connect_listenbrainz(&token).await },
            move |session, answer| match answer {
                Ok(true) => session.finish(&ctx),
                Ok(false) => show_error(&ctx, "ListenBrainz doesn't accept this token."),
                Err(error) => show_error(&ctx, &error.to_string()),
            },
        );
    }

    fn finish(&self, ctx: &Ctx) {
        self.drop_answers();
        self.sidebar.refresh(ctx);
        ctx.nav.restart(ctx, Place::of(Route::Home));
        show_step(ctx, Step::Done);
    }

    fn back(self: &Rc<Self>, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let search = ui.global::<OnboardingPage>().get_search();
        match ui.global::<Chrome>().get_step() {
            Step::Server => {
                let is_past_the_first_question = matches!(
                    search,
                    ServerSearch::Address | ServerSearch::Checking | ServerSearch::NoAnswer
                );
                if is_past_the_first_question {
                    self.look_for_servers(ctx);
                }
            }
            Step::SignIn => {
                self.drop_answers();
                show_step(ctx, Step::Server);
                // After signing out nothing has been searched for yet.
                if search == ServerSearch::Looking {
                    self.look_for_servers(ctx);
                }
            }
            Step::Listenbrainz => {
                self.drop_answers();
                show_step(ctx, Step::SignIn);
            }
            Step::Opening | Step::Done => {}
        }
    }

    /// Forgets the sign-in and asks for it again, with the server filled in.
    fn sign_out(self: &Rc<Self>, ctx: &Ctx) {
        let (asked, ctx) = (ctx.clone(), ctx.clone());
        self.ask(
            async move {
                let kept = asked.source.kept_sign_in().await;
                leave_library(&asked);
                kept
            },
            move |session, kept| match kept {
                Ok(Some(address)) => session.ask_for_sign_in(&ctx, &address),
                Ok(None) => session.ask_for_server(&ctx),
                Err(error) => {
                    session.ask_for_server(&ctx);
                    ctx.show_error(&error.to_string());
                }
            },
        );
    }

    fn change_server(self: &Rc<Self>, ctx: &Ctx) {
        leave_library(ctx);
        with_page(ctx, |page| {
            page.set_address("".into());
            page.set_username("".into());
        });
        self.ask_for_server(ctx);
    }
}

/// What of the account must not outlast it.
fn leave_library(ctx: &Ctx) {
    ctx.source.forget_sign_in();
    ctx.player.clear();
    if let Some(ui) = ctx.ui() {
        ui.global::<SharedChrome>().invoke_query_cleared();
    }
}
