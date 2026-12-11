//! The list under the search box: what the person can do by typing a few letters.

use crate::next::ui::Route;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Open(Route),
    PlayPause,
    Previous,
    Next,
}

pub struct Entry {
    pub command: Command,
    pub label: &'static str,
    pub icon: &'static str,
}

pub struct Group {
    pub heading: &'static str,
    pub entries: Vec<Entry>,
}

const fn entry(command: Command, label: &'static str, icon: &'static str) -> Entry {
    Entry {
        command,
        label,
        icon,
    }
}

fn all() -> [Group; 2] {
    [
        Group {
            heading: "Go to",
            entries: vec![
                entry(Command::Open(Route::Home), "Home", "home"),
                entry(Command::Open(Route::Albums), "Albums", "album"),
                entry(Command::Open(Route::Artists), "Artists", "artist"),
                entry(Command::Open(Route::Genres), "Genres", "genre"),
                entry(Command::Open(Route::Playlists), "Playlists", "playlist"),
                entry(Command::Open(Route::Radio), "Radio", "radio"),
                entry(Command::Open(Route::History), "History", "history"),
                entry(Command::Open(Route::Downloads), "Downloads", "download"),
                entry(Command::Open(Route::Settings), "Settings", "gear"),
            ],
        },
        Group {
            heading: "Playback",
            entries: vec![
                entry(Command::PlayPause, "Play or pause", "play"),
                entry(Command::Previous, "Previous song", "previous"),
                entry(Command::Next, "Next song", "next"),
            ],
        },
    ]
}

/// The commands whose name contains what was typed, in groups that are not empty. Nothing typed
/// shows no list at all.
pub fn matching(typed: &str) -> Vec<Group> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let mut groups = Vec::from(all());
    for group in &mut groups {
        group
            .entries
            .retain(|entry| entry.label.to_lowercase().contains(&typed));
    }
    groups.retain(|group| !group.entries.is_empty());
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_typed_lists_nothing() {
        assert!(matching("").is_empty());
        assert!(matching("  ").is_empty());
    }

    #[test]
    fn typing_keeps_the_commands_that_contain_it_whatever_the_case() {
        let groups = matching("PLAY");
        let labels: Vec<_> = groups
            .iter()
            .flat_map(|group| group.entries.iter().map(|entry| entry.label))
            .collect();
        assert_eq!(labels, ["Playlists", "Play or pause"]);
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn groups_without_a_match_are_left_out() {
        let groups = matching("album");
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].heading, "Go to");
    }

    #[test]
    fn a_word_nothing_has_lists_nothing() {
        assert!(matching("zzzz").is_empty());
    }
}
