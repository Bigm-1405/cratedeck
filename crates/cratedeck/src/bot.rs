//! One bot: its Discord connection and its own state. Nothing here is global.

use std::{collections::HashSet, sync::Arc, time::Duration};

use anyhow::Context as _;
use cratedeck_audio::{Ffmpeg, YtDlp};
use poise::{FrameworkError, serenity_prelude as serenity};
use serenity::{GatewayError, GatewayIntents, Permissions};
use songbird::{SerenityInit, Songbird};

use crate::{
    commands,
    config::{Config, Token},
    text::{self, ERROR},
    voice::Gates,
};

pub struct Data {
    pub config: Config,
    pub songbird: Arc<Songbird>,
    pub http: reqwest::Client,
    pub ytdlp: YtDlp,
    pub ffmpeg: Ffmpeg,
    pub gates: Gates,
}

pub type Context<'a> = poise::Context<'a, Arc<Data>, anyhow::Error>;

/// The permissions the Java bot asks for (`RECOMMENDED_PERMS`).
pub fn invite_permissions() -> Permissions {
    Permissions::VIEW_CHANNEL
        | Permissions::SEND_MESSAGES
        | Permissions::READ_MESSAGE_HISTORY
        | Permissions::ADD_REACTIONS
        | Permissions::EMBED_LINKS
        | Permissions::ATTACH_FILES
        | Permissions::MANAGE_MESSAGES
        | Permissions::USE_EXTERNAL_EMOJIS
        | Permissions::CONNECT
        | Permissions::SPEAK
        | Permissions::CHANGE_NICKNAME
}

pub fn invite_link(application_id: u64) -> String {
    format!(
        "https://discord.com/oauth2/authorize?client_id={application_id}&scope=bot&permissions={}",
        invite_permissions().bits()
    )
}

const INTENTS: GatewayIntents = GatewayIntents::GUILDS
    .union(GatewayIntents::GUILD_MESSAGES)
    .union(GatewayIntents::DIRECT_MESSAGES)
    .union(GatewayIntents::MESSAGE_CONTENT)
    .union(GatewayIntents::GUILD_VOICE_STATES)
    .union(GatewayIntents::GUILD_MESSAGE_REACTIONS);

fn data(config: Config, songbird: Arc<Songbird>) -> anyhow::Result<Arc<Data>> {
    Ok(Arc::new(Data {
        songbird,
        http: reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()?,
        ytdlp: YtDlp {
            program: config.ytdlp_path.clone(),
            deno: config.deno_path.clone(),
            time_limit: Duration::from_secs(60),
        },
        ffmpeg: Ffmpeg {
            program: config.ffmpeg_path.clone(),
        },
        gates: Gates::default(),
        config,
    }))
}

fn framework(data: Arc<Data>) -> poise::Framework<Arc<Data>, anyhow::Error> {
    let options = poise::FrameworkOptions {
        commands: commands::all(),
        owners: HashSet::from([serenity::UserId::new(data.config.owner)]),
        allowed_mentions: Some(serenity::CreateAllowedMentions::new()),
        on_error: |error| Box::pin(on_error(error)),
        prefix_options: poise::PrefixFrameworkOptions {
            mention_as_prefix: false,
            case_insensitive_commands: true,
            execute_untracked_edits: false,
            stripped_dynamic_prefix: Some(|context, message, data: &Arc<Data>| {
                Box::pin(async move {
                    let bot = context.cache.current_user().id.get();
                    Ok(text::matched_prefix(
                        &message.content,
                        &data.config.prefix,
                        bot,
                    ))
                })
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    poise::Framework::builder()
        .options(options)
        // Only the configured owner counts, not the application's owner or team. This has to
        // be set here: the builder overwrites the same field in the options.
        .initialize_owners(false)
        .setup(move |_, ready, _| {
            Box::pin(async move {
                tracing::info!("connected as {}", ready.user.name);
                if ready.guilds.is_empty() {
                    tracing::warn!(
                        "this bot is not in any server yet. Invite it with: {}",
                        invite_link(ready.application.id.get())
                    );
                }
                Ok(data)
            })
        })
        .build()
}

pub async fn run(config: Config, token: Token) -> anyhow::Result<()> {
    let songbird = Songbird::serenity();
    let framework = framework(data(config, Arc::clone(&songbird))?);

    let mut client = serenity::Client::builder(token.expose(), INTENTS)
        .framework(framework)
        .register_songbird_with(Arc::clone(&songbird))
        .await
        .context("could not set up the Discord client")?;

    let shards = Arc::clone(&client.shard_manager);
    tokio::spawn(async move {
        stop_signal().await;
        tracing::info!("stopping");
        // Leaving voice drops the tracks, which kills their ffmpeg processes.
        let guilds: Vec<_> = songbird.iter().map(|(guild, _)| guild).collect();
        for guild in guilds {
            let _ = songbird.remove(guild).await;
        }
        shards.shutdown_all().await;
    });

    const BAD_TOKEN: &str = "Discord rejected the token. Copy it again from the Developer Portal";
    match client.start().await {
        Ok(()) => Ok(()),
        Err(serenity::Error::Gateway(GatewayError::InvalidAuthentication)) => {
            anyhow::bail!(BAD_TOKEN)
        }
        Err(serenity::Error::Http(error))
            if error.status_code().is_some_and(|code| code.as_u16() == 401) =>
        {
            anyhow::bail!(BAD_TOKEN)
        }
        Err(serenity::Error::Gateway(GatewayError::DisallowedGatewayIntents)) => {
            anyhow::bail!(
                "Discord refused the intents. Turn on \"Message Content Intent\" on the Bot page \
                 of the Developer Portal"
            )
        }
        Err(error) => Err(error).context("could not talk to Discord"),
    }
}

async fn stop_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut terminate) => tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        },
        Err(error) => {
            tracing::warn!("cannot listen for SIGTERM: {error}");
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

async fn on_error(error: FrameworkError<'_, Arc<Data>, anyhow::Error>) {
    match error {
        // The Java bot says nothing to people who may not use a command.
        FrameworkError::NotAnOwner { .. } | FrameworkError::UnknownCommand { .. } => {}
        FrameworkError::GuildOnly { ctx, .. } => {
            let text = format!("{ERROR} This command cannot be used in direct messages");
            if let Err(error) = commands::say(ctx, text).await {
                tracing::warn!("could not reply: {error}");
            }
        }
        other => tracing::error!("command problem: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_configured_owner_is_an_owner() {
        let config = toml::from_str("owner = 5").unwrap();
        let framework = framework(data(config, Songbird::serenity()).unwrap());
        let options = framework.options();
        assert!(!options.initialize_owners);
        assert_eq!(options.owners, HashSet::from([serenity::UserId::new(5)]));
        assert!(
            options
                .commands
                .iter()
                .all(|c| c.owners_only && c.guild_only)
        );
    }

    #[test]
    fn the_invite_link_asks_for_the_java_permissions_and_no_more() {
        assert_eq!(invite_permissions().bits(), 70_642_752);
        assert!(!invite_permissions().administrator());
        assert_eq!(
            invite_link(7),
            "https://discord.com/oauth2/authorize?client_id=7&scope=bot&permissions=70642752"
        );
    }
}
