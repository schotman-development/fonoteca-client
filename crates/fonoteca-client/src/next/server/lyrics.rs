//! The words of a song, as the server has them: timed lines where it keeps them that way.

use opensubsonic::{Child, Client, Line, LyricsList, StructuredLyrics};

use crate::next::server::ServerSource;
use crate::next::server::session::failed;
use crate::next::source::lyrics::LyricsSource;
use crate::next::source::{Reply, SourceError};
use crate::prefs;

const STRUCTURED_LYRICS: &str = "songLyrics";

impl LyricsSource for ServerSource {
    fn lyrics<'a>(&'a self, song: &'a Child) -> Reply<'a, LyricsList> {
        Box::pin(async move {
            let session = self.session()?;
            let server = words_of(&session.client, song).await;
            let has_words = |list: &LyricsList| {
                list.structured_lyrics
                    .iter()
                    .any(|one| !one.line.is_empty())
            };
            if server.as_ref().is_ok_and(has_words) || !prefs::load().look_up_lyrics {
                return server;
            }
            match crate::lyrics::words_from_lrclib(song).await {
                Some(found) => Ok(as_list(found)),
                None => server,
            }
        })
    }
}

async fn words_of(client: &Client, song: &Child) -> Result<LyricsList, SourceError> {
    if client.supports(STRUCTURED_LYRICS) {
        return client
            .get_lyrics_by_song_id(&song.id, false)
            .await
            .map_err(failed);
    }
    let plain = client
        .get_lyrics(song.artist.as_deref(), Some(&song.title))
        .await
        .map_err(failed)?;
    Ok(unsynced(&plain.value))
}

/// LRCLIB's words in the form the server's come in, with their times where it has them.
fn as_list(words: lrclib::Lyrics) -> LyricsList {
    let mut list = unsynced(&words.text);
    if words.timed.is_empty() {
        return list;
    }
    for found in &mut list.structured_lyrics {
        found.synced = true;
        found.line = words
            .timed
            .iter()
            .map(|timed| Line {
                start: Some(timed.seconds * 1000.0),
                value: timed.text.clone(),
            })
            .collect();
    }
    list
}

/// What older servers answer: the whole text, which has no times.
fn unsynced(text: &str) -> LyricsList {
    if text.trim().is_empty() {
        return LyricsList {
            structured_lyrics: Vec::new(),
        };
    }
    LyricsList {
        structured_lyrics: vec![StructuredLyrics {
            lang: "und".into(),
            synced: false,
            line: text
                .lines()
                .map(|value| Line {
                    start: None,
                    value: value.into(),
                })
                .collect(),
            display_artist: None,
            display_title: None,
            offset: None,
            kind: None,
            agents: Vec::new(),
            cue_line: Vec::new(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_becomes_one_unsynced_line_each() {
        let list = unsynced("first\nsecond");
        let lyrics = &list.structured_lyrics[0];
        assert!(!lyrics.synced);
        assert_eq!(lyrics.line.len(), 2);
        assert_eq!(lyrics.line[1].value, "second");
    }

    #[test]
    fn blank_text_is_no_lyrics() {
        assert!(unsynced("  \n").structured_lyrics.is_empty());
    }
}
