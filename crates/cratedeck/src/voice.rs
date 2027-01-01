//! Joining and leaving voice channels.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

use async_trait::async_trait;
use serenity::all::{ChannelId, GuildId};
use songbird::{Call, Event, EventContext, EventHandler, TrackEvent, error::JoinResult};

use crate::bot::Data;

/// Per-server lock, so "the queue ended, leave" cannot cross "a song is about to start".
#[derive(Default)]
pub struct Gate {
    pub lock: tokio::sync::Mutex<()>,
    /// Held while a link is looked up, so songs are queued in the order they were asked for.
    /// tokio's mutex is first come, first served.
    pub loading: tokio::sync::Mutex<()>,
    /// Counts `stop` commands, so a song still loading when `stop` arrives is not played.
    stops: AtomicU64,
}

impl Gate {
    pub fn stops(&self) -> u64 {
        self.stops.load(Ordering::SeqCst)
    }

    pub fn record_stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
pub struct Gates(Mutex<HashMap<GuildId, Arc<Gate>>>);

impl Gates {
    pub fn get(&self, guild: GuildId) -> Arc<Gate> {
        let mut gates = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(gates.entry(guild).or_default())
    }
}

/// What the cache knows about the people involved in a music command.
#[derive(Debug, Clone, Copy, Default)]
pub struct Facts {
    pub user_channel: Option<ChannelId>,
    pub user_deafened: bool,
    pub bot_channel: Option<ChannelId>,
    pub afk_channel: Option<ChannelId>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Holds the channel the user has to be in, if the bot is already in one.
    NotListening(Option<ChannelId>),
    AfkChannel,
}

/// The Java bot's "you must be listening" rule. Returns the user's channel.
pub fn listener_channel(facts: Facts) -> Result<ChannelId, Refusal> {
    let refused = Refusal::NotListening(facts.bot_channel);
    let Some(channel) = facts.user_channel else {
        return Err(refused);
    };
    if facts.user_deafened || facts.bot_channel.is_some_and(|bot| bot != channel) {
        return Err(refused);
    }
    if facts.afk_channel == Some(channel) {
        return Err(Refusal::AfkChannel);
    }
    Ok(channel)
}

/// Returns the server's call, connected to `channel`. Hold the server's gate while calling.
pub async fn ensure_joined(
    data: &Arc<Data>,
    guild: GuildId,
    channel: ChannelId,
) -> JoinResult<Arc<tokio::sync::Mutex<Call>>> {
    let call = data.songbird.get_or_insert(guild);
    {
        let mut call = call.lock().await;
        if call.current_channel() != Some(channel.into()) {
            call.remove_all_global_events();
            call.add_global_event(
                Event::Track(TrackEvent::End),
                LeaveWhenIdle {
                    data: Arc::downgrade(data),
                    guild,
                },
            );
            call.add_global_event(Event::Track(TrackEvent::Error), LogTrackError);
        }
    }
    match data.songbird.join(guild, channel).await {
        Ok(call) => Ok(call),
        Err(error) => {
            let _ = data.songbird.remove(guild).await;
            Err(error)
        }
    }
}

/// Leaves voice if nothing is queued. Dropping the call also drops every track, which is
/// what kills the `ffmpeg` processes behind them.
async fn leave_if_idle(data: &Data, guild: GuildId) {
    let gate = data.gates.get(guild);
    let _held = gate.lock.lock().await;
    let Some(call) = data.songbird.get(guild) else {
        return;
    };
    let idle = call.lock().await.queue().is_empty();
    if idle && let Err(error) = data.songbird.remove(guild).await {
        tracing::warn!("could not leave voice: {error}");
    }
}

struct LeaveWhenIdle {
    data: Weak<Data>,
    guild: GuildId,
}

#[async_trait]
impl EventHandler for LeaveWhenIdle {
    async fn act(&self, _: &EventContext<'_>) -> Option<Event> {
        if let Some(data) = self.data.upgrade() {
            let guild = self.guild;
            tokio::spawn(async move { leave_if_idle(&data, guild).await });
        }
        None
    }
}

struct LogTrackError;

#[async_trait]
impl EventHandler for LogTrackError {
    async fn act(&self, context: &EventContext<'_>) -> Option<Event> {
        if let EventContext::Track(tracks) = context {
            for (state, handle) in *tracks {
                tracing::error!(
                    "could not play \"{}\": {:?}",
                    handle.data::<crate::commands::Queued>().title,
                    state.playing
                );
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ChannelId = ChannelId::new(1);
    const B: ChannelId = ChannelId::new(2);

    fn facts(user: Option<ChannelId>, bot: Option<ChannelId>) -> Facts {
        Facts {
            user_channel: user,
            bot_channel: bot,
            ..Facts::default()
        }
    }

    #[test]
    fn the_listening_rule() {
        assert_eq!(listener_channel(facts(Some(A), None)), Ok(A));
        assert_eq!(listener_channel(facts(Some(A), Some(A))), Ok(A));
        assert_eq!(
            listener_channel(facts(None, None)),
            Err(Refusal::NotListening(None))
        );
        assert_eq!(
            listener_channel(facts(Some(B), Some(A))),
            Err(Refusal::NotListening(Some(A)))
        );
        let deafened = Facts {
            user_deafened: true,
            ..facts(Some(A), Some(A))
        };
        assert_eq!(
            listener_channel(deafened),
            Err(Refusal::NotListening(Some(A)))
        );
        let afk = Facts {
            afk_channel: Some(A),
            ..facts(Some(A), None)
        };
        assert_eq!(listener_channel(afk), Err(Refusal::AfkChannel));
    }

    /// rustls picks its crypto library while running, and panics if the build holds none or two.
    /// A dependency update could do that and stop the bot from joining any channel, which no
    /// other test would notice.
    #[tokio::test]
    async fn the_voice_driver_can_start_an_encrypted_connection() {
        use songbird::id;
        use tokio::io::AsyncReadExt;

        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = server.local_addr().unwrap().to_string();
        let first_byte = tokio::spawn(async move {
            let (mut socket, _) = server.accept().await.unwrap();
            socket.read_u8().await.unwrap()
        });
        let id = std::num::NonZeroU64::MIN;
        // One retry instead of five: the dummy server only answers once.
        let retry = songbird::driver::retry::Retry {
            retry_limit: Some(std::num::NonZeroU8::MIN),
            ..Default::default()
        };
        let config = songbird::Config::default()
            .driver_retry(retry)
            .driver_timeout(Some(std::time::Duration::from_secs(2)));
        let mut driver = songbird::Driver::new(config);
        let joined = driver.connect(songbird::ConnectionInfo {
            channel_id: id::ChannelId(id),
            endpoint,
            guild_id: id::GuildId(id),
            session_id: "session".to_owned(),
            token: "token".to_owned(),
            user_id: id::UserId(id),
        });
        let limit = std::time::Duration::from_secs(30);
        // 22 opens a TLS handshake.
        let first_byte = tokio::time::timeout(limit, first_byte).await;
        assert_eq!(
            first_byte.expect("never connected").expect("sent nothing"),
            22
        );
        assert!(joined.await.is_err());
    }

    #[test]
    fn gates_are_per_server_and_count_stops() {
        let gates = Gates::default();
        let first = gates.get(GuildId::new(1));
        first.record_stop();
        assert_eq!(gates.get(GuildId::new(1)).stops(), 1);
        assert_eq!(gates.get(GuildId::new(2)).stops(), 0);
    }
}
