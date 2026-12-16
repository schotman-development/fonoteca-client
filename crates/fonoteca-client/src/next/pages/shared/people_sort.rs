//! The Sort menu of the artists and composers pages.

use std::rc::Rc;

use crate::next::ctx::Ctx;
use crate::next::menu::{Line, Menu};
use crate::next::view::people_sort::{CHOICES, PeopleSort};

/// Offers the orders; `offers_plays` says whether there are plays to go by.
pub fn offer(
    ctx: &Ctx,
    current: PeopleSort,
    offers_plays: bool,
    pick: impl Fn(&Ctx, PeopleSort) + 'static,
) {
    let pick = Rc::new(pick);
    let lines = CHOICES
        .into_iter()
        .filter(|sort| offers_plays || !sort.is_by_plays)
        .map(|sort| {
            let pick = pick.clone();
            let mark = if sort == current { " \u{2713}" } else { "" };
            Line::new(format!("{}{mark}", sort.label()), move |ctx| {
                pick(ctx, sort);
            })
        })
        .collect();
    ctx.menus.show(
        ctx,
        Menu {
            title: "Sort by".into(),
            lines,
            ..Menu::default()
        },
    );
}
