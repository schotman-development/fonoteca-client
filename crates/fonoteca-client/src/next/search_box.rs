//! The search box in the top bar and the command list that opens under it while something is typed.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::command::{self, Command};
use crate::next::ctx::Ctx;
use crate::next::route::Place;
use crate::next::ui::{AppWindow, Chrome, CommandEntry, CommandGroup, Route, SharedChrome};

pub fn wire(ctx: &Ctx, ui: &AppWindow) {
    let chrome = ui.global::<Chrome>();
    chrome.on_query_edited({
        let ctx = ctx.clone();
        move |typed| {
            show_commands(&ctx, typed.as_str());
            search_for(&ctx, typed.as_str());
        }
    });
    let shared = ui.global::<SharedChrome>();
    shared.on_query_cleared({
        let ctx = ctx.clone();
        move || {
            if let Some(ui) = ctx.ui() {
                ui.global::<SharedChrome>().set_query("".into());
            }
            show_commands(&ctx, "");
        }
    });
    shared.on_command_triggered({
        let ctx = ctx.clone();
        move |group, entry| {
            let Some(ui) = ctx.ui() else { return };
            let shared = ui.global::<SharedChrome>();
            let command = command_at(shared.get_query().as_str(), group, entry);
            shared.set_query("".into());
            show_commands(&ctx, "");
            if let Some(command) = command {
                run(&ctx, command);
            }
        }
    });
}

/// Words that name no command are meant for the search page, so it opens as they are typed. Enter
/// opens it for the others.
fn search_for(ctx: &Ctx, typed: &str) {
    if !typed.trim().is_empty() && command::matching(typed).is_empty() {
        ctx.nav.open(ctx, Place::of(Route::Search));
    }
}

fn command_at(typed: &str, group: i32, entry: i32) -> Option<Command> {
    let groups = command::matching(typed);
    let group = groups.get(usize::try_from(group).ok()?)?;
    Some(group.entries.get(usize::try_from(entry).ok()?)?.command)
}

fn run(ctx: &Ctx, command: Command) {
    match command {
        Command::Open(route) => ctx.nav.open(ctx, Place::of(route)),
        Command::PlayPause => ctx.player.play_pause(),
        Command::Previous => ctx.player.previous(),
        Command::Next => ctx.player.next(),
    }
}

fn show_commands(ctx: &Ctx, typed: &str) {
    let Some(ui) = ctx.ui() else { return };
    // The search page shows what is typed itself, and a list would cover it.
    let is_searching = ui.global::<Chrome>().get_route() == Route::Search;
    let groups: Vec<CommandGroup> = command::matching(typed)
        .into_iter()
        .filter(|_| !is_searching)
        .map(|group| CommandGroup {
            heading: group.heading.into(),
            entries: ModelRc::new(VecModel::from(
                group
                    .entries
                    .into_iter()
                    .map(|entry| CommandEntry {
                        label: entry.label.into(),
                        icon: entry.icon.into(),
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect();
    let shared = ui.global::<SharedChrome>();
    shared.set_commands_open(!groups.is_empty());
    shared.set_commands(ModelRc::new(VecModel::from(groups)));
}
