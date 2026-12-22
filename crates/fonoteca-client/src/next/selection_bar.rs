//! The bar over every page while anything is selected: how much is, the menu for all of it, and
//! the cross that lets it go. It also takes the picks of every row and tile through `Selecting`.

use std::rc::Rc;

use opensubsonic::Child;
use slint::ComponentHandle;

use crate::next::ctx::Ctx;
use crate::next::menu::{Line, Look, Menu};
use crate::next::player::{Player, QueuePlace};
use crate::next::selection::{Pick, count_label};
use crate::next::song_menu::{self, About, tell};
use crate::next::source::Source;
use crate::next::ui::{AppWindow, Selecting, SelectionOffer, ServerState};
use crate::next::view::playback::{Action, SELECTION_ACTIONS};
use crate::next::view::playlists::{is_below, move_targets};

pub fn wire(ctx: &Ctx, ui: &AppWindow) {
    let selecting = ui.global::<Selecting>();
    selecting.on_picked({
        let ctx = ctx.clone();
        move |list, section, row, range| {
            ctx.selection.borrow_mut().pick(list, section, row, range);
            changed(&ctx);
        }
    });
    selecting.on_cleared({
        let ctx = ctx.clone();
        move || {
            clear(&ctx);
        }
    });
    selecting.on_menu_clicked({
        let ctx = ctx.clone();
        move || open_menu(&ctx)
    });
    selecting.on_remove_clicked({
        let ctx = ctx.clone();
        move || act_on_queue(&ctx, Action::Remove)
    });
}

/// Shows what is picked now: the bar, and the page's rows and tiles.
pub fn changed(ctx: &Ctx) {
    show_bar(ctx);
    ctx.nav.redraw(ctx);
}

pub fn show_bar(ctx: &Ctx) {
    let Some(ui) = ctx.ui() else { return };
    let selection = ctx.selection.borrow();
    let selecting = ui.global::<Selecting>();
    selecting.set_open(!selection.is_empty());
    selecting.set_count(count_label(selection.len()).into());
    selecting.set_offers(if selection.is_all_queue() {
        SelectionOffer::RemoveAndMenu
    } else {
        SelectionOffer::Menu
    });
}

/// Picks one row, or lets it go, as a menu's "Select" does.
pub fn toggle(ctx: &Ctx, row: &[Pick]) {
    ctx.selection.borrow_mut().toggle(row);
    changed(ctx);
}

/// Lets everything go. False when nothing was picked.
pub fn clear(ctx: &Ctx) -> bool {
    if ctx.selection.borrow().is_empty() {
        return false;
    }
    ctx.selection.borrow_mut().clear();
    changed(ctx);
    true
}

/// The menu for everything picked: the queue's own actions when only entries of the queue are,
/// otherwise what the songs of it all can do.
pub fn open_menu(ctx: &Ctx) {
    if ctx.selection.borrow().is_all_queue() {
        return open_queue_menu(ctx);
    }
    let picks = ctx.selection.borrow().picks().to_vec();
    let count = picks.len();
    let ctx = ctx.clone();
    slint::spawn_local(async move {
        let (songs, skipped) = songs_of(&*ctx.source, &*ctx.player, &picks).await;
        if skipped > 0 {
            ctx.show_error(&left_out(skipped));
        }
        let mut extra = Vec::new();
        if is_all_playlists(&picks) && has_playlist_folders(&ctx) {
            extra.push(
                Line::new("Move to folder", move |ctx| {
                    offer_folders(ctx, picks.clone())
                })
                .looking(Look::Submenu),
            );
        }
        song_menu::open(
            &ctx,
            About {
                songs,
                title: count_label(count),
                offers_play: true,
                extra,
                ..About::default()
            },
        );
    })
    .expect("the event loop is running when the selection's menu is pressed");
}

fn left_out(skipped: usize) -> String {
    match skipped {
        1 => "1 item could not be found and was left out".into(),
        skipped => format!("{skipped} items could not be found and were left out"),
    }
}

fn open_queue_menu(ctx: &Ctx) {
    let has_tags = ctx
        .ui()
        .is_some_and(|ui| ui.global::<ServerState>().get_has_tags());
    let lines = SELECTION_ACTIONS
        .iter()
        .filter(|&&action| has_tags || action != Action::Tags)
        .map(|&action| {
            let line = Line::new(action.label(), move |ctx| act_on_queue(ctx, action));
            if action == Action::Remove {
                line.looking(Look::Danger)
            } else {
                line
            }
        })
        .collect();
    ctx.menus.show(
        ctx,
        Menu {
            title: count_label(ctx.selection.borrow().len()),
            lines,
            ..Menu::default()
        },
    );
}

/// Does one of the queue's own actions with the entries picked, which are let go: their places
/// change with it.
pub fn act_on_queue(ctx: &Ctx, action: Action) {
    let picks = ctx.selection.borrow().picks().to_vec();
    let mut ranges = Vec::new();
    let mut songs = Vec::new();
    ctx.player.read_queue(&mut |queue, _| {
        for pick in &picks {
            if let Pick::QueueEntry(picked) = pick
                && picked.is_still_in(queue)
            {
                ranges.push(picked.songs.clone());
                songs.extend(picked.songs.clone().filter_map(|at| queue.get(at).cloned()));
            }
        }
    });
    ctx.selection.borrow_mut().clear();
    changed(ctx);
    match action {
        Action::PlayNext => ctx.player.play_next(ranges),
        Action::Remove => ctx.player.remove(ranges),
        Action::MoveToEnd => {
            ctx.player.remove(ranges);
            ctx.player.add_songs(songs, QueuePlace::Last);
        }
        Action::AddToPlaylist => song_menu::add_to_playlist_of(ctx, songs),
        Action::Tags => song_menu::tags(ctx, songs, false),
        Action::PlayNow | Action::GoToAlbum | Action::Select => {}
    }
}

/// The songs of `picks`, in pick order and each pick's in its own, with a song picked twice
/// listed twice; and how many picks could not be found, which are left out.
pub async fn songs_of(
    source: &dyn Source,
    player: &dyn Player,
    picks: &[Pick],
) -> (Vec<Child>, usize) {
    let mut songs = Vec::new();
    let mut skipped = 0;
    for pick in picks {
        match songs_of_one(source, player, pick).await {
            Some(found) => songs.extend(found),
            None => skipped += 1,
        }
    }
    (songs, skipped)
}

async fn songs_of_one(source: &dyn Source, player: &dyn Player, pick: &Pick) -> Option<Vec<Child>> {
    Some(match pick {
        Pick::Song(song) => vec![(**song).clone()],
        Pick::Album(id) => source.album(id).await.ok()?.song,
        Pick::Artist(id) => {
            let mut songs = Vec::new();
            for album in source.artist(id).await.ok()?.album {
                songs.extend(source.album(&album.id).await.ok()?.song);
            }
            songs
        }
        Pick::Composer(id) => {
            let mut songs = Vec::new();
            for work in source.compositions(Some(id)).await.ok()? {
                songs.extend(first_performance(
                    source.composition(&work.id).await.ok()?.song,
                ));
            }
            songs
        }
        Pick::Work(id) => first_performance(source.composition(id).await.ok()?.song),
        Pick::Recording { work, album } => {
            let songs: Vec<Child> = source
                .composition(work)
                .await
                .ok()?
                .song
                .into_iter()
                .filter(|song| song.album_id.as_deref() == Some(album))
                .collect();
            // The work is no longer recorded on that album.
            (!songs.is_empty()).then_some(songs)?
        }
        Pick::Playlist(id) => source.playlist(id).await.ok()?.entry,
        Pick::PlaylistFolder(id) => {
            let organization = source.playlist_organization().await.ok()?;
            if !organization.folders.iter().any(|folder| folder.id == *id) {
                return None;
            }
            let mut songs = Vec::new();
            for playlist in &organization.playlists {
                if is_below(playlist, &organization.folders, id) {
                    songs.extend(source.playlist(&playlist.id).await.ok()?.entry);
                }
            }
            songs
        }
        Pick::Folder(id) => source.folder_songs(id).await.ok()?,
        Pick::QueueEntry(picked) => {
            let mut songs = None;
            player.read_queue(&mut |queue, _| {
                songs = picked.is_still_in(queue).then(|| {
                    picked
                        .songs
                        .clone()
                        .filter_map(|at| queue.get(at).cloned())
                        .collect()
                });
            });
            songs?
        }
    })
}

/// A work's recordings come from every album that holds one: it plays once, as the first holds it.
fn first_performance(recordings: Vec<Child>) -> Vec<Child> {
    let first = recordings.first().and_then(|song| song.album_id.clone());
    recordings
        .into_iter()
        .filter(|song| song.album_id == first)
        .collect()
}

fn is_all_playlists(picks: &[Pick]) -> bool {
    picks
        .iter()
        .all(|pick| matches!(pick, Pick::Playlist(_) | Pick::PlaylistFolder(_)))
}

fn has_playlist_folders(ctx: &Ctx) -> bool {
    ctx.ui()
        .is_some_and(|ui| ui.global::<ServerState>().get_has_playlist_folders())
}

/// The folders the picked playlists and folders can move to.
fn offer_folders(ctx: &Ctx, picks: Vec<Pick>) {
    let picks = Rc::new(picks);
    tell(ctx, "", move |ctx| {
        Box::pin(async move {
            let organization = ctx.source.playlist_organization().await?;
            let lines = move_targets(&organization.folders, None)
                .into_iter()
                .map(|(target, label)| {
                    let picks = picks.clone();
                    Line::new(label, move |ctx| move_to(ctx, &picks, target.clone()))
                })
                .collect();
            ctx.menus.show(
                &ctx,
                Menu {
                    title: "Move to folder".into(),
                    lines,
                    ..Menu::default()
                },
            );
            Ok(())
        })
    });
}

fn move_to(ctx: &Ctx, picks: &[Pick], target: Option<String>) {
    let picks = picks.to_vec();
    tell(ctx, "Moved", move |ctx| {
        Box::pin(async move {
            let target = target.as_deref();
            for pick in &picks {
                match pick {
                    Pick::Playlist(id) => ctx.source.move_playlist(id, target).await?,
                    Pick::PlaylistFolder(id) if target != Some(id.as_str()) => {
                        ctx.source.move_playlist_folder(id, target).await?;
                    }
                    _ => {}
                }
            }
            ctx.selection.borrow_mut().clear();
            changed(&ctx);
            ctx.nav.refresh(&ctx);
            Ok(())
        })
    });
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use super::*;
    use crate::next::playback::QueuePlayer;
    use crate::next::sample::{Sample, SamplePlayer};
    use crate::next::source::album::AlbumSource;
    use crate::next::source::playlists::PlaylistSource;

    /// What a future of the sample gives, which it has at once.
    fn now<Answer>(future: impl Future<Output = Answer>) -> Answer {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(answer) => answer,
            Poll::Pending => panic!("the sample answers at once"),
        }
    }

    fn ids(songs: &[Child]) -> Vec<&str> {
        songs.iter().map(|song| song.id.as_str()).collect()
    }

    #[test]
    fn mixed_picks_become_their_songs_in_pick_order_with_repeats_kept() {
        let (source, player) = (Sample::default(), SamplePlayer::new());
        let album = now(source.album("sample-0")).unwrap().song;
        let playlist = now(source.playlist("sample-playlist-0")).unwrap().entry;
        let lone = album[1].clone();
        let picks = [
            Pick::Playlist("sample-playlist-0".into()),
            Pick::song(&lone),
            Pick::Album("sample-0".into()),
        ];
        let (songs, skipped) = now(songs_of(&source, &player, &picks));
        let expected: Vec<_> = ids(&playlist)
            .into_iter()
            .chain([lone.id.as_str()])
            .chain(ids(&album))
            .collect();
        assert_eq!(ids(&songs), expected);
        assert_eq!(skipped, 0);
        assert_eq!(
            songs.iter().filter(|song| song.id == lone.id).count(),
            2,
            "the song picked alone and with its album is listed twice"
        );
    }

    #[test]
    fn a_pick_that_cannot_be_found_is_left_out_and_counted() {
        let (source, player) = (Sample::default(), SamplePlayer::new());
        let album = now(source.album("sample-0")).unwrap().song;
        let picks = [
            Pick::Album("no-such-album".into()),
            Pick::Album("sample-0".into()),
            Pick::Playlist("no-such-playlist".into()),
            Pick::PlaylistFolder("no-such-folder".into()),
            Pick::Recording {
                work: "sample-composition-0".into(),
                album: "sample-1".into(),
            },
        ];
        let (songs, skipped) = now(songs_of(&source, &player, &picks));
        assert_eq!(ids(&songs), ids(&album));
        assert_eq!(skipped, 4);
    }

    #[test]
    fn a_queue_row_that_moved_away_is_left_out() {
        let (source, player) = (Sample::default(), SamplePlayer::new());
        let mut picked = None;
        player.read_queue(&mut |queue, current| {
            let lines = crate::next::view::playback::queue_lines(queue, current, &[], None);
            picked = lines
                .lines
                .iter()
                .rev()
                .find_map(|line| line.picked.clone());
        });
        let picked = picked.expect("the sample's queue has a row");
        let first = picked.songs.start;
        let (songs, skipped) = now(songs_of(
            &source,
            &player,
            &[Pick::QueueEntry(picked.clone())],
        ));
        assert_eq!((songs.len(), skipped), (picked.songs.len(), 0));
        player.remove(std::iter::once(first..first + 1).collect());
        let (songs, skipped) = now(songs_of(&source, &player, &[Pick::QueueEntry(picked)]));
        assert_eq!((songs.len(), skipped), (0, 1));
    }
}
