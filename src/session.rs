use crate::models::{Attachment, Channel, Favorite, Guild, Member, Message, Topic};
use chrono::Local;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct Session {
    pub bot_name: String,
    pub connected: bool,
    pub guilds: Vec<Guild>,
    pub current_guild: Option<usize>,
    pub current_channel: Option<usize>,
    pub current_topic: Option<usize>,
    pub members: Vec<Member>,
    pub favorites: Vec<Favorite>,
    pub message_map: HashMap<String, String>,
    pub input_history: Vec<String>,
    pub navigation_history: Vec<(usize, usize, Option<usize>)>,
    pub navigation_cursor: usize,
    pub scroll: usize,
    pub typing: bool,
    pub status: Option<String>,
    pub reply_target: Option<String>,
    next_local_message_id: u64,
}

impl Session {
    pub fn mock() -> Self {
        let now = Local::now();
        let rpg = Guild {
            id: "guild-rpg".into(),
            name: "RPG".into(),
            channels: vec![
                Channel {
                    id: "channel-geral".into(),
                    name: "geral".into(),
                    category: Some("Comunidade".into()),
                    can_send: true,
                    messages: vec![
                        message("m-1", "u-danilo", "Danilo", "Olá, mundo!", now),
                        message("m-2", "u-joao", "João", "**Tudo bem?**", now),
                        message_with_attachment(
                            "m-3",
                            "bot",
                            "RennerBot",
                            "Logs disponíveis.",
                            "regras.txt",
                            "https://example.invalid/regras.txt",
                            now,
                        ),
                    ],
                    topics: vec![Topic {
                        id: "topic-api".into(),
                        name: "Discussão API".into(),
                        messages: Vec::new(),
                    }],
                    last_activity: Some(now),
                    mentioned: true,
                    unread: 2,
                },
                Channel {
                    id: "channel-logs".into(),
                    name: "logs".into(),
                    category: Some("Desenvolvimento".into()),
                    can_send: false,
                    messages: vec![message(
                        "m-4",
                        "bot",
                        "RennerBot",
                        "Canal somente leitura.",
                        now,
                    )],
                    topics: Vec::new(),
                    last_activity: Some(now),
                    mentioned: false,
                    unread: 0,
                },
            ],
        };
        let testes = Guild {
            id: "guild-testes".into(),
            name: "Testes".into(),
            channels: vec![Channel {
                id: "channel-bot".into(),
                name: "bot".into(),
                category: Some("Bots".into()),
                can_send: true,
                messages: vec![message(
                    "m-5",
                    "u-maria",
                    "Maria",
                    "Teste de integração.",
                    now,
                )],
                topics: Vec::new(),
                last_activity: Some(now),
                mentioned: false,
                unread: 0,
            }],
        };
        let mut session = Self {
            bot_name: "RennerBot".into(),
            connected: true,
            guilds: vec![rpg, testes],
            current_guild: Some(0),
            current_channel: Some(0),
            current_topic: None,
            members: vec![
                Member {
                    id: "u-danilo".into(),
                    name: "Danilo".into(),
                    role: Some("Operador".into()),
                },
                Member {
                    id: "u-joao".into(),
                    name: "João".into(),
                    role: None,
                },
                Member {
                    id: "u-maria".into(),
                    name: "Maria".into(),
                    role: None,
                },
                Member {
                    id: "bot".into(),
                    name: "RennerBot".into(),
                    role: Some("Bot".into()),
                },
            ],
            next_local_message_id: 1,
            ..Self::default()
        };
        session.bot_name = "RennerBot".into();
        session.connected = true;
        session.current_guild = Some(0);
        session.current_channel = Some(0);
        session.navigation_history.push((0, 0, None));
        session.rebuild_message_map();
        session
    }

    pub fn current_guild(&self) -> Option<&Guild> {
        self.current_guild.and_then(|index| self.guilds.get(index))
    }

    pub fn current_channel(&self) -> Option<&Channel> {
        let guild = self.current_guild()?;
        self.current_channel
            .and_then(|index| guild.channels.get(index))
    }

    pub fn current_channel_mut(&mut self) -> Option<&mut Channel> {
        let guild_index = self.current_guild?;
        let channel_index = self.current_channel?;
        self.guilds
            .get_mut(guild_index)?
            .channels
            .get_mut(channel_index)
    }

    pub fn select_guild(&mut self, selector: &str) -> Result<(), String> {
        let index = resolve_index_or_name(
            &self
                .guilds
                .iter()
                .map(|guild| guild.name.as_str())
                .collect::<Vec<_>>(),
            selector,
        )
        .ok_or_else(|| format!("Servidor não encontrado: {selector}"))?;
        self.current_guild = Some(index);
        self.current_channel = Some(0);
        self.current_topic = None;
        self.scroll = 0;
        self.record_navigation();
        self.rebuild_message_map();
        Ok(())
    }

    pub fn select_channel(&mut self, selector: &str) -> Result<(), String> {
        let names: Vec<String> = self
            .current_guild()
            .map(|guild| {
                guild
                    .channels
                    .iter()
                    .map(|channel| channel.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let index = resolve_index_or_name(&name_refs, selector)
            .ok_or_else(|| format!("Canal não encontrado: {selector}"))?;
        self.current_channel = Some(index);
        self.current_topic = None;
        self.scroll = 0;
        self.record_navigation();
        self.rebuild_message_map();
        if let Some(channel) = self.current_channel_mut() {
            channel.unread = 0;
            channel.mentioned = false;
        }
        Ok(())
    }

    pub fn select_topic(&mut self, selector: &str) -> Result<(), String> {
        let names: Vec<String> = self
            .current_channel()
            .map(|channel| {
                channel
                    .topics
                    .iter()
                    .map(|topic| topic.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let index = resolve_index_or_name(&refs, selector)
            .ok_or_else(|| format!("Tópico não encontrado: {selector}"))?;
        self.current_topic = Some(index);
        self.scroll = 0;
        self.record_navigation();
        self.rebuild_message_map();
        Ok(())
    }

    pub fn create_topic(&mut self, name: &str) -> Result<(), String> {
        let topic_index = {
            let channel = self
                .current_channel_mut()
                .ok_or_else(|| "Nenhum canal selecionado.".to_string())?;
            let id = format!("topic-{}", channel.topics.len() + 1);
            channel.topics.push(Topic {
                id,
                name: name.to_string(),
                messages: Vec::new(),
            });
            channel.topics.len() - 1
        };
        self.current_topic = Some(topic_index);
        self.record_navigation();
        self.rebuild_message_map();
        Ok(())
    }

    pub fn go_back(&mut self) {
        if self.navigation_cursor > 0 {
            self.navigation_cursor -= 1;
            self.restore_navigation();
        }
    }

    pub fn go_forward(&mut self) {
        if self.navigation_cursor + 1 < self.navigation_history.len() {
            self.navigation_cursor += 1;
            self.restore_navigation();
        }
    }

    pub fn add_message(
        &mut self,
        author_id: &str,
        author_name: &str,
        content: String,
    ) -> Result<(), String> {
        let can_send = self
            .current_channel()
            .ok_or_else(|| "Nenhum canal selecionado.".to_string())?
            .can_send;
        if !can_send {
            return Err("Você não pode enviar mensagens neste canal.".into());
        }
        let reply_to = self.reply_target.take();
        let id = format!("local-{}", self.next_local_message_id);
        self.next_local_message_id = self.next_local_message_id.saturating_add(1);
        let channel = self
            .current_channel_mut()
            .ok_or_else(|| "Nenhum canal selecionado.".to_string())?;
        let now = Local::now();
        channel.messages.push(Message {
            id,
            author_id: author_id.into(),
            author_name: author_name.into(),
            content,
            edited: false,
            reply_to,
            attachments: Vec::new(),
            hex: None,
            created_at: Some(now),
        });
        channel.last_activity = Some(now);
        self.rebuild_message_map();
        Ok(())
    }

    pub fn rebuild_message_map(&mut self) {
        self.message_map.clear();
        let pairs: Vec<(String, String)> = {
            let Some(messages) = self.visible_messages_mut() else {
                return;
            };
            messages
                .iter_mut()
                .enumerate()
                .map(|(index, message)| {
                    let hex = format!("{:02X}", index + 1);
                    message.hex = Some(hex.clone());
                    (hex, message.id.clone())
                })
                .collect()
        };
        self.message_map.extend(pairs);
    }

    pub fn visible_messages(&self) -> Vec<&Message> {
        let Some(channel) = self.current_channel() else {
            return Vec::new();
        };
        if let Some(topic_index) = self.current_topic {
            return channel
                .topics
                .get(topic_index)
                .map(|topic| topic.messages.iter().collect())
                .unwrap_or_default();
        }
        channel.messages.iter().collect()
    }

    pub fn visible_messages_mut(&mut self) -> Option<&mut Vec<Message>> {
        let (Some(guild_index), Some(channel_index)) = (self.current_guild, self.current_channel)
        else {
            return None;
        };
        let topic_index = self.current_topic;
        let guild = self.guilds.get_mut(guild_index)?;
        let channel = guild.channels.get_mut(channel_index)?;
        if let Some(topic_index) = topic_index {
            return channel
                .topics
                .get_mut(topic_index)
                .map(|topic| &mut topic.messages);
        }
        Some(&mut channel.messages)
    }

    pub fn message_mut_by_hex(&mut self, hex: &str) -> Option<&mut Message> {
        let id = self.message_map.get(&hex.to_ascii_uppercase())?.clone();
        self.visible_messages_mut()?
            .iter_mut()
            .find(|message| message.id == id)
    }

    pub fn message_by_hex(&self, hex: &str) -> Option<&Message> {
        let id = self.message_map.get(&hex.to_ascii_uppercase())?;
        self.visible_messages()
            .into_iter()
            .find(|message| &message.id == id)
    }

    pub fn record_navigation(&mut self) {
        let (Some(guild), Some(channel)) = (self.current_guild, self.current_channel) else {
            return;
        };
        let context = (guild, channel, self.current_topic);
        if self.navigation_history.last().copied() == Some(context) {
            return;
        }
        self.navigation_history.truncate(self.navigation_cursor + 1);
        self.navigation_history.push(context);
        self.navigation_cursor = self.navigation_history.len() - 1;
    }

    fn restore_navigation(&mut self) {
        if let Some((guild, channel, topic)) =
            self.navigation_history.get(self.navigation_cursor).copied()
        {
            self.current_guild = Some(guild);
            self.current_channel = Some(channel);
            self.current_topic = topic;
            self.scroll = 0;
            self.rebuild_message_map();
        }
    }
}

fn resolve_index_or_name(names: &[&str], selector: &str) -> Option<usize> {
    if let Ok(number) = selector.parse::<usize>() {
        return number.checked_sub(1).filter(|index| *index < names.len());
    }
    names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(selector))
}

fn message(
    id: &str,
    author_id: &str,
    author_name: &str,
    content: &str,
    now: chrono::DateTime<Local>,
) -> Message {
    Message {
        id: id.into(),
        author_id: author_id.into(),
        author_name: author_name.into(),
        content: content.into(),
        edited: false,
        reply_to: None,
        attachments: Vec::new(),
        hex: None,
        created_at: Some(now),
    }
}

fn message_with_attachment(
    id: &str,
    author_id: &str,
    author_name: &str,
    content: &str,
    filename: &str,
    url: &str,
    now: chrono::DateTime<Local>,
) -> Message {
    Message {
        id: id.into(),
        author_id: author_id.into(),
        author_name: author_name.into(),
        content: content.into(),
        edited: false,
        reply_to: None,
        attachments: vec![Attachment {
            filename: filename.into(),
            url: url.into(),
        }],
        hex: None,
        created_at: Some(now),
    }
}

#[cfg(test)]
mod tests {
    use super::Session;

    #[test]
    fn missing_message_context_is_safe() {
        let mut session = Session::default();
        session.rebuild_message_map();
        assert!(session.visible_messages_mut().is_none());
        assert!(session.message_map.is_empty());
    }

    #[test]
    fn reply_target_survives_permission_failure() {
        let mut session = Session::mock();
        session
            .select_channel("2")
            .expect("mock channel must exist");
        session.reply_target = Some("01".into());
        let result = session.add_message("bot", "RennerBot", "não deve enviar".into());
        assert!(result.is_err());
        assert_eq!(session.reply_target.as_deref(), Some("01"));
    }

    #[test]
    fn invalid_topic_context_does_not_fall_back_to_channel_messages() {
        let mut session = Session::mock();
        session.current_topic = Some(usize::MAX);
        assert!(session.visible_messages().is_empty());
        assert!(session.visible_messages_mut().is_none());
    }

    #[test]
    fn local_message_ids_do_not_reuse_deleted_ids() {
        let mut session = Session::mock();
        session
            .add_message("bot", "RennerBot", "primeira".into())
            .unwrap();
        let first_id = session
            .visible_messages()
            .last()
            .expect("message exists")
            .id
            .clone();
        session
            .visible_messages_mut()
            .expect("context exists")
            .pop();
        session
            .add_message("bot", "RennerBot", "segunda".into())
            .unwrap();
        let second_id = session
            .visible_messages()
            .last()
            .expect("message exists")
            .id
            .clone();
        assert_ne!(first_id, second_id);
    }
}
