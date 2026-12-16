//! The person's own tags, which Fonoteca keeps; a server without them has none.

use opensubsonic::{Child, Client, Tag, TagUpdate};

use crate::next::server::ServerSource;
use crate::next::server::session::failed;
use crate::next::source::tags::TagSource;
use crate::next::source::{Reply, SourceError};

const TAGS: &str = "fonotecaTags";
/// What the server takes as the top level where a parent is asked for.
const TOP_LEVEL: &str = "";

impl ServerSource {
    /// Runs one change on the server, refusing it where the server keeps no tags.
    async fn change_tags<Done>(
        &self,
        change: impl AsyncFnOnce(&Client) -> opensubsonic::Result<Done>,
    ) -> Result<Done, SourceError> {
        let session = self.session()?;
        if !session.client.supports(TAGS) {
            return Err(SourceError("Your server keeps no tags.".into()));
        }
        change(&session.client).await.map_err(failed)
    }
}

impl TagSource for ServerSource {
    fn tags(&self) -> Reply<'_, Vec<Tag>> {
        Box::pin(async move {
            let session = self.session()?;
            let offered = session.client.supports(TAGS);
            let tags = session
                .read(async move |client| {
                    if offered {
                        Ok(client.get_tags().await?.tag)
                    } else {
                        Ok(Vec::new())
                    }
                })
                .await?;
            Ok(tags)
        })
    }

    fn tag_songs<'a>(&'a self, tag: &'a str) -> Reply<'a, Vec<Child>> {
        Box::pin(async move {
            let session = self.session()?;
            let id = tag.to_owned();
            let mut songs = session
                .read(async move |client| Ok(client.get_tag(&id).await?.song))
                .await?;
            session.covers.keep_songs(&mut songs).await;
            Ok(songs)
        })
    }

    fn create_tag<'a>(&'a self, name: &'a str, parent: Option<&'a str>) -> Reply<'a, String> {
        Box::pin(async move {
            self.change_tags(async |client| Ok(client.create_tag(name, parent).await?.id))
                .await
        })
    }

    fn rename_tag<'a>(&'a self, tag: &'a str, name: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            let update = TagUpdate {
                name: Some(name),
                ..TagUpdate::default()
            };
            self.change_tags(async |client| client.update_tag(tag, &update).await)
                .await
        })
    }

    fn mark_songs<'a>(&'a self, tag: &'a str, songs: &'a [String], on: bool) -> Reply<'a, ()> {
        Box::pin(async move {
            let ids: Vec<&str> = songs.iter().map(String::as_str).collect();
            let mut update = TagUpdate::default();
            if on {
                update.song_ids_to_add = &ids;
            } else {
                update.song_ids_to_remove = &ids;
            }
            self.change_tags(async |client| client.update_tag(tag, &update).await)
                .await
        })
    }

    fn move_tag<'a>(&'a self, tag: &'a str, parent: Option<&'a str>) -> Reply<'a, ()> {
        Box::pin(async move {
            let update = TagUpdate {
                parent_id: Some(parent.unwrap_or(TOP_LEVEL)),
                ..TagUpdate::default()
            };
            self.change_tags(async |client| client.update_tag(tag, &update).await)
                .await
        })
    }

    fn delete_tag<'a>(&'a self, tag: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.change_tags(async |client| client.delete_tag(tag).await)
                .await
        })
    }
}
