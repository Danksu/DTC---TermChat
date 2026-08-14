pub mod events;
pub mod gateway;
pub mod rest;

use anyhow::Result;
use tokio::sync::mpsc;
use twilight_gateway::Event;

pub use gateway::{DiscordGateway, GatewayEvent};
pub use rest::DiscordRest;

pub struct DiscordConnection {
    pub rest: DiscordRest,
    pub events: mpsc::Receiver<GatewayEvent>,
}

pub async fn connect(token: String) -> Result<DiscordConnection> {
    let rest = DiscordRest::new(token.clone());
    let (sender, receiver) = mpsc::channel::<GatewayEvent>(256);
    let gateway = DiscordGateway::new(token);
    tokio::spawn(async move {
        if let Err(error) = gateway.run(sender).await {
            tracing::warn!(error = %error, "Gateway encerrado");
        }
    });
    Ok(DiscordConnection {
        rest,
        events: receiver,
    })
}

pub fn event_debug(event: &Event) -> String {
    format!("{event:?}")
}
