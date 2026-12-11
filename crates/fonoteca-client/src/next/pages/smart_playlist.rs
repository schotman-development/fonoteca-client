//! The smart playlist editor: a new playlist kept by rules, or the rules of one there is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::route::Place;
use crate::next::smart::today;
use crate::next::source::SourceError;
use crate::next::ui::{AppWindow, ListChoice, Route, SmartPlaylistPage, SmartRule};
use crate::next::view::smart_playlist::{Choosing, Draft, RuleLine};

pub struct SmartPlaylist {
    page: Rc<Page>,
}

impl SmartPlaylist {
    pub fn new(sidebar: Rc<Sidebar>) -> Self {
        Self {
            page: Rc::new(Page {
                sidebar,
                ..Page::default()
            }),
        }
    }
}

#[derive(Default)]
struct Page {
    sidebar: Rc<Sidebar>,
    /// The playlist being edited; none for a new one.
    playlist: RefCell<Option<String>>,
    draft: RefCell<Draft>,
    library: RefCell<Vec<Child>>,
    /// Kept for as long as the page, so a field being typed in is not made again.
    rules: Rc<VecModel<SmartRule>>,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for SmartPlaylist {
    fn routes(&self) -> &'static [Route] {
        &[Route::SmartPlaylist]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<SmartPlaylistPage>();
        global.set_rules(ModelRc::from(self.page.rules.clone()));
        self.page.wire_rules(ctx, &global);
        self.page.wire_choices(ctx, &global);
        self.page.wire_saves(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.sidebar.show(ctx, place.subject.clone());
        *self.page.playlist.borrow_mut() = place.subject.clone();
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.sidebar.show(ctx, None);
        *self.page.playlist.borrow_mut() = None;
        *self.page.draft.borrow_mut() = Draft::default();
        self.page.show_all(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed = self.page.draft.borrow_mut().close_choices();
        if closed {
            self.page.show(ctx);
        }
        closed
    }
}

impl Page {
    fn update(&self, ctx: &Ctx, change: impl FnOnce(&mut Draft)) {
        change(&mut self.draft.borrow_mut());
        self.show(ctx);
    }

    fn wire_rules(self: &Rc<Self>, ctx: &Ctx, global: &SmartPlaylistPage<'_>) {
        let plain = |change: fn(&mut Draft)| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, change)
        };
        global.on_match_clicked(plain(Draft::toggle_matching));
        global.on_rule_added(plain(Draft::add_rule));
        global.on_rule_removed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule| page.update(&ctx, |draft| draft.remove_rule(row_of(rule)))
        });
        global.on_rule_value_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule, text| page.update(&ctx, |draft| draft.type_value(row_of(rule), text.into()))
        });
        global.on_name_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |name| page.update(&ctx, |draft| draft.name = name.into())
        });
        global.on_limit_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |limit| page.update(&ctx, |draft| draft.limit = limit.into())
        });
    }

    fn wire_choices(self: &Rc<Self>, ctx: &Ctx, global: &SmartPlaylistPage<'_>) {
        let chooses = |choosing: fn(usize) -> Choosing| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule: i32| page.update(&ctx, |draft| draft.choose(choosing(row_of(rule))))
        };
        global.on_rule_field_clicked(chooses(Choosing::Field));
        global.on_rule_operator_clicked(chooses(Choosing::Operator));
        global.on_order_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, |draft| draft.choose(Choosing::Order))
        });
        global.on_choice_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| page.update(&ctx, |draft| draft.pick(row_of(choice)))
        });
        global.on_choices_closed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.update(&ctx, |draft| {
                    draft.close_choices();
                });
            }
        });
    }

    fn wire_saves(self: &Rc<Self>, ctx: &Ctx, global: &SmartPlaylistPage<'_>) {
        global.on_save({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.save(&ctx)
        });
        global.on_save_as_normal_playlist({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.save_as_normal(&ctx)
        });
    }

    /// Keeps the playlist by its rules and opens it.
    fn save(self: &Rc<Self>, ctx: &Ctx) {
        let draft = self.draft.borrow();
        let Some(rules) = draft.rules_to_save() else {
            return;
        };
        let name = draft.name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let id = self.playlist.borrow().clone();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let saved = ctx
                .source
                .save_smart_playlist(id.as_deref(), &name, rules)
                .await;
            match saved {
                Ok(id) => {
                    page.sidebar.refresh(&ctx);
                    ctx.nav.open(&ctx, Place::about(Route::Playlist, id));
                    ctx.show_done("Playlist saved");
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when Save is pressed");
    }

    /// Keeps the songs the rules find now as a playlist of its own.
    fn save_as_normal(self: &Rc<Self>, ctx: &Ctx) {
        let draft = self.draft.borrow();
        let Some(rules) = draft.rules_to_save() else {
            return;
        };
        let name = draft.name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let songs = rules.select(&self.library.borrow(), today());
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            match ctx.source.create_playlist(&name, None, songs).await {
                Ok(()) => {
                    page.sidebar.refresh(&ctx);
                    ctx.nav.open(&ctx, Place::of(Route::Playlists));
                    ctx.show_done("Playlist saved");
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when Save is pressed");
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let id = self.playlist.borrow().clone();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = fetch(&ctx, id.as_deref()).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((library, draft)) => {
                    *page.library.borrow_mut() = library;
                    *page.draft.borrow_mut() = draft;
                    page.show_all(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    /// Shows the draft with the boxes the person types in, which `show` leaves alone.
    fn show_all(&self, ctx: &Ctx) {
        if let Some(ui) = ctx.ui() {
            let global = ui.global::<SmartPlaylistPage>();
            let draft = self.draft.borrow();
            global.set_name(draft.name.as_str().into());
            global.set_limit(draft.limit.as_str().into());
            global.set_is_new(self.playlist.borrow().is_none());
        }
        self.show(ctx);
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<SmartPlaylistPage>();
        let view = self.draft.borrow().view(&self.library.borrow(), today());
        self.set_rules(view.rules);
        global.set_match_label(view.match_label.into());
        global.set_order_label(view.order_label.into());
        global.set_preview_summary(view.preview_summary.into());
        global.set_preview_songs(model_of(
            view.preview_songs.into_iter().map(SharedString::from),
        ));
        global.set_kept_note(view.kept_note.into());
        global.set_can_save(view.can_save);
        global.set_choices_title(view.choices_title.into());
        global.set_choices(model_of(view.choices.into_iter().map(|choice| {
            ListChoice {
                label: choice.label.into(),
                heading: false,
                checked: choice.checked,
            }
        })));
    }

    fn set_rules(&self, lines: Vec<RuleLine>) {
        let rows: Vec<SmartRule> = lines
            .into_iter()
            .map(|line| SmartRule {
                field: line.field.into(),
                operator: line.operator.into(),
                value: line.value.into(),
                placeholder: line.placeholder.into(),
                ..Default::default()
            })
            .collect();
        if rows.len() != self.rules.row_count() {
            self.rules.set_vec(rows);
            return;
        }
        for (at, row) in rows.into_iter().enumerate() {
            if self.rules.row_data(at).as_ref() != Some(&row) {
                self.rules.set_row_data(at, row);
            }
        }
    }
}

/// The library the preview searches, and the editor as the page starts it.
async fn fetch(ctx: &Ctx, id: Option<&str>) -> Result<(Vec<Child>, Draft), SourceError> {
    let library = ctx.source.tracks().await?;
    let draft = match id {
        Some(id) => {
            let playlist = ctx.source.playlist(id).await?;
            let rules = ctx.source.smart_rules(id).await?;
            Draft::editing(&playlist.playlist.name, rules)
        }
        None => Draft::default(),
    };
    Ok((library, draft))
}
