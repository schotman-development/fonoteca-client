//! The smart playlist editor: a new playlist kept by rules, or the rules of one there is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::pages::shared::sidebar::Sidebar;
use crate::next::pages::shared::smart_start::SmartStart;
use crate::next::pages::shared::{model_of, show_rows};
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::ui::{AppWindow, ListChoice, Route, SmartPlaylistPage, SmartRule};
use crate::next::view::smart_playlist::{Choosing, Editor, RuleLine, Server};
use crate::prefs;
use crate::rules::{Matching, today};
use crate::smart::draft::Draft;
use crate::smart::{Now, SmartRules, TagNames, select, tag_names};

const SECONDS_PER_HOUR: u64 = 3600;

pub struct SmartPlaylist {
    page: Rc<Page>,
}

impl SmartPlaylist {
    pub fn new(sidebar: Rc<Sidebar>, start: SmartStart) -> Self {
        Self {
            page: Rc::new(Page {
                sidebar,
                start,
                ..Page::default()
            }),
        }
    }
}

#[derive(Default)]
struct Page {
    sidebar: Rc<Sidebar>,
    /// Rules a new playlist starts from, where the filters of Tracks made them.
    start: SmartStart,
    /// The playlist being edited; none for a new one.
    playlist: RefCell<Option<String>>,
    editor: RefCell<Editor>,
    library: RefCell<Vec<Child>>,
    /// What each tag counts as, for a rule on tags.
    tags: RefCell<TagNames>,
    /// Whether the server does the matching, as its words for dates and text are its own.
    is_server_matching: Cell<bool>,
    /// Kept for as long as the page, so a field being typed in is not made again.
    rules: Rc<VecModel<SmartRule>>,
    is_library_loaded: Cell<bool>,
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
        *self.page.editor.borrow_mut() = Editor::default();
        self.page.show_all(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let closed = self.page.editor.borrow_mut().close_choices();
        if closed {
            self.page.show(ctx);
        }
        closed
    }
}

impl Page {
    fn update(&self, ctx: &Ctx, change: impl FnOnce(&mut Editor)) {
        change(&mut self.editor.borrow_mut());
        self.show(ctx);
    }

    fn wire_rules(self: &Rc<Self>, ctx: &Ctx, global: &SmartPlaylistPage<'_>) {
        let plain = |change: fn(&mut Editor)| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, change)
        };
        global.on_match_clicked(plain(Editor::toggle_matching));
        global.on_rule_added(plain(Editor::add_rule));
        global.on_rule_removed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule| page.update(&ctx, |editor| editor.remove_rule(row_of(rule)))
        });
        global.on_rule_value_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule, text| {
                page.update(&ctx, |editor| editor.type_value(row_of(rule), text.into()))
            }
        });
        global.on_name_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |name| page.update(&ctx, |editor| editor.draft.name = name.into())
        });
        global.on_limit_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |limit| page.update(&ctx, |editor| editor.draft.limit = limit.into())
        });
    }

    fn wire_choices(self: &Rc<Self>, ctx: &Ctx, global: &SmartPlaylistPage<'_>) {
        let chooses = |choosing: fn(usize) -> Choosing| {
            let (page, ctx) = (self.clone(), ctx.clone());
            move |rule: i32| page.update(&ctx, |editor| editor.choose(choosing(row_of(rule))))
        };
        global.on_rule_field_clicked(chooses(Choosing::Field));
        global.on_rule_operator_clicked(chooses(Choosing::Operator));
        global.on_order_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.update(&ctx, |editor| editor.choose(Choosing::Order))
        });
        global.on_choice_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |choice| page.update(&ctx, |editor| editor.pick(row_of(choice)))
        });
        global.on_choices_closed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                page.update(&ctx, |editor| {
                    editor.close_choices();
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
        let editor = self.editor.borrow();
        let Some(rules) = editor.rules_to_save() else {
            return;
        };
        let name = editor.draft.name.trim().to_owned();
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
        let editor = self.editor.borrow();
        let Some(rules) = editor.rules_to_save() else {
            return;
        };
        let name = editor.draft.name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        if !self.is_library_loaded.get() {
            return ctx.show_error("The library is still loading.");
        }
        let songs = self.songs_picked_by(&rules);
        if songs.is_empty() {
            return ctx.show_error("These rules pick no songs.");
        }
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
            if let Err(error) = page.fill(&ctx, id.as_deref(), generation).await
                && page.generation.get() == generation
            {
                ctx.show_error(&error.to_string());
            }
        })
        .expect("the event loop is running when a route is entered");
    }

    /// The rules come first: the library the preview searches takes long on a big one.
    async fn fill(&self, ctx: &Ctx, id: Option<&str>, generation: u64) -> Result<(), SourceError> {
        let offers = ctx.source.offers();
        let draft = match (id, self.start.take()) {
            (None, Some(rules)) => Draft::of_rules(&rules),
            _ => fetch_draft(ctx, id).await?,
        };
        if self.generation.get() != generation {
            return Ok(());
        }
        let server = Server {
            takes_groups: offers.smart_playlist_groups,
        };
        *self.editor.borrow_mut() = Editor::new(draft, server);
        self.is_server_matching.set(offers.smart_playlists);
        self.is_library_loaded.set(false);
        self.show_all(ctx);
        let tags = ctx.source.tags().await?;
        let library = ctx.source.tracks().await?;
        if self.generation.get() == generation {
            *self.tags.borrow_mut() = tag_names(&tags);
            *self.library.borrow_mut() = library;
            self.is_library_loaded.set(true);
            self.show(ctx);
        }
        Ok(())
    }

    /// Shows the draft with the boxes the person types in, which `show` leaves alone.
    fn show_all(&self, ctx: &Ctx) {
        if let Some(ui) = ctx.ui() {
            let global = ui.global::<SmartPlaylistPage>();
            let editor = self.editor.borrow();
            global.set_name(editor.draft.name.as_str().into());
            global.set_limit(editor.draft.limit.as_str().into());
            global.set_is_new(self.playlist.borrow().is_none());
        }
        self.show(ctx);
    }

    fn show(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<SmartPlaylistPage>();
        let view =
            self.with_now(|now, seed| self.editor.borrow().view(&self.library.borrow(), now, seed));
        self.set_rules(view.rules);
        global.set_match_label(view.match_label.into());
        global.set_order_label(view.order_label.into());
        global.set_preview_summary(view.preview_summary.into());
        global.set_preview_songs(model_of(
            view.preview_songs.into_iter().map(SharedString::from),
        ));
        global.set_kept_note(view.note.into());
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

    /// Runs `with` for the moment the rules are worked out at.
    fn with_now<Found>(&self, with: impl FnOnce(&Now, u64) -> Found) -> Found {
        let seconds = prefs::now();
        let matching = match self.is_server_matching.get() {
            true => Matching::Server {
                seconds: seconds as i64,
            },
            false => Matching::Device,
        };
        let tags = self.tags.borrow();
        let now = Now {
            today: today(seconds),
            matching,
            tags: &tags,
        };
        // The server shuffles by the hour, so a list does not reshuffle at each look.
        with(&now, seconds / SECONDS_PER_HOUR)
    }

    /// The songs of the library the rules pick now.
    fn songs_picked_by(&self, rules: &SmartRules) -> Vec<Child> {
        self.with_now(|now, seed| {
            select(&self.library.borrow(), rules, now, seed)
                .into_iter()
                .cloned()
                .collect()
        })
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
        show_rows(&self.rules, rows);
    }
}

/// The editor as the page starts it.
async fn fetch_draft(ctx: &Ctx, id: Option<&str>) -> Result<Draft, SourceError> {
    let Some(id) = id else {
        return Ok(Draft::default());
    };
    let playlist = ctx.source.playlist(id).await?;
    let rules = ctx.source.smart_rules(id).await?;
    Ok(Draft::editing(id, &playlist.playlist.name, &rules))
}
