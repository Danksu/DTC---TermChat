use anyhow::{Context, Result};
use std::sync::Arc;
use twilight_http::{request::channel::reaction::RequestReactionType, Client};
use twilight_model::{
    channel::{message::Message, Channel},
    gateway::payload::incoming::Ready,
    guild::Member,
    id::{
        marker::{ChannelMarker, GuildMarker, MessageMarker},
        Id,
    },
    user::{CurrentUser, CurrentUserGuild},
};

#[derive(Clone)]
pub struct DiscordRest {
    pub client: Arc<Client>,
}

impl DiscordRest {
    pub fn new(token: String) -> Self {
        Self {
            client: Arc::new(Client::new(token)),
        }
    }

    pub async fn current_user(&self) -> Result<CurrentUser> {
        Ok(self.client.current_user().await?.model().await?)
    }

    pub async fn guilds(&self) -> Result<Vec<CurrentUserGuild>> {
        Ok(self.client.current_user_guilds().await?.model().await?)
    }

    pub async fn guild_channels(&self, guild_id: Id<GuildMarker>) -> Result<Vec<Channel>> {
        Ok(self.client.guild_channels(guild_id).await?.model().await?)
    }

    pub async fn guild_members(
        &self,
        guild_id: Id<GuildMarker>,
        limit: u16,
    ) -> Result<Vec<Member>> {
        Ok(self
            .client
            .guild_members(guild_id)
            .limit(limit)
            .await?
            .model()
            .await?)
    }

    pub async fn messages(
        &self,
        channel_id: Id<ChannelMarker>,
        limit: u16,
    ) -> Result<Vec<Message>> {
        Ok(self
            .client
            .channel_messages(channel_id)
            .limit(limit)
            .await?
            .model()
            .await?)
    }

    pub async fn send_message(
        &self,
        channel_id: Id<ChannelMarker>,
        content: &str,
        reply_to: Option<Id<MessageMarker>>,
    ) -> Result<Message> {
        let mut request = self.client.create_message(channel_id).content(content);
        if let Some(message_id) = reply_to {
            request = request.reply(message_id);
        }
        Ok(request.await?.model().await?)
    }

    pub async fn edit_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        content: &str,
    ) -> Result<Message> {
        Ok(self
            .client
            .update_message(channel_id, message_id)
            .content(Some(content))
            .await?
            .model()
            .await?)
    }

    pub async fn delete_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        self.client.delete_message(channel_id, message_id).await?;
        Ok(())
    }

    pub async fn react(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
    ) -> Result<()> {
        let reaction = RequestReactionType::Unicode { name: emoji };
        self.client
            .create_reaction(channel_id, message_id, &reaction)
            .await?;
        Ok(())
    }

    pub fn parse_id<T>(&self, value: &str, label: &str) -> Result<Id<T>> {
        let raw = value
            .parse::<u64>()
            .with_context(|| format!("{label} inválido"))?;
        Ok(Id::new(raw))
    }

    pub fn ready_name<'a>(&self, ready: &'a Ready) -> &'a str {
        &ready.user.name
    }
}
