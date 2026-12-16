//! The one menu, question and details box that hang over any page. Who opens it says what its lines
//! do; the box keeps them until it is closed or opened again.

use std::cell::RefCell;
use std::rc::Rc;

use opensubsonic::Child;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::ui::{
    ActionLine, ActionMenu, ActionShape, AppWindow, DialogAction, MenuEntryKind,
};
use crate::next::view::tracks::{details_of, track_details};

type Run = Rc<dyn Fn(&Ctx)>;
type Rate = Rc<dyn Fn(&Ctx, i32)>;
type Answer = Rc<dyn Fn(&Ctx, String)>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Plain,
    Submenu,
    Danger,
    Back,
    /// A line that is on or off. Pressing it keeps the menu up.
    Tick(bool),
}

#[derive(Clone)]
pub struct Line {
    pub label: String,
    pub look: Look,
    run: Run,
}

impl Line {
    pub fn new(label: impl Into<String>, run: impl Fn(&Ctx) + 'static) -> Self {
        Self {
            label: label.into(),
            look: Look::Plain,
            run: Rc::new(run),
        }
    }

    pub fn looking(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
}

#[derive(Default)]
pub struct Menu {
    pub title: String,
    pub lines: Vec<Line>,
    /// The rating shown as stars over the lines, and what pressing one does.
    pub stars: Option<(i32, Rate)>,
    /// Hung by the player bar rather than under the page's title.
    pub is_low: bool,
}

pub struct Question {
    pub title: String,
    pub note: String,
    /// The name to start from, where the question asks for one.
    pub name: Option<String>,
    pub action: &'static str,
    pub is_danger: bool,
    pub answer: Answer,
}

#[derive(Default)]
struct Open {
    shape: ActionShape,
    lines: Vec<Line>,
    stars: Option<Rate>,
    answer: Option<Answer>,
    places: Vec<Option<Place>>,
}

#[derive(Default)]
pub struct Menus {
    open: RefCell<Open>,
}

impl Menus {
    pub fn show(&self, ctx: &Ctx, menu: Menu) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<ActionMenu>();
        global.set_title(menu.title.into());
        global.set_low(menu.is_low);
        global.set_stars(menu.stars.as_ref().map_or(-1, |(stars, _)| *stars));
        let lines: Vec<ActionLine> = menu.lines.iter().map(action_line).collect();
        global.set_lines(ModelRc::new(VecModel::from(lines)));
        self.put(
            &global,
            Open {
                shape: ActionShape::Menu,
                lines: menu.lines,
                stars: menu.stars.map(|(_, rate)| rate),
                ..Open::default()
            },
        );
    }

    pub fn ask(&self, ctx: &Ctx, question: Question) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<ActionMenu>();
        global.set_title(question.title.into());
        global.set_note(question.note.into());
        global.set_has_name_field(question.name.is_some());
        global.set_name(question.name.unwrap_or_default().into());
        global.set_action(if question.is_danger {
            DialogAction::Danger
        } else {
            DialogAction::Primary
        });
        global.set_action_label(question.action.into());
        self.put(
            &global,
            Open {
                shape: ActionShape::Question,
                answer: Some(question.answer),
                ..Open::default()
            },
        );
    }

    /// Every tag and fact the library holds of one song.
    pub fn details(&self, ctx: &Ctx, song: &Child) {
        let Some(ui) = ctx.ui() else { return };
        let global = ui.global::<ActionMenu>();
        let details = details_of(song);
        let places = details
            .details
            .iter()
            .chain(&details.facts)
            .map(|field| field.place.clone())
            .collect();
        global.set_details(track_details(&details));
        self.put(
            &global,
            Open {
                shape: ActionShape::Details,
                places,
                ..Open::default()
            },
        );
    }

    fn put(&self, global: &ActionMenu<'_>, open: Open) {
        global.set_shape(open.shape);
        *self.open.borrow_mut() = open;
    }

    /// False when nothing was open.
    pub fn close(&self, ctx: &Ctx) -> bool {
        let was_open = self.open.borrow().shape != ActionShape::None;
        if let Some(ui) = ctx.ui() {
            self.put(&ui.global::<ActionMenu>(), Open::default());
        }
        was_open
    }

    fn pick(&self, ctx: &Ctx, index: usize) {
        let Some(line) = self.open.borrow().lines.get(index).cloned() else {
            return;
        };
        if !matches!(line.look, Look::Tick(_)) {
            self.close(ctx);
        }
        (line.run)(ctx);
    }

    pub fn wire(ctx: &Ctx, ui: &AppWindow) {
        let global = ui.global::<ActionMenu>();
        global.on_picked({
            let ctx = ctx.clone();
            move |index| {
                ctx.menus
                    .pick(&ctx, usize::try_from(index).unwrap_or(usize::MAX))
            }
        });
        global.on_rated({
            let ctx = ctx.clone();
            move |stars| {
                let rate = ctx.menus.open.borrow().stars.clone();
                ctx.menus.close(&ctx);
                if let Some(rate) = rate {
                    rate(&ctx, stars);
                }
            }
        });
        global.on_confirmed({
            let ctx = ctx.clone();
            move || {
                let answer = ctx.menus.open.borrow().answer.clone();
                let Some(ui) = ctx.ui() else { return };
                let name = ui.global::<ActionMenu>().get_name().trim().to_owned();
                ctx.menus.close(&ctx);
                if let Some(answer) = answer {
                    answer(&ctx, name);
                }
            }
        });
        global.on_dismissed({
            let ctx = ctx.clone();
            move || {
                ctx.menus.close(&ctx);
            }
        });
        global.on_field_clicked({
            let ctx = ctx.clone();
            move |field| {
                let place = usize::try_from(field)
                    .ok()
                    .and_then(|at| ctx.menus.open.borrow().places.get(at).cloned().flatten());
                if let Some(place) = place {
                    ctx.menus.close(&ctx);
                    ctx.nav.open(&ctx, place);
                }
            }
        });
    }
}

fn action_line(line: &Line) -> ActionLine {
    ActionLine {
        label: line.label.as_str().into(),
        kind: match line.look {
            Look::Submenu => MenuEntryKind::Submenu,
            Look::Danger => MenuEntryKind::Danger,
            Look::Back => MenuEntryKind::Back,
            Look::Plain | Look::Tick(_) => MenuEntryKind::Plain,
        },
        tick: matches!(line.look, Look::Tick(_)),
        checked: line.look == Look::Tick(true),
    }
}
