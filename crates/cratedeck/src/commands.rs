//! `play`, `skip` and `stop`. In this test build only the owner can use them.

// poise's generated argument parser has an unreachable branch for `#[rest] Option<String>`.
#![allow(unreachable_code)]

use std::{sync::Arc, time::Duration};

use anyhow::Context as _;
use cratedeck_audio::{ResolveError, is_web_link};
use poise::CreateReply;
use serenity::all::{ChannelId, Mentionable, UserId};
use songbird::tracks::Track;

use crate::{
    bot::{Context, Data},
    text::{self, ERROR, LOADING, SUCCESS, WARNING},
    voice::{self, Facts, Refusal},
};

/// What the queue remembers about each track.
pub struct Queued {
    pub title: String,
}

pub fn all() -> Vec<poise::Command<Arc<Data>, anyhow::Error>> {
    vec![play(), skip(), stop()]
}

pub async fn say(context: Context<'_>, message: impl AsRef<str>) -> anyhow::Result<()> {
    context.say(text::filter(message.as_ref())).await?;
    Ok(())
}

fn facts(context: Context<'_>) -> anyhow::Result<Facts> {
    let bot: UserId = context.serenity_context().cache.current_user().id;
    let guild = context.guild().context("server is not in the cache")?;
    let user = guild.voice_states.get(&context.author().id);
    Ok(Facts {
        user_channel: user.and_then(|state| state.channel_id),
        user_deafened: user.is_some_and(|state| state.deaf || state.self_deaf),
        bot_channel: guild
            .voice_states
            .get(&bot)
            .and_then(|state| state.channel_id),
        afk_channel: guild.afk_metadata.as_ref().map(|afk| afk.afk_channel_id),
    })
}

/// Applies the listening rule. `None` means the user has been told why not.
async fn listening(context: Context<'_>) -> anyhow::Result<Option<ChannelId>> {
    let refusal = match voice::listener_channel(facts(context)?) {
        Ok(channel) => return Ok(Some(channel)),
        Err(Refusal::NotListening(wanted)) => {
            let wanted = wanted.map_or_else(
                || "a voice channel".to_owned(),
                |channel| channel.mention().to_string(),
            );
            format!("{ERROR} You must be listening in {wanted} to use that!")
        }
        Err(Refusal::AfkChannel) => {
            format!("{ERROR} You cannot use that command in an AFK channel!")
        }
    };
    say(context, refusal).await?;
    Ok(None)
}

fn cannot_connect(channel: ChannelId) -> String {
    format!("{ERROR} I am unable to connect to {}!", channel.mention())
}

/// plays the provided song
#[poise::command(prefix_command, guild_only, owners_only)]
async fn play(context: Context<'_>, #[rest] input: Option<String>) -> anyhow::Result<()> {
    let guild = context.guild_id().context("not in a server")?;
    let data = context.data();
    let gate = data.gates.get(guild);
    let stops_before = gate.stops();

    let Some(channel) = listening(context).await? else {
        return Ok(());
    };
    let link = input.as_deref().map(str::trim).map(text::unbracket);
    let Some(link) = link.filter(|link| is_web_link(link)) else {
        let refusal = format!("{WARNING} Only links work in this test build.");
        return say(context, refusal).await;
    };
    let joined = {
        let _held = gate.lock.lock().await;
        voice::ensure_joined(data, guild, channel).await
    };
    if let Err(error) = joined {
        tracing::warn!("could not join voice: {error}");
        return say(context, cannot_connect(channel)).await;
    }

    let loading = context
        .say(text::filter(&format!("{LOADING} Loading... `[{link}]`")))
        .await?;
    let _in_turn = gate.loading.lock().await;
    let stopped = format!("{WARNING} Not played: stopped while loading.");
    if gate.stops() != stops_before {
        let edit = CreateReply::default().content(stopped);
        loading.edit(context, edit).await?;
        return Ok(());
    }
    let answer = match data.ytdlp.resolve(link).await {
        Err(ResolveError::Playlist) => {
            format!("{WARNING} Playlists do not work in this test build.")
        }
        Err(ResolveError::Failed(line)) => {
            tracing::warn!("yt-dlp failed: {line}");
            format!("{ERROR} Error loading: {}", text::reason(&line))
        }
        Err(error) => {
            tracing::warn!("could not load a link: {error}");
            format!("{ERROR} Error loading track.")
        }
        Ok(media) => {
            let _held = gate.lock.lock().await;
            if gate.stops() != stops_before {
                stopped
            } else {
                // The queue may have run out, and the bot left, while this one was loading.
                match voice::ensure_joined(data, guild, channel).await {
                    Err(error) => {
                        tracing::warn!("could not join voice: {error}");
                        cannot_connect(channel)
                    }
                    Ok(call) => {
                        let track = Track::new_with_data(
                            cratedeck_audio::input(&media, &data.http, &data.ffmpeg),
                            Arc::new(Queued {
                                title: media.title.clone(),
                            }),
                        );
                        let preload = media
                            .duration
                            .filter(|_| !media.is_live)
                            .map(|length| length.saturating_sub(Duration::from_secs(5)));
                        let mut call = call.lock().await;
                        call.enqueue_with_preload(track, preload);
                        let position = call.queue().len().saturating_sub(1);
                        let place = if position == 0 {
                            "to begin playing".to_owned()
                        } else {
                            format!(" to the queue at position {position}")
                        };
                        format!(
                            "{SUCCESS} Added **{}** (`{}`) {place}",
                            media.title,
                            text::length(media.duration, media.is_live)
                        )
                    }
                }
            }
        }
    };
    loading
        .edit(
            context,
            CreateReply::default().content(text::filter(&answer)),
        )
        .await?;
    Ok(())
}

/// votes to skip the current song
#[poise::command(prefix_command, guild_only, owners_only)]
async fn skip(context: Context<'_>, #[rest] _ignored: Option<String>) -> anyhow::Result<()> {
    let guild = context.guild_id().context("not in a server")?;
    let playing = || async {
        let call = context.data().songbird.get(guild)?;
        let call = call.lock().await;
        call.current_channel()?;
        call.queue().current()
    };
    if playing().await.is_none() {
        return say(
            context,
            format!("{ERROR} There must be music playing to use that!"),
        )
        .await;
    }
    if listening(context).await?.is_none() {
        return Ok(());
    }
    // The song may have ended while the checks ran.
    let Some(current) = playing().await else {
        return say(
            context,
            format!("{ERROR} There must be music playing to use that!"),
        )
        .await;
    };
    let title = current.data::<Queued>().title.clone();
    if let Some(call) = context.data().songbird.get(guild) {
        // The only failure is that the track has just ended, which is what was wanted.
        let _ = call.lock().await.queue().skip();
    }
    say(context, format!("{SUCCESS} Skipped **{title}**")).await
}

/// stops the current song and clears the queue
#[poise::command(prefix_command, guild_only, owners_only, aliases("leave"))]
async fn stop(context: Context<'_>, #[rest] _ignored: Option<String>) -> anyhow::Result<()> {
    let guild = context.guild_id().context("not in a server")?;
    let data = context.data();
    let gate = data.gates.get(guild);
    gate.record_stop();
    {
        let _held = gate.lock.lock().await;
        if let Some(call) = data.songbird.get(guild) {
            call.lock().await.queue().stop();
            if let Err(error) = data.songbird.remove(guild).await {
                tracing::warn!("could not leave voice: {error}");
            }
        }
    }
    say(
        context,
        format!("{SUCCESS} The player has stopped and the queue has been cleared."),
    )
    .await
}
