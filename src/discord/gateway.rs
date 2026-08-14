use anyhow::Result;
use tokio::sync::mpsc;
use twilight_gateway::{Event, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _};

#[derive(Debug)]
pub enum GatewayEvent {
    Discord(Box<Event>),
    ConnectionLost(String),
}

pub struct DiscordGateway {
    shard: Shard,
}

impl DiscordGateway {
    pub fn new(token: String) -> Self {
        let intents = Intents::GUILDS
            | Intents::GUILD_MESSAGES
            | Intents::MESSAGE_CONTENT
            | Intents::GUILD_MESSAGE_REACTIONS
            | Intents::GUILD_MEMBERS;
        Self {
            shard: Shard::new(ShardId::ONE, token, intents),
        }
    }

    pub async fn run(mut self, sender: mpsc::Sender<GatewayEvent>) -> Result<()> {
        while let Some(result) = self.shard.next_event(EventTypeFlags::all()).await {
            match result {
                Ok(event) => {
                    if sender
                        .send(GatewayEvent::Discord(Box::new(event)))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    tracing::warn!(error = %message, "falha ao receber evento do Gateway");
                    if sender
                        .send(GatewayEvent::ConnectionLost(message))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
        Ok(())
    }
}
