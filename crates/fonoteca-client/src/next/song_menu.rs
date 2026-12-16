//! The menu of one or several songs, the same wherever no page draws one of its own: playing them,
//! rating, tagging and keeping them, and going to where they come from.

use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

use opensubsonic::Child;
use slint::ComponentHandle;

use crate::browse::{
    after_press, path, stars_of, station as station_form, streams_one, tag_nodes, tree,
};
use crate::next::ctx::Ctx;
use crate::next::menu::{Line, Look, Menu, Question};
use crate::next::pages::shared::playlist_targets::playlist_targets;
use crate::next::player::QueuePlace;
use crate::next::route::Place;
use crate::next::source::SourceError;
use crate::next::ui::{Route, ServerState};
use crate::next::view::playlists::shuffled;
use crate::next::view::tracks::{album_place, artist_place};
use crate::offline::Item;
use crate::radio::Station;

type Changed = Rc<dyn Fn(&Ctx)>;
/// Shows or hides the column at a place in the menu.
type Toggle = Rc<dyn Fn(&Ctx, usize)>;

#[derive(Default)]
pub struct About {
    pub songs: Vec<Child>,
    /// Empty takes the one song's title, or how many there are.
    pub title: String,
    /// Offers to play them now, as a selection or a tile does.
    pub offers_play: bool,
    pub is_low: bool,
    /// What else the page offers for them, above the rest.
    pub extra: Vec<Line>,
    /// What shows the change after they were loved or rated; without one, the page shown is
    /// asked for again.
    pub changed: Option<Changed>,
}

/// The choice of a playlist for `songs`, as a selection's own menu offers it.
pub fn add_to_playlist_of(ctx: &Ctx, songs: Vec<Child>) {
    if !songs.is_empty() {
        add_to_playlist(
            ctx,
            &Rc::new(About {
                songs,
                ..About::default()
            }),
        );
    }
}

/// The menu of a station's tile, which a press plays; one not yet the listener's can be saved.
pub fn station_tile(ctx: &Ctx, station: Station, offers_save: bool) {
    let play = station.clone();
    let mut lines = vec![Line::new("Play", move |ctx| ctx.player.play_station(&play))];
    if offers_save {
        let station = station.clone();
        lines.push(Line::new("Save to my stations", move |ctx| {
            let station = station.clone();
            tell(ctx, "Saved", move |ctx| {
                Box::pin(async move {
                    let saved = ctx.source.saved_stations().await?;
                    if streams_one(&saved, std::slice::from_ref(&station.stream)) {
                        return Ok(());
                    }
                    let form = station_form(&station.name, &station.stream, "");
                    ctx.source.create_station(form).await
                })
            });
        }));
    }
    ctx.menus.show(
        ctx,
        Menu {
            title: station.name,
            lines,
            ..Menu::default()
        },
    );
}

/// The menu of an album's tile: its songs are asked for when it is opened.
pub fn album_tile(ctx: &Ctx, id: String) {
    tell(ctx, "", move |ctx| {
        Box::pin(async move {
            let album = ctx.source.album(&id).await?;
            let radio = format!("album:{id}");
            let extra = vec![Line::new("Start radio", move |ctx| {
                ctx.player.start_radio(radio.clone());
            })];
            open(
                &ctx,
                About {
                    title: album.album.name,
                    songs: album.song,
                    offers_play: true,
                    extra,
                    ..About::default()
                },
            );
            Ok(())
        })
    });
}

/// The menu of an artist's tile.
pub fn artist_tile(ctx: &Ctx, id: String) {
    let (opened, radio) = (id.clone(), format!("artist:{id}"));
    let lines = vec![
        Line::new("Open", move |ctx| {
            ctx.nav
                .open(ctx, Place::about(Route::Artist, opened.clone()));
        }),
        Line::new("Start radio", move |ctx| {
            ctx.player.start_radio(radio.clone())
        }),
    ];
    ctx.menus.show(
        ctx,
        Menu {
            title: "Artist".into(),
            lines,
            ..Menu::default()
        },
    );
}

/// The other ways to play what a page lists, under the arrow of its Play button.
pub fn play_ways(ctx: &Ctx, title: &str, songs: Vec<Child>) {
    if songs.is_empty() {
        return;
    }
    let songs = Rc::new(songs);
    let line = |label: &str, is_shuffled: bool, place: Option<QueuePlace>| {
        let songs = songs.clone();
        Line::new(label, move |ctx| {
            let mut songs = songs.to_vec();
            if is_shuffled {
                songs = shuffled(songs, seed());
            }
            match place {
                None => ctx.player.play_songs(songs, 0),
                Some(place) => {
                    ctx.player.add_songs(songs, place);
                    ctx.show_done("Added to the queue");
                }
            }
        })
    };
    let lines = vec![
        line("Shuffle now", true, None),
        line("Play next", false, Some(QueuePlace::Next)),
        line("Add to queue", false, Some(QueuePlace::Last)),
        line("Shuffle next", true, Some(QueuePlace::Next)),
        line("Shuffle last", true, Some(QueuePlace::Last)),
    ];
    ctx.menus.show(
        ctx,
        Menu {
            title: title.into(),
            lines,
            ..Menu::default()
        },
    );
}

/// What shuffling is settled by.
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |since| since.as_nanos() as u64)
}

/// The columns a table can show, each ticked while it does.
pub fn columns_menu(ctx: &Ctx, choices: Vec<(&'static str, bool)>, toggle: Toggle) {
    let lines = choices
        .iter()
        .enumerate()
        .map(|(at, &(label, is_shown))| {
            let (mut choices, toggle) = (choices.clone(), toggle.clone());
            choices[at].1 = !is_shown;
            Line::new(label, move |ctx| {
                toggle(ctx, at);
                columns_menu(ctx, choices.clone(), toggle.clone());
            })
            .looking(Look::Tick(is_shown))
        })
        .collect();
    ctx.menus.show(
        ctx,
        Menu {
            title: "Columns".into(),
            lines,
            ..Menu::default()
        },
    );
}

/// Runs a change and says how it went.
pub fn tell(
    ctx: &Ctx,
    done: &'static str,
    change: impl FnOnce(Ctx) -> std::pin::Pin<Box<dyn Future<Output = Result<(), SourceError>>>>
    + 'static,
) {
    let ctx = ctx.clone();
    let asked = change(ctx.clone());
    slint::spawn_local(async move {
        match asked.await {
            Ok(()) if done.is_empty() => {}
            Ok(()) => ctx.show_done(done),
            Err(error) => ctx.show_error(&error.to_string()),
        }
    })
    .expect("the event loop is running when a button is pressed");
}

fn title_of(songs: &[Child]) -> String {
    match songs {
        [song] => song.title.clone(),
        songs => format!("{} tracks", songs.len()),
    }
}

pub fn open(ctx: &Ctx, about: About) {
    if about.songs.is_empty() {
        return;
    }
    let about = Rc::new(about);
    show(ctx, &about);
}

fn show(ctx: &Ctx, about: &Rc<About>) {
    let songs = &about.songs;
    let mut lines = Vec::new();
    let adds = |label: &str, place: QueuePlace| {
        let about = about.clone();
        Line::new(label, move |ctx: &Ctx| {
            ctx.player.add_songs(about.songs.clone(), place);
            ctx.show_done("Added to the queue");
        })
    };
    if about.offers_play {
        let about = about.clone();
        lines.push(Line::new("Play now", move |ctx| {
            ctx.player.play_songs(about.songs.clone(), 0);
        }));
    }
    lines.extend(about.extra.iter().cloned());
    lines.push(adds("Play next", QueuePlace::Next));
    lines.push(adds("Add to queue", QueuePlace::Last));
    if let [song] = songs.as_slice() {
        let id = song.id.clone();
        lines.push(Line::new("Start radio", move |ctx| {
            ctx.player.start_radio(format!("song:{id}"));
        }));
        let loved = song.starred.is_some();
        let (id, about_) = (song.id.clone(), about.clone());
        lines.push(Line::new(
            if loved { "Unlove" } else { "Love" },
            move |ctx| {
                let (id, about) = (id.clone(), about_.clone());
                tell(ctx, "", move |ctx| {
                    Box::pin(async move {
                        ctx.source.set_track_loved(&id, !loved).await?;
                        ctx.player.remember_loved(&id, !loved);
                        changed(&ctx, &about);
                        Ok(())
                    })
                });
            },
        ));
        let about_ = about.clone();
        lines.push(Line::new("Rate", move |ctx| rate(ctx, &about_)).looking(Look::Submenu));
        for (label, place) in [
            ("Go to album", album_place(song)),
            ("Go to artist", artist_place(song)),
        ] {
            if let Some(place) = place {
                lines.push(Line::new(label, move |ctx| {
                    ctx.nav.open(ctx, place.clone())
                }));
            }
        }
        let song = song.clone();
        lines.push(Line::new("Details", move |ctx| {
            ctx.menus.details(ctx, &song)
        }));
    }
    let about_ = about.clone();
    lines.push(
        Line::new("Add to playlist", move |ctx| add_to_playlist(ctx, &about_))
            .looking(Look::Submenu),
    );
    if has_tags(ctx) {
        let about_ = about.clone();
        lines.push(
            Line::new("Tags", move |ctx| {
                tags(ctx, about_.songs.clone(), about_.is_low);
            })
            .looking(Look::Submenu),
        );
    }
    let about_ = about.clone();
    lines.push(Line::new("Download", move |ctx| {
        keep(ctx, about_.songs.clone())
    }));
    let title = if about.title.is_empty() {
        title_of(songs)
    } else {
        about.title.clone()
    };
    ctx.menus.show(
        ctx,
        Menu {
            title,
            lines,
            is_low: about.is_low,
            ..Menu::default()
        },
    );
}

fn has_tags(ctx: &Ctx) -> bool {
    ctx.ui()
        .is_some_and(|ui| ui.global::<ServerState>().get_has_tags())
}

fn changed(ctx: &Ctx, about: &About) {
    match &about.changed {
        Some(changed) => changed(ctx),
        None => ctx.nav.refresh(ctx),
    }
}

/// The stars of one song alone, for a page whose own menu has a "Rate" line.
pub fn rate_one(ctx: &Ctx, song: Child, changed: impl Fn(&Ctx) + 'static) {
    let (id, current) = (song.id.clone(), stars_of(song.user_rating));
    let about = Rc::new(About {
        changed: Some(Rc::new(changed)),
        ..About::default()
    });
    ctx.menus.show(
        ctx,
        Menu {
            title: song.title,
            stars: Some((
                current,
                Rc::new(move |ctx: &Ctx, pressed| {
                    set_rating(
                        ctx,
                        id.clone(),
                        after_press(current, pressed),
                        about.clone(),
                    );
                }),
            )),
            ..Menu::default()
        },
    );
}

fn rate(ctx: &Ctx, about: &Rc<About>) {
    let Some(song) = about.songs.first() else {
        return;
    };
    let (id, current) = (song.id.clone(), stars_of(song.user_rating));
    let (back, about_) = (about.clone(), about.clone());
    ctx.menus.show(
        ctx,
        Menu {
            title: song.title.clone(),
            lines: vec![Line::new("Rate", move |ctx| show(ctx, &back)).looking(Look::Back)],
            stars: Some((
                current,
                Rc::new(move |ctx: &Ctx, pressed| {
                    set_rating(
                        ctx,
                        id.clone(),
                        after_press(current, pressed),
                        about_.clone(),
                    );
                }),
            )),
            is_low: about.is_low,
        },
    );
}

fn set_rating(ctx: &Ctx, id: String, stars: u8, about: Rc<About>) {
    tell(ctx, "", move |ctx| {
        Box::pin(async move {
            ctx.source.set_rating(&id, stars).await?;
            ctx.player.remember_rating(&id, stars);
            changed(&ctx, &about);
            Ok(())
        })
    });
}

fn keep(ctx: &Ctx, songs: Vec<Child>) {
    tell(ctx, "Kept on this device", move |ctx| {
        Box::pin(async move {
            for song in songs {
                ctx.source.add_download(Item::Song(Box::new(song))).await?;
            }
            Ok(())
        })
    });
}

fn add_to_playlist(ctx: &Ctx, about: &Rc<About>) {
    let about = about.clone();
    tell(ctx, "", move |ctx| {
        Box::pin(async move {
            let playlists = playlist_targets(&ctx).await?;
            let back = about.clone();
            let mut lines =
                vec![Line::new("Add to playlist", move |ctx| show(ctx, &back)).looking(Look::Back)];
            lines.extend(playlists.into_iter().map(|playlist| {
                let (id, about) = (playlist.id, about.clone());
                Line::new(playlist.name, move |ctx| {
                    let (id, songs) = (id.clone(), about.songs.clone());
                    tell(ctx, "Added to the playlist", move |ctx| {
                        Box::pin(async move { ctx.source.add_to_playlist(&id, songs).await })
                    });
                })
            }));
            ctx.menus.show(
                &ctx,
                Menu {
                    title: title_of(&about.songs),
                    lines,
                    is_low: about.is_low,
                    ..Menu::default()
                },
            );
            Ok(())
        })
    });
}

/// The tags to tick for `songs`: one is ticked when every song carries it.
pub fn tags(ctx: &Ctx, songs: Vec<Child>, is_low: bool) {
    if !songs.is_empty() {
        show_tags(ctx, Rc::new(RefCell::new(songs)), is_low);
    }
}

fn carries(song: &Child, tag: &str) -> bool {
    song.tag_ids.iter().any(|carried| carried == tag)
}

fn show_tags(ctx: &Ctx, songs: Rc<RefCell<Vec<Child>>>, is_low: bool) {
    tell(ctx, "", move |ctx| {
        Box::pin(async move {
            let tags = ctx.source.tags().await?;
            let nodes = tag_nodes(&tags);
            let mut lines: Vec<Line> = tree(&nodes)
                .into_iter()
                .map(|((id, ..), _)| {
                    let checked = songs.borrow().iter().all(|song| carries(song, id));
                    tag_line(path(&nodes, id), id.to_owned(), checked, &songs, is_low)
                })
                .collect();
            let new_songs = songs.clone();
            lines.push(Line::new("New tag…", move |ctx| {
                ask_new_tag(ctx, new_songs.borrow().clone());
            }));
            let title = title_of(&songs.borrow());
            ctx.menus.show(
                &ctx,
                Menu {
                    title,
                    lines,
                    is_low,
                    ..Menu::default()
                },
            );
            Ok(())
        })
    });
}

fn tag_line(
    label: String,
    tag: String,
    checked: bool,
    songs: &Rc<RefCell<Vec<Child>>>,
    is_low: bool,
) -> Line {
    let songs = songs.clone();
    Line::new(label, move |ctx| {
        let (tag, songs) = (tag.clone(), songs.clone());
        // Only the songs that change are sent, so a second tag of a song is not added twice.
        let changing: Vec<String> = songs
            .borrow()
            .iter()
            .filter(|song| carries(song, &tag) == checked)
            .map(|song| song.id.clone())
            .collect();
        for song in songs.borrow_mut().iter_mut() {
            song.tag_ids.retain(|carried| *carried != tag);
            if !checked {
                song.tag_ids.push(tag.clone());
            }
        }
        tell(ctx, "", move |ctx| {
            Box::pin(async move {
                ctx.source.mark_songs(&tag, &changing, !checked).await?;
                show_tags(&ctx, songs, is_low);
                ctx.nav.refresh(&ctx);
                Ok(())
            })
        });
    })
    .looking(Look::Tick(checked))
}

fn ask_new_tag(ctx: &Ctx, songs: Vec<Child>) {
    ctx.menus.ask(
        ctx,
        Question {
            title: "New tag".into(),
            note: String::new(),
            name: Some(String::new()),
            action: "Create",
            is_danger: false,
            answer: Rc::new(move |ctx, name| {
                if name.is_empty() {
                    return;
                }
                let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
                tell(ctx, "Tagged", move |ctx| {
                    Box::pin(async move {
                        let tag = ctx.source.create_tag(&name, None).await?;
                        ctx.source.mark_songs(&tag, &ids, true).await?;
                        ctx.nav.refresh(&ctx);
                        Ok(())
                    })
                });
            }),
        },
    );
}
