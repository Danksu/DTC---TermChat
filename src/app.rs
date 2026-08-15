use crate::{
    cache::Cache,
    config::Config,
    markdown::render_markdown,
    models::{Favorite, Message},
    parser::{parse_input, Command, FavoriteAction, InputAction},
    session::Session,
    unicode::normalize_for_terminal,
};
use anyhow::{Context, Result};
use chrono::{Duration, Local};
use std::time::{Duration as StdDuration, Instant};

pub struct App {
    pub session: Session,
    pub cache: Cache,
    pub config: Config,
    pub input: String,
    pub view_override: Option<Vec<String>>,
    pub typing_started: Option<Instant>,
    pub pending_edit: Option<String>,
    pub last_message_sent: Option<String>,
    pub history_cursor: Option<usize>,
}

impl App {
    pub fn new() -> Result<Self> {
        let config = Config::load().context("não foi possível carregar a configuração do DTC")?;
        let mut session = Session::mock();
        session.favorites = config.favorites.clone();
        session.input_history = config.history.clone();
        let mut app = Self {
            session,
            cache: Cache::default(),
            config,
            input: String::new(),
            view_override: None,
            typing_started: None,
            pending_edit: None,
            last_message_sent: None,
            history_cursor: None,
        };
        app.refresh_messages();
        Ok(app)
    }

    pub fn submit(&mut self) {
        let raw = std::mem::take(&mut self.input);
        self.history_cursor = None;
        if raw.is_empty() {
            return;
        }
        self.session.input_history.push(raw.clone());
        if self.session.input_history.len() > 200 {
            let excess = self.session.input_history.len() - 200;
            self.session.input_history.drain(..excess);
        }
        self.config.history = self.session.input_history.clone();
        let persistence_error = self.config.save().err();
        self.execute(parse_input(&raw), raw);
        if let Some(error) = persistence_error {
            self.set_status(format!("Não foi possível salvar o histórico: {error}"));
        }
    }

    pub fn execute(&mut self, action: InputAction, raw: String) {
        match action {
            InputAction::SendMessage(text) => self.send_message(text),
            InputAction::NavigateGuild(selector) => {
                if let Err(error) = self.session.select_guild(&selector) {
                    self.set_status(error);
                } else {
                    self.view_override = None;
                    self.refresh_messages();
                }
            }
            InputAction::NavigateChannel(selector) => {
                if let Err(error) = self.session.select_channel(&selector) {
                    self.set_status(error);
                } else {
                    self.view_override = None;
                    self.refresh_messages();
                }
            }
            InputAction::TopicCreate(name) => {
                if let Err(error) = self.session.create_topic(&name) {
                    self.set_status(error);
                } else {
                    self.view_override = None;
                    self.refresh_messages();
                }
            }
            InputAction::TopicList => self.show_topics(),
            InputAction::TopicEnter(selector) => {
                if let Err(error) = self.session.select_topic(&selector) {
                    self.set_status(error);
                } else {
                    self.view_override = None;
                    self.refresh_messages();
                }
            }
            InputAction::HistoryBack => {
                self.session.go_back();
                self.view_override = None;
                self.refresh_messages();
            }
            InputAction::HistoryForward => {
                self.session.go_forward();
                self.view_override = None;
                self.refresh_messages();
            }
            InputAction::Typing => {
                self.session.typing = true;
                self.typing_started = Some(Instant::now());
                self.set_status("Digitando...".into());
            }
            InputAction::Command(command) => self.execute_command(command, raw),
        }
    }

    fn send_message(&mut self, mut text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(target) = self.pending_edit.take() {
            if let Some(message) = self.session.message_mut_by_hex(&target) {
                if message.author_id != "bot" {
                    self.input = text;
                    self.set_status("O bot não pode editar esta mensagem.".into());
                    self.pending_edit = Some(target);
                } else {
                    message.content = text;
                    message.edited = true;
                    self.session.rebuild_message_map();
                    self.set_status(format!("Mensagem {target} editada localmente (modo mock)."));
                    self.refresh_messages();
                }
            } else {
                self.input = text;
                self.set_status(format!("Mensagem {target} não encontrada."));
            }
            return;
        }
        text = self.replace_mentions(&text);
        let result = self
            .session
            .add_message("bot", &self.session.bot_name.clone(), text.clone());
        match result {
            Ok(()) => {
                self.session.typing = false;
                self.typing_started = None;
                self.last_message_sent = Some(text);
                self.view_override = None;
                self.refresh_messages();
            }
            Err(error) => {
                self.input = text;
                self.set_status(error);
            }
        }
    }

    fn execute_command(&mut self, command: Command, _raw: String) {
        match command {
            Command::Help => self.show_lines(help_lines()),
            Command::Servers => self.show_servers(),
            Command::Channels => self.show_channels(),
            Command::Users => self.show_users(),
            Command::Active => self.show_active(),
            Command::Favorites(action) => self.favorite_action(action),
            Command::Search { query, filters } => self.search(&query, &filters),
            Command::Up => {
                self.session.scroll = self.session.scroll.saturating_add(3);
                self.refresh_messages();
            }
            Command::Down => {
                self.session.scroll = self.session.scroll.saturating_sub(3);
                self.refresh_messages();
            }
            Command::Att => {
                self.session.rebuild_message_map();
                self.view_override = None;
                self.refresh_messages();
                self.set_status("Atualizado.".into());
            }
            Command::Info => self.show_info(),
            Command::Perms => self.show_perms(),
            Command::Id => self.show_ids(),
            Command::Conv => self.set_status("Convite não disponível no modo mock.".into()),
            Command::History => self.show_lines(
                self.session
                    .input_history
                    .iter()
                    .enumerate()
                    .map(|(i, item)| format!("{} {}", i + 1, item))
                    .collect(),
            ),
            Command::Clear => self.view_override = Some(Vec::new()),
            Command::Last => self.show_last(),
            Command::Raw(hex) => self.show_raw(&hex),
            Command::Edit(hex) => self.start_edit(&hex),
            Command::Delete(hex) => self.delete_message(&hex),
            Command::Reply(hex) => self.start_reply(&hex),
            Command::React { hex, choice } => self.react(&hex, choice),
            Command::Invalid(error) => self.set_status(error),
            Command::Unknown(value) => {
                self.set_status(format!("Comando inválido: !{value}. Use !help."))
            }
        }
    }

    fn show_servers(&mut self) {
        self.show_lines(
            self.session
                .guilds
                .iter()
                .enumerate()
                .map(|(i, guild)| format!("{} {}", i + 1, guild.name))
                .collect(),
        );
    }

    fn show_channels(&mut self) {
        let lines = self
            .session
            .current_guild()
            .map(|guild| {
                guild
                    .channels
                    .iter()
                    .enumerate()
                    .map(|(i, channel)| {
                        let activity = channel
                            .last_activity
                            .map(activity_label)
                            .unwrap_or_default();
                        let ping = if channel.mentioned { " !" } else { "" };
                        let unread = if channel.unread > 0 {
                            format!(" ({})", channel.unread)
                        } else {
                            String::new()
                        };
                        format!(
                            "{} {:<18}{}{} {}",
                            i + 1,
                            channel.name,
                            activity,
                            ping,
                            unread
                        )
                        .trim_end()
                        .to_string()
                    })
                    .collect()
            })
            .unwrap_or_else(|| vec!["Nenhum servidor selecionado.".into()]);
        self.show_lines(lines);
    }

    fn show_topics(&mut self) {
        let lines = self
            .session
            .current_channel()
            .map(|channel| {
                channel
                    .topics
                    .iter()
                    .enumerate()
                    .map(|(i, topic)| format!("{} {}", i + 1, topic.name))
                    .collect()
            })
            .unwrap_or_else(|| vec!["Nenhum canal selecionado.".into()]);
        self.show_lines(lines);
    }

    fn show_users(&mut self) {
        self.show_lines(
            self.session
                .members
                .iter()
                .enumerate()
                .map(|(i, member)| format!("{} {}", i + 1, member.name))
                .collect(),
        );
    }

    fn show_active(&mut self) {
        let mut channels: Vec<(String, String, Option<chrono::DateTime<Local>>)> = self
            .session
            .guilds
            .iter()
            .flat_map(|guild| {
                guild.channels.iter().map(move |channel| {
                    (
                        format!("{}/#{}", guild.name, channel.name),
                        channel.name.clone(),
                        channel.last_activity,
                    )
                })
            })
            .collect();
        channels.sort_by_key(|(_, _, time)| std::cmp::Reverse(*time));
        self.show_lines(
            std::iter::once("Chats mais recentemente ativos".into())
                .chain(
                    channels
                        .into_iter()
                        .take(10)
                        .enumerate()
                        .map(|(i, (context, _, time))| {
                            format!(
                                "{} {:<24} {}",
                                i + 1,
                                context,
                                time.map(activity_label).unwrap_or_default()
                            )
                        }),
                )
                .collect(),
        );
    }

    fn favorite_action(&mut self, action: FavoriteAction) {
        match action {
            FavoriteAction::List => self.show_lines(
                self.session
                    .favorites
                    .iter()
                    .enumerate()
                    .map(|(i, favorite)| {
                        format!(
                            "{} {}/#{}",
                            i + 1,
                            favorite.guild_name,
                            favorite.channel_name
                        )
                    })
                    .collect(),
            ),
            FavoriteAction::AddCurrent => {
                if let (Some(guild), Some(channel)) =
                    (self.session.current_guild(), self.session.current_channel())
                {
                    let favorite = Favorite {
                        guild_id: guild.id.clone(),
                        channel_id: channel.id.clone(),
                        guild_name: guild.name.clone(),
                        channel_name: channel.name.clone(),
                    };
                    let already_exists = self.session.favorites.iter().any(|item| {
                        item.guild_id == favorite.guild_id && item.channel_id == favorite.channel_id
                    });
                    if already_exists {
                        self.set_status("Favorito já existe.".into());
                    } else {
                        self.session.favorites.push(favorite);
                        self.config.favorites = self.session.favorites.clone();
                        self.persist_config("Favorito adicionado.");
                    }
                }
            }
            FavoriteAction::Remove(value) => match value
                .parse::<usize>()
                .ok()
                .and_then(|index| index.checked_sub(1))
            {
                Some(index) if index < self.session.favorites.len() => {
                    self.session.favorites.remove(index);
                    self.config.favorites = self.session.favorites.clone();
                    self.persist_config("Favorito removido.");
                }
                _ => self.set_status("Favorito inválido. Use !fav para listar favoritos.".into()),
            },
            FavoriteAction::Enter(value) => match value
                .parse::<usize>()
                .ok()
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| self.session.favorites.get(index).cloned())
            {
                Some(favorite) => {
                    if let Err(error) = self.session.select_guild(&favorite.guild_name) {
                        self.set_status(format!("Favorito inválido: {error}"));
                    } else if let Err(error) = self.session.select_channel(&favorite.channel_name) {
                        self.set_status(format!("Favorito inválido: {error}"));
                    } else {
                        self.view_override = None;
                        self.refresh_messages();
                    }
                }
                None => {
                    self.set_status("Favorito inválido. Use !fav para listar favoritos.".into())
                }
            },
            FavoriteAction::AddExplicit(value) => {
                let mut parts = value.split_whitespace();
                let guild_name = parts.next().unwrap_or_default();
                let channel_name = parts.next().unwrap_or_default().trim_start_matches('#');
                let guild = self
                    .session
                    .guilds
                    .iter()
                    .find(|guild| guild.name.eq_ignore_ascii_case(guild_name))
                    .cloned();
                let channel = guild
                    .as_ref()
                    .and_then(|guild| {
                        guild
                            .channels
                            .iter()
                            .find(|channel| channel.name.eq_ignore_ascii_case(channel_name))
                    })
                    .cloned();
                if let (Some(guild), Some(channel)) = (guild, channel) {
                    let favorite = Favorite {
                        guild_id: guild.id,
                        channel_id: channel.id,
                        guild_name: guild.name,
                        channel_name: channel.name,
                    };
                    if self.session.favorites.iter().any(|item| {
                        item.guild_id == favorite.guild_id && item.channel_id == favorite.channel_id
                    }) {
                        self.set_status("Favorito já existe.".into());
                    } else {
                        self.session.favorites.push(favorite);
                        self.config.favorites = self.session.favorites.clone();
                        self.persist_config("Favorito adicionado.");
                    }
                } else {
                    self.set_status("Servidor ou canal não encontrado.".into());
                }
            }
        }
    }

    fn search(&mut self, query: &str, filters: &[(String, String)]) {
        let unsupported: Vec<&str> = filters
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "from" | "in"))
            .map(|(key, _)| key.as_str())
            .collect();
        if !unsupported.is_empty() {
            self.set_status(format!(
                "Filtros ainda não implementados no modo mock: {}.",
                unsupported.join(", ")
            ));
            return;
        }

        let terms: Vec<String> = query
            .split_whitespace()
            .filter(|part| !part.contains(':'))
            .map(|part| normalize_for_terminal(part).to_lowercase())
            .collect();
        let from = filters
            .iter()
            .find(|(key, _)| key == "from")
            .map(|(_, value)| value.to_lowercase());
        let in_channel = filters
            .iter()
            .find(|(key, _)| key == "in")
            .map(|(_, value)| value.to_lowercase());
        let mut lines = vec![format!("Pesquisa: {query}")];
        for guild in &self.session.guilds {
            for channel in &guild.channels {
                if in_channel
                    .as_ref()
                    .is_some_and(|value| channel.name.to_lowercase() != *value)
                {
                    continue;
                }
                for message in &channel.messages {
                    let content = normalize_for_terminal(&message.content).to_lowercase();
                    let author = message.author_name.to_lowercase();
                    if !terms.iter().all(|term| content.contains(term)) {
                        continue;
                    }
                    if from.as_ref().is_some_and(|value| !author.contains(value)) {
                        continue;
                    }
                    lines.push(format!(
                        "{}/#{} [{}] {}: {}",
                        guild.name,
                        channel.name,
                        message.hex.clone().unwrap_or_else(|| "--".into()),
                        message.author_name,
                        message.content
                    ));
                }
            }
        }
        if lines.len() == 1 {
            lines.push("Nenhum resultado.".into());
        }
        self.show_lines(lines);
    }

    fn show_info(&mut self) {
        let lines = self
            .session
            .current_guild()
            .zip(self.session.current_channel())
            .map(|(guild, channel)| {
                vec![
                    format!("Servidor: {}", guild.name),
                    format!("Canal: {}", channel.name),
                    format!("Guild ID: {}", guild.id),
                    format!("Channel ID: {}", channel.id),
                    format!("Categoria: {}", channel.category.as_deref().unwrap_or("—")),
                    format!("Envio: {}", if channel.can_send { "OK" } else { "NÃO" }),
                ]
            })
            .unwrap_or_else(|| vec!["Contexto indisponível.".into()]);
        self.show_lines(lines);
    }

    fn show_perms(&mut self) {
        let can_send = self
            .session
            .current_channel()
            .map(|channel| channel.can_send)
            .unwrap_or(false);
        self.show_lines(vec![
            "Ler mensagens       SIMULADO".into(),
            "Histórico            SIMULADO".into(),
            format!(
                "Enviar mensagens     {} (mock)",
                if can_send { "OK" } else { "NÃO" }
            ),
            "Anexos               NÃO (mock)".into(),
            "Reações              SIMULADAS".into(),
            format!(
                "Criar tópicos        {} (mock)",
                if can_send { "OK" } else { "NÃO" }
            ),
        ]);
    }

    fn show_ids(&mut self) {
        let lines = self
            .session
            .current_guild()
            .zip(self.session.current_channel())
            .map(|(guild, channel)| {
                vec![
                    format!("Guild ID: {}", guild.id),
                    format!("Channel ID: {}", channel.id),
                    format!(
                        "Topic/Thread ID: {}",
                        self.session
                            .current_topic
                            .and_then(|index| channel.topics.get(index))
                            .map(|topic| topic.id.as_str())
                            .unwrap_or("—")
                    ),
                ]
            })
            .unwrap_or_default();
        self.show_lines(lines);
    }

    fn show_last(&mut self) {
        let lines: Vec<String> = self
            .session
            .visible_messages()
            .into_iter()
            .filter(|message| message.author_id == "bot")
            .map(format_message)
            .collect();
        self.show_lines(if lines.is_empty() {
            vec!["Nenhuma mensagem enviada pelo bot.".into()]
        } else {
            lines
        });
    }

    fn show_raw(&mut self, hex: &str) {
        match self.session.message_by_hex(hex) {
            Some(message) => self.show_lines(vec![format!(
                "[{}] {}",
                hex.to_ascii_uppercase(),
                message.content
            )]),
            None => self.set_status(format!(
                "Mensagem {} não encontrada.",
                hex.to_ascii_uppercase()
            )),
        }
    }

    fn start_edit(&mut self, hex: &str) {
        if self.session.message_by_hex(hex).is_none() {
            self.set_status(format!(
                "Mensagem {} não encontrada.",
                hex.to_ascii_uppercase()
            ));
            return;
        }
        self.pending_edit = Some(hex.to_ascii_uppercase());
        self.set_status(format!(
            "Digite o novo conteúdo para {} e pressione Enter.",
            hex.to_ascii_uppercase()
        ));
    }

    fn delete_message(&mut self, hex: &str) {
        let hex = hex.to_ascii_uppercase();
        let Some(id) = self.session.message_map.get(&hex).cloned() else {
            self.set_status(format!("Mensagem {hex} não encontrada."));
            return;
        };
        let Some(messages) = self.session.visible_messages_mut() else {
            self.set_status("Nenhum contexto de mensagem selecionado.".into());
            return;
        };
        if let Some(index) = messages.iter().position(|message| message.id == id) {
            messages.remove(index);
            self.session.rebuild_message_map();
            self.refresh_messages();
            self.set_status(format!("Mensagem {hex} removida localmente (modo mock)."));
        } else {
            self.set_status(format!("Mensagem {hex} não encontrada."));
        }
    }

    fn start_reply(&mut self, hex: &str) {
        if self.session.message_by_hex(hex).is_none() {
            self.set_status(format!(
                "Mensagem {} não encontrada.",
                hex.to_ascii_uppercase()
            ));
            return;
        }
        self.session.reply_target = Some(hex.to_ascii_uppercase());
        self.set_status(format!(
            "Próxima mensagem responderá a {} (modo mock).",
            hex.to_ascii_uppercase()
        ));
    }

    fn react(&mut self, hex: &str, choice: Option<usize>) {
        if self.session.message_by_hex(hex).is_none() {
            self.set_status(format!(
                "Mensagem {} não encontrada.",
                hex.to_ascii_uppercase()
            ));
            return;
        }
        match choice {
            Some(value) if (1..=5).contains(&value) => self.set_status(format!(
                "Reação {} apenas simulada para a mensagem {} (modo mock).",
                value,
                hex.to_ascii_uppercase()
            )),
            _ => self.show_lines(vec![
                format!("Reações disponíveis para {}", hex.to_ascii_uppercase()),
                "1 [like]".into(),
                "2 [ok]".into(),
                "3 [fire]".into(),
                "4 [heart]".into(),
                "5 [question]".into(),
            ]),
        }
    }

    fn persist_config(&mut self, success: &str) {
        match self.config.save() {
            Ok(()) => self.set_status(success.to_string()),
            Err(error) => {
                self.set_status(format!("Não foi possível salvar a configuração: {error}"))
            }
        }
    }

    fn show_lines(&mut self, lines: Vec<String>) {
        self.view_override = Some(lines);
        self.session.status = None;
    }

    fn set_status(&mut self, status: String) {
        self.session.status = Some(status);
    }

    fn replace_mentions(&self, text: &str) -> String {
        let mut output = text.to_string();
        for (index, member) in self.session.members.iter().enumerate() {
            output = output.replace(&format!("@{}", index + 1), &format!("<@{}>", member.id));
        }
        output
    }

    pub fn refresh_messages(&mut self) {
        self.session.rebuild_message_map();
        if self.view_override.is_some() {
            return;
        }
        let mut lines = Vec::new();
        let visible = self.session.visible_messages();
        let recent = self.cache.recent_refs(&visible);
        for message in recent.iter().rev().skip(self.session.scroll).rev() {
            lines.extend(format_message_lines(message));
        }
        if lines.is_empty() {
            lines.push("Nenhuma mensagem neste contexto.".into());
        }
        self.view_override = Some(lines);
    }

    pub fn body_lines(&self) -> Vec<String> {
        self.view_override.clone().unwrap_or_default()
    }

    pub fn header(&self) -> String {
        let guild = self
            .session
            .current_guild()
            .map(|guild| guild.name.as_str())
            .unwrap_or("—");
        let channel = self
            .session
            .current_channel()
            .map(|channel| channel.name.as_str())
            .unwrap_or("—");
        let topic = self
            .session
            .current_topic
            .and_then(|index| {
                self.session
                    .current_channel()
                    .and_then(|channel| channel.topics.get(index))
            })
            .map(|topic| format!(" > {}", topic.name))
            .unwrap_or_default();
        let unread = self
            .session
            .current_channel()
            .map(|channel| channel.unread)
            .unwrap_or(0);
        let unread_text = if unread > 0 {
            format!(" | {} não lidas", unread)
        } else {
            String::new()
        };
        format!(
            "{} > {}{}{} | {}",
            guild,
            channel,
            topic,
            unread_text,
            Local::now().format("%H:%M")
        )
    }

    pub fn footer(&self) -> String {
        if let Some(status) = &self.session.status {
            return format!("{}\n> {}", status, self.input);
        }
        if self.session.typing {
            return format!("Digitando...\n> {}", self.input);
        }
        format!("> {}", self.input)
    }

    pub fn tick(&mut self) {
        if self
            .typing_started
            .is_some_and(|started| started.elapsed() >= StdDuration::from_secs(30))
        {
            self.session.typing = false;
            self.typing_started = None;
            self.session.status = None;
        }
    }

    pub fn history_up(&mut self) {
        if self.session.input_history.is_empty() {
            return;
        }
        let next = self
            .history_cursor
            .map(|index| index.saturating_sub(1))
            .unwrap_or_else(|| self.session.input_history.len() - 1);
        self.history_cursor = Some(next);
        self.input = self.session.input_history[next].clone();
    }

    pub fn history_down(&mut self) {
        let Some(index) = self.history_cursor else {
            self.input.clear();
            return;
        };
        if let Some(next) = index
            .checked_add(1)
            .filter(|next| *next < self.session.input_history.len())
        {
            self.history_cursor = Some(next);
            self.input = self.session.input_history[next].clone();
        } else {
            self.history_cursor = None;
            self.input.clear();
        }
    }

    pub fn autocomplete(&mut self) {
        let prefix = self.input.clone();
        let mut options = Vec::new();
        if let Some(value) = prefix.strip_prefix('>') {
            options.extend(self.session.current_guild().into_iter().flat_map(|guild| {
                guild
                    .channels
                    .iter()
                    .filter(move |channel| {
                        channel
                            .name
                            .to_lowercase()
                            .starts_with(&value.to_lowercase())
                    })
                    .map(|channel| channel.name.clone())
            }));
        } else if let Some(value) = prefix.strip_prefix('<') {
            options.extend(
                self.session
                    .guilds
                    .iter()
                    .filter(|guild| guild.name.to_lowercase().starts_with(&value.to_lowercase()))
                    .map(|guild| guild.name.clone()),
            );
        } else if prefix.starts_with('!') {
            options.extend(
                help_command_names()
                    .into_iter()
                    .filter(|name| name.starts_with(prefix.trim_start_matches('!'))),
            );
        }
        if options.len() == 1 {
            self.input = if prefix.starts_with('!') {
                format!("!{}", options[0])
            } else if prefix.starts_with('>') {
                format!(">{}", options[0])
            } else {
                format!("<{}", options[0])
            };
        } else if !options.is_empty() {
            self.show_lines(
                options
                    .into_iter()
                    .map(|option| format!("  {}", option))
                    .collect(),
            );
        }
    }
}

fn format_message(message: &Message) -> String {
    format!(
        "[{}] {}: {}",
        message.hex.as_deref().unwrap_or("--"),
        message.author_name,
        render_markdown(&message.content)
    )
}

fn format_message_lines(message: &Message) -> Vec<String> {
    let mut lines = vec![
        format!("[{}]", message.hex.as_deref().unwrap_or("--")),
        format!(
            "{}{}",
            message.author_name,
            if message.edited { " (editada)" } else { "" }
        ),
        render_markdown(&message.content),
    ];
    for attachment in &message.attachments {
        lines.push(format!("{}\n{}", attachment.filename, attachment.url));
    }
    if let Some(reply) = &message.reply_to {
        lines.insert(0, format!("↳ resposta a {reply}"));
    }
    lines.push(String::new());
    lines
}

fn activity_label(time: chrono::DateTime<Local>) -> String {
    let age = Local::now().signed_duration_since(time);
    if age < Duration::minutes(1) {
        format!("{}s", age.num_seconds().max(0))
    } else if age < Duration::minutes(30) {
        format!("{}m", age.num_minutes())
    } else {
        "*".into()
    }
}

fn help_command_names() -> Vec<String> {
    vec![
        "help", "servers", "channels", "users", "active", "fav", "up", "down", "att", "info",
        "perms", "id", "conv", "history", "clear", "last", "raw", "edit", "delete", "reply",
        "react",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn help_lines() -> Vec<String> {
    vec![
        "Navegação",
        "  <servidor   <N",
        "  >canal      >N",
        "  <<          >>",
        "",
        "Tópicos",
        "  ^nome       ^N",
        "  ^*",
        "",
        "Mensagens",
        "  !edit HEX   !delete HEX",
        "  !reply HEX  !react HEX [N]",
        "  !raw HEX    !last",
        "",
        "Consulta",
        "  !servers    !channels",
        "  !users      !active",
        "  !info       !perms",
        "  !id         !history",
        "",
        "Favoritos",
        "  !fav        !fav +",
        "  !fav - N    !fav >N",
        "",
        "Utilidades",
        "  !att        !conv",
        "  !clear",
        "",
        "Pesquisa",
        "  ??? consulta...",
        "",
        "Estado",
        "  ;",
        "",
        "Prefixe uma linha com espaço para enviá-la literalmente.",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::App;
    use crate::{cache::Cache, config::Config, session::Session};

    fn test_app() -> App {
        App {
            session: Session::mock(),
            cache: Cache::default(),
            config: Config::default(),
            input: String::new(),
            view_override: None,
            typing_started: None,
            pending_edit: None,
            last_message_sent: None,
            history_cursor: None,
        }
    }

    #[test]
    fn command_history_moves_up_and_down() {
        let mut app = test_app();
        app.session.input_history = vec!["um".into(), "dois".into(), "três".into()];

        app.history_up();
        assert_eq!(app.input, "três");
        app.history_up();
        assert_eq!(app.input, "dois");
        app.history_down();
        assert_eq!(app.input, "três");
        app.history_down();
        assert!(app.input.is_empty());
    }
}

#[cfg(test)]
mod audit_tests {
    use super::App;
    use crate::{
        cache::Cache,
        config::Config,
        parser::{Command, InputAction},
        session::Session,
    };

    fn test_app() -> App {
        App {
            session: Session::mock(),
            cache: Cache::default(),
            config: Config::default(),
            input: String::new(),
            view_override: None,
            typing_started: None,
            pending_edit: None,
            last_message_sent: None,
            history_cursor: None,
        }
    }

    #[test]
    fn unsupported_search_filters_are_explicit() {
        let mut app = test_app();
        app.execute(
            InputAction::Command(Command::Search {
                query: "erro before:ontem".into(),
                filters: vec![("before".into(), "ontem".into())],
            }),
            "??? erro before:ontem".into(),
        );
        assert!(app
            .session
            .status
            .as_deref()
            .is_some_and(|status| status.contains("não implementados")));
    }

    #[test]
    fn permissions_view_labels_mock_capabilities() {
        let mut app = test_app();
        app.execute(InputAction::Command(Command::Perms), "!perms".into());
        let output = app.body_lines().join("\n");
        assert!(output.contains("SIMULADO"));
        assert!(output.contains("SIMULADAS"));
    }
}
