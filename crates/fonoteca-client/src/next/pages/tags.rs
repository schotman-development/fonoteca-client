//! Tags: the tags and the folders that hold them as tiles, and the songs of one tag.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opensubsonic::{Child, Tag};
use slint::{ComponentHandle, SharedString};

use crate::next::ctx::Ctx;
use crate::next::feature::Feature;
use crate::next::menu::{Line, Look, Menu, Question};
use crate::next::pages::shared::model_of;
use crate::next::pages::shared::songs::{Songs, table_column, toggle_loved, track_line};
use crate::next::pages::shared::tile::Covers;
use crate::next::route::{Place, title};
use crate::next::song_menu::{self, About};
use crate::next::source::{Reply, SourceError};
use crate::next::ui::{AppWindow, PickList, Route, SharedChrome, TagsMenu, TagsPage, TileSummary};
use crate::next::view::tags::{self, Overlay};

pub struct Tags {
    page: Rc<Page>,
}

impl Tags {
    pub fn new() -> Self {
        Self {
            page: Rc::new(Page::default()),
        }
    }
}

#[derive(Default)]
struct Page {
    tags: RefCell<Vec<Tag>>,
    /// The folder or the tag the page is about; none at the top.
    place: RefCell<Option<String>>,
    /// Whether the page shows a tag's songs, not the tags of a level.
    shows_songs: Cell<bool>,
    /// The tag of each tile, and whether it opens as a folder.
    tiles: RefCell<Vec<(String, bool)>>,
    /// Where each of the menu's move targets leads.
    targets: RefCell<Vec<Option<String>>>,
    overlay: RefCell<Overlay>,
    songs: Songs,
    filter: RefCell<String>,
    covers: Covers,
    /// Counts arrivals and departures, so an answer that comes after the person left is dropped.
    generation: Cell<u64>,
}

fn row_of(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

impl Feature for Tags {
    fn routes(&self) -> &'static [Route] {
        &[Route::Tags, Route::Tag]
    }

    fn wire(&self, ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<TagsPage>();
        self.page.wire_tiles(ctx, &global);
        self.page.wire_menu(ctx, &global);
        self.page.wire_songs(ctx, &global);
    }

    fn enter(&self, ctx: &Ctx, place: &Place) {
        self.page.shows_songs.set(place.route == Route::Tag);
        *self.page.place.borrow_mut() = place.subject.clone();
        self.page.load(ctx);
    }

    fn leave(&self, ctx: &Ctx, _route: Route) {
        self.page.generation.set(self.page.generation.get() + 1);
        self.page.filter.borrow_mut().clear();
        self.page.songs.table.borrow_mut().unsort();
        self.page.songs.set(Vec::new());
        self.page.show_overlay(ctx, Overlay::Nothing);
        self.page.show_songs(ctx);
    }

    fn crumb_place(&self, index: usize) -> Option<Place> {
        let tags = self.page.tags.borrow();
        let place = self.page.place.borrow();
        let path = tags::path(&tags, place.as_deref()?);
        Some(match index.checked_sub(1) {
            None => Place::of(Route::Tags),
            Some(at) => Place::about(Route::Tags, path.get(at)?.id.clone()),
        })
    }

    fn redraw(&self, ctx: &Ctx) {
        self.page.show_songs(ctx);
    }

    fn close_overlay(&self, ctx: &Ctx, _route: Route) -> bool {
        let overlay = self.page.overlay();
        if overlay == Overlay::Nothing {
            return false;
        }
        self.page.show_overlay(ctx, overlay.closed());
        true
    }
}

impl Page {
    fn wire_tiles(self: &Rc<Self>, ctx: &Ctx, global: &TagsPage<'_>) {
        global.on_entry_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index| {
                let tile = page.tiles.borrow().get(row_of(index)).cloned();
                if let Some((id, is_folder)) = tile {
                    let route = if is_folder { Route::Tags } else { Route::Tag };
                    ctx.nav.open(&ctx, Place::about(route, id));
                }
            }
        });
        global.on_entry_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index, x, y| {
                let tile = page.tiles.borrow().get(row_of(index)).cloned();
                if let Some((tag, _)) = tile {
                    page.show_overlay(&ctx, Overlay::Menu { tag, x, y });
                }
            }
        });
        global.on_folder_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let tag = page.place.borrow().clone();
                if let Some(tag) = tag {
                    // Below zero: the title's button says nothing about where it is.
                    let (x, y) = (-1.0, 0.0);
                    page.show_overlay(&ctx, Overlay::Menu { tag, x, y });
                }
            }
        });
        global.on_new_tag_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let parent = page.place.borrow().clone();
                page.ask_for_name(&ctx, parent);
            }
        });
    }

    fn wire_menu(self: &Rc<Self>, ctx: &Ctx, global: &TagsPage<'_>) {
        let closes = || {
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.show_overlay(&ctx, Overlay::Nothing)
        };
        global.on_new_tag_cancelled(closes());
        global.on_delete_cancelled(closes());
        global.on_menu_dismissed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let overlay = page.overlay().closed();
                page.show_overlay(&ctx, overlay);
            }
        });
        global.on_rename_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Overlay::Menu { tag, .. } = page.overlay() {
                    page.show_overlay(&ctx, Overlay::Nothing);
                    page.ask_to_rename(&ctx, tag);
                }
            }
        });
        global.on_new_tag_in_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Overlay::Menu { tag, .. } = page.overlay() {
                    page.ask_for_name(&ctx, Some(tag));
                }
            }
        });
        global.on_move_to_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let next = match page.overlay() {
                    Overlay::Menu { tag, x, y } => Overlay::MoveTo { tag, x, y },
                    other => other.closed(),
                };
                page.show_overlay(&ctx, next);
            }
        });
        global.on_move_target_picked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |index| {
                let target = page.targets.borrow().get(row_of(index)).cloned();
                let Overlay::MoveTo { tag, .. } = page.overlay() else {
                    return;
                };
                let Some(parent) = target else { return };
                page.change(&ctx, move |ctx| {
                    Box::pin(async move { ctx.source.move_tag(&tag, parent.as_deref()).await })
                });
            }
        });
        global.on_delete_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                if let Overlay::Menu { tag, .. } = page.overlay() {
                    page.show_overlay(&ctx, Overlay::Delete { tag });
                }
            }
        });
        global.on_new_tag_created({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let Overlay::NewTag { parent } = page.overlay() else {
                    return;
                };
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<TagsPage>().get_new_tag_name();
                if name.trim().is_empty() {
                    return;
                }
                page.change(&ctx, move |ctx| {
                    Box::pin(async move {
                        ctx.source
                            .create_tag(name.trim(), parent.as_deref())
                            .await
                            .map(drop)
                    })
                });
            }
        });
        global.on_delete_confirmed({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let Overlay::Delete { tag } = page.overlay() else {
                    return;
                };
                // The folder that is open leaves the page with it.
                let leaves = page.place.borrow().as_ref() == Some(&tag);
                page.change(&ctx, move |ctx| {
                    Box::pin(async move {
                        ctx.source.delete_tag(&tag).await?;
                        if leaves {
                            ctx.nav.open(&ctx, Place::of(Route::Tags));
                        }
                        Ok(())
                    })
                });
            }
        });
    }

    fn wire_songs(self: &Rc<Self>, ctx: &Ctx, global: &TagsPage<'_>) {
        global.on_resized({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |width| {
                page.songs.table.borrow_mut().set_page_width(width);
                page.show_songs(&ctx);
            }
        });
        global.on_filter_edited({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |text| {
                *page.filter.borrow_mut() = text.into();
                page.show_songs(&ctx);
            }
        });
        global.on_column_sorted({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |heading| {
                page.songs
                    .table
                    .borrow_mut()
                    .sort_by_heading(row_of(heading));
                page.show_songs(&ctx);
            }
        });
        global.on_track_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| page.songs.play_from(&ctx, row_of(row))
        });
        global.on_tag_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.open_tag_menu(&ctx)
        });
        global.on_play_more_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || song_menu::play_ways(&ctx, "Play", page.songs.listed())
        });
        global.on_track_menu_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(song) = page.songs.song_at(row_of(row)) {
                    let page = page.clone();
                    song_menu::open(
                        &ctx,
                        About {
                            songs: vec![song],
                            changed: Some(Rc::new(move |ctx| page.load(ctx))),
                            ..About::default()
                        },
                    );
                }
            }
        });
        global.on_columns_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || {
                let choices = page.songs.table.borrow().column_choices();
                let page = page.clone();
                song_menu::columns_menu(
                    &ctx,
                    choices,
                    Rc::new(move |ctx, choice| {
                        page.songs.table.borrow_mut().toggle_column(choice);
                        page.show_songs(ctx);
                    }),
                );
            }
        });
        global.on_play_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move || page.songs.play_from(&ctx, 0)
        });
        global.on_heart_clicked({
            let (page, ctx) = (self.clone(), ctx.clone());
            move |row| {
                if let Some(song) = page.songs.song_at(row_of(row)) {
                    let page = page.clone();
                    toggle_loved(&ctx, song, move |ctx| page.load(ctx));
                }
            }
        });
    }

    fn ask_to_rename(self: &Rc<Self>, ctx: &Ctx, tag: String) {
        let name = self
            .tags
            .borrow()
            .iter()
            .find(|t| t.id == tag)
            .map(|t| t.name.clone());
        let page = self.clone();
        ctx.menus.ask(
            ctx,
            Question {
                title: "Rename tag".into(),
                note: String::new(),
                name,
                action: "Rename",
                is_danger: false,
                answer: Rc::new(move |ctx, name| {
                    if name.is_empty() {
                        return;
                    }
                    let tag = tag.clone();
                    page.change(ctx, move |ctx| {
                        Box::pin(async move { ctx.source.rename_tag(&tag, &name).await })
                    });
                }),
            },
        );
    }

    /// The menu of the tag the page is about.
    fn open_tag_menu(self: &Rc<Self>, ctx: &Ctx) {
        let Some(tag) = self.place.borrow().clone() else {
            return;
        };
        let (page, renamed) = (self.clone(), tag.clone());
        let rename = Line::new("Rename", move |ctx| {
            page.ask_to_rename(ctx, renamed.clone())
        });
        let page = self.clone();
        let delete = Line::new("Delete", move |ctx| {
            let (page, tag) = (page.clone(), tag.clone());
            ctx.menus.ask(
                ctx,
                Question {
                    title: "Delete this tag?".into(),
                    note: "The songs stay.".into(),
                    name: None,
                    action: "Delete",
                    is_danger: true,
                    answer: Rc::new(move |ctx, _| {
                        let tag = tag.clone();
                        page.change(ctx, move |ctx| {
                            Box::pin(async move {
                                ctx.source.delete_tag(&tag).await?;
                                ctx.nav.open(&ctx, Place::of(Route::Tags));
                                Ok(())
                            })
                        });
                    }),
                },
            );
        })
        .looking(Look::Danger);
        ctx.menus.show(
            ctx,
            Menu {
                title: title(Route::Tags).into(),
                lines: vec![rename, delete],
                ..Menu::default()
            },
        );
    }

    /// A copy, so that no borrow is held while what asked for it opens another.
    fn overlay(&self) -> Overlay {
        self.overlay.borrow().clone()
    }

    fn ask_for_name(&self, ctx: &Ctx, parent: Option<String>) {
        if let Some(ui) = ctx.ui() {
            ui.global::<TagsPage>().set_new_tag_name("".into());
        }
        self.show_overlay(ctx, Overlay::NewTag { parent });
    }

    /// Asks the source for a change, closes what asked for it and shows the tags as they now are.
    fn change(self: &Rc<Self>, ctx: &Ctx, ask: impl FnOnce(Ctx) -> Reply<'static, ()> + 'static) {
        self.show_overlay(ctx, Overlay::Nothing);
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            if let Err(error) = ask(ctx.clone()).await {
                ctx.show_error(&error.to_string());
            }
            page.load(&ctx);
        })
        .expect("the event loop is running when a menu line is pressed");
    }

    fn load(self: &Rc<Self>, ctx: &Ctx) {
        self.generation.set(self.generation.get() + 1);
        let generation = self.generation.get();
        let (page, ctx) = (self.clone(), ctx.clone());
        slint::spawn_local(async move {
            let answer = page.fetch(&ctx).await;
            if page.generation.get() != generation {
                return;
            }
            match answer {
                Ok((tags, songs)) => {
                    *page.tags.borrow_mut() = tags;
                    page.songs.set(songs);
                    page.show_tags(&ctx);
                    page.show_songs(&ctx);
                }
                Err(error) => ctx.show_error(&error.to_string()),
            }
        })
        .expect("the event loop is running when tags are asked for");
    }

    /// The tags, and the songs of the tag when the page is about one.
    async fn fetch(&self, ctx: &Ctx) -> Result<(Vec<Tag>, Vec<Child>), SourceError> {
        let tags = ctx.source.tags().await?;
        let tag = self
            .place
            .borrow()
            .clone()
            .filter(|_| self.shows_songs.get());
        let songs = match tag {
            Some(tag) => ctx.source.tag_songs(&tag).await?,
            None => Vec::new(),
        };
        Ok((tags, songs))
    }

    fn show_tags(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<TagsPage>();
        let tags = self.tags.borrow();
        let place = self.place.borrow();
        let place = place.as_deref();
        let path = place.map(|id| tags::path(&tags, id)).unwrap_or_default();
        let name = path.last().map(|tag| tag.name.as_str());

        let entries = tags::entries(&tags, place);
        *self.tiles.borrow_mut() = entries
            .iter()
            .map(|entry| (entry.id.clone(), entry.is_folder))
            .collect();
        global.set_entries(model_of(entries.iter().map(|entry| TileSummary {
            is_folder: entry.is_folder,
            title: entry.name.as_str().into(),
            detail: entry.detail.as_str().into(),
            icon_name: "tag".into(),
            ..Default::default()
        })));
        global.set_title(name.unwrap_or(title(Route::Tags)).into());
        global.set_tag_name(name.unwrap_or_default().into());
        global.set_folder_open(place.is_some());

        // The root has only the first crumb to show, as the design draws it.
        let crumbs: Vec<SharedString> = if path.is_empty() {
            Vec::new()
        } else {
            [title(Route::Tags)]
                .into_iter()
                .chain(path.iter().map(|tag| tag.name.as_str()))
                .map(SharedString::from)
                .collect()
        };
        ui.global::<SharedChrome>()
            .set_crumbs(model_of(crumbs.into_iter()));
    }

    fn show_songs(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<TagsPage>();
        let filter = self.filter.borrow();
        let listed = self.songs.list(&filter);
        let marks = self.songs.marks(ctx, PickList::TagTracks, &listed);
        global.set_filter_text(filter.as_str().into());
        global.set_columns(model_of(listed.headings.iter().map(table_column)));
        global.set_tracks(model_of(
            listed
                .rows
                .iter()
                .zip(marks)
                .map(|(row, selected)| track_line(row, &self.covers, selected)),
        ));
    }

    fn show_overlay(&self, ctx: &Ctx, overlay: Overlay) {
        *self.overlay.borrow_mut() = overlay.clone();
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<TagsPage>();
        let tags = self.tags.borrow();
        let name_of = |id: &str| {
            tags.iter()
                .find(|tag| tag.id == id)
                .map(|tag| tag.name.clone())
                .unwrap_or_default()
        };
        global.set_new_tag_open(matches!(overlay, Overlay::NewTag { .. }));
        global.set_delete_open(matches!(overlay, Overlay::Delete { .. }));
        global.set_menu(match overlay {
            Overlay::Menu { .. } => TagsMenu::Entry,
            Overlay::MoveTo { .. } => TagsMenu::MoveTo,
            _ => TagsMenu::None,
        });
        match overlay {
            Overlay::Menu { tag, x, y } | Overlay::MoveTo { tag, x, y } => {
                global.set_menu_x(x);
                global.set_menu_y(y);
                global.set_menu_title(name_of(&tag).into());
                global.set_menu_is_folder(tags.iter().any(|t| t.parent_id.as_ref() == Some(&tag)));
                let (targets, labels): (Vec<_>, Vec<_>) = tags::move_targets(&tags, &tag)
                    .into_iter()
                    .map(|(target, label)| (target, SharedString::from(label)))
                    .unzip();
                *self.targets.borrow_mut() = targets;
                global.set_move_targets(model_of(labels.into_iter()));
            }
            Overlay::Delete { tag } => {
                global.set_delete_title(format!("Delete “{}”?", name_of(&tag)).into());
            }
            Overlay::Nothing | Overlay::NewTag { .. } => {}
        }
    }
}
