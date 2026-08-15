use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputAction {
    SendMessage(String),
    NavigateGuild(String),
    NavigateChannel(String),
    TopicCreate(String),
    TopicList,
    TopicEnter(String),
    HistoryBack,
    HistoryForward,
    Typing,
    Command(Command),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Servers,
    Channels,
    Users,
    Active,
    Favorites(FavoriteAction),
    Search {
        query: String,
        filters: Vec<(String, String)>,
    },
    Up,
    Down,
    Att,
    Info,
    Perms,
    Id,
    Conv,
    History,
    Clear,
    Last,
    Raw(String),
    Edit(String),
    Delete(String),
    Reply(String),
    React {
        hex: String,
        choice: Option<usize>,
    },
    Invalid(String),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FavoriteAction {
    List,
    AddCurrent,
    AddExplicit(String),
    Remove(String),
    Enter(String),
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

pub fn parse_input(raw: &str) -> InputAction {
    if raw.is_empty() {
        return InputAction::SendMessage(String::new());
    }

    if let Some(literal) = raw.strip_prefix(' ') {
        return InputAction::SendMessage(literal.to_string());
    }

    if raw == "<<" {
        return InputAction::HistoryBack;
    }
    if raw == ">>" {
        return InputAction::HistoryForward;
    }
    if raw == ";" {
        return InputAction::Typing;
    }
    if let Some(value) = raw.strip_prefix("???") {
        let query = value.trim();
        if query.is_empty() {
            return InputAction::Command(Command::Invalid(
                "Uso: ??? consulta [filtros]".to_string(),
            ));
        }
        return match parse_filters(query) {
            Ok(filters) => InputAction::Command(Command::Search {
                query: query.to_string(),
                filters,
            }),
            Err(error) => InputAction::Command(Command::Invalid(error)),
        };
    }
    if let Some(value) = raw.strip_prefix('>') {
        let selector = value.trim();
        return if selector.is_empty() {
            InputAction::Command(Command::Invalid("Uso: >canal ou >N".to_string()))
        } else {
            InputAction::NavigateChannel(selector.to_string())
        };
    }
    if let Some(value) = raw.strip_prefix('<') {
        let selector = value.trim();
        return if selector.is_empty() {
            InputAction::Command(Command::Invalid("Uso: <servidor ou <N".to_string()))
        } else {
            InputAction::NavigateGuild(selector.to_string())
        };
    }
    if let Some(value) = raw.strip_prefix('^') {
        let value = value.trim();
        if value == "*" {
            return InputAction::TopicList;
        }
        if value.chars().all(|c| c.is_ascii_digit()) && !value.is_empty() {
            return InputAction::TopicEnter(value.to_string());
        }
        if value.is_empty() {
            return InputAction::Command(Command::Invalid("Uso: ^nome, ^N ou ^*".to_string()));
        }
        return InputAction::TopicCreate(value.to_string());
    }
    if let Some(value) = raw.strip_prefix('!') {
        return InputAction::Command(parse_command(value.trim()));
    }

    InputAction::SendMessage(raw.to_string())
}

fn parse_command(input: &str) -> Command {
    let mut parts = input.split_whitespace();
    let Some(name) = parts.next() else {
        return Command::Invalid("Digite !help para listar os comandos.".to_string());
    };
    let args: Vec<&str> = parts.collect();

    match name.to_ascii_lowercase().as_str() {
        "help" => Command::Help,
        "servers" => Command::Servers,
        "channels" => Command::Channels,
        "users" => Command::Users,
        "active" => Command::Active,
        "up" => Command::Up,
        "down" => Command::Down,
        "att" => Command::Att,
        "info" => Command::Info,
        "perms" => Command::Perms,
        "id" => Command::Id,
        "conv" => Command::Conv,
        "history" => Command::History,
        "clear" => Command::Clear,
        "last" => Command::Last,
        "raw" => single_hex_command("raw", &args).map_or_else(Command::Invalid, Command::Raw),
        "edit" => single_hex_command("edit", &args).map_or_else(Command::Invalid, Command::Edit),
        "delete" => {
            single_hex_command("delete", &args).map_or_else(Command::Invalid, Command::Delete)
        }
        "reply" => single_hex_command("reply", &args).map_or_else(Command::Invalid, Command::Reply),
        "react" => parse_react(&args),
        "fav" => parse_favorite(&args),
        _ => Command::Unknown(input.to_string()),
    }
}

fn single_hex_command(name: &str, args: &[&str]) -> Result<String, String> {
    match args {
        [hex] if is_hex_reference(hex) => Ok((*hex).to_ascii_uppercase()),
        [_] => Err(format!("Referência de mensagem inválida. Use !{name} HEX.")),
        _ => Err(format!("Uso: !{name} HEX")),
    }
}

fn parse_react(args: &[&str]) -> Command {
    let Some(hex) = args.first() else {
        return Command::Invalid("Uso: !react HEX [N]".to_string());
    };
    if !is_hex_reference(hex) {
        return Command::Invalid(format!("Referência de mensagem inválida: {hex}"));
    }
    match args {
        [_] => Command::React {
            hex: hex.to_ascii_uppercase(),
            choice: None,
        },
        [_, choice] => match choice.parse::<usize>() {
            Ok(value) if (1..=5).contains(&value) => Command::React {
                hex: hex.to_ascii_uppercase(),
                choice: Some(value),
            },
            _ => Command::Invalid("A reação deve ser um número de 1 a 5.".to_string()),
        },
        _ => Command::Invalid("Uso: !react HEX [N]".to_string()),
    }
}

fn parse_favorite(args: &[&str]) -> Command {
    match args {
        [] => Command::Favorites(FavoriteAction::List),
        ["+"] => Command::Favorites(FavoriteAction::AddCurrent),
        ["-", value] => Command::Favorites(FavoriteAction::Remove((*value).to_string())),
        [value] if value.starts_with('>') && value.len() > 1 => {
            Command::Favorites(FavoriteAction::Enter(value[1..].to_string()))
        }
        ["+", guild, channel] => {
            Command::Favorites(FavoriteAction::AddExplicit(format!("{guild} {channel}")))
        }
        ["+", ..] => {
            Command::Invalid("Uso: !fav + GUILD #CHANNEL (sem argumentos extras)".to_string())
        }
        _ => Command::Invalid(
            "Uso: !fav, !fav +, !fav + GUILD #CHANNEL, !fav - N ou !fav >N".to_string(),
        ),
    }
}

fn parse_filters(query: &str) -> Result<Vec<(String, String)>, String> {
    let mut filters = Vec::new();
    for part in query.split_whitespace().filter(|part| part.contains(':')) {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        if !matches!(key, "from" | "before" | "after" | "in" | "has") {
            return Err(format!("Filtro desconhecido: {key}:"));
        }
        if value.is_empty() {
            return Err(format!("Filtro vazio: {key}:"));
        }
        filters.push((key.to_string(), value.to_string()));
    }
    Ok(filters)
}

fn is_hex_reference(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 4
        && value.chars().all(|character| character.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leading_space_is_literal_escape() {
        assert_eq!(
            parse_input(" >geral"),
            InputAction::SendMessage(">geral".into())
        );
        assert_eq!(
            parse_input(" ??? teste"),
            InputAction::SendMessage("??? teste".into())
        );
    }

    #[test]
    fn official_prefixes_parse() {
        assert_eq!(
            parse_input(">geral"),
            InputAction::NavigateChannel("geral".into())
        );
        assert_eq!(
            parse_input("<RPG"),
            InputAction::NavigateGuild("RPG".into())
        );
        assert_eq!(parse_input("^*"), InputAction::TopicList);
        assert_eq!(parse_input("^2"), InputAction::TopicEnter("2".into()));
        assert_eq!(parse_input(";"), InputAction::Typing);
        assert_eq!(parse_input("<<"), InputAction::HistoryBack);
    }

    #[test]
    fn searches_preserve_filters() {
        assert_eq!(
            parse_input("??? dragão from:Danilo before:ontem"),
            InputAction::Command(Command::Search {
                query: "dragão from:Danilo before:ontem".into(),
                filters: vec![
                    ("from".into(), "Danilo".into()),
                    ("before".into(), "ontem".into())
                ],
            })
        );
    }

    #[test]
    fn malformed_commands_are_rejected() {
        assert!(matches!(
            parse_input("!edit"),
            InputAction::Command(Command::Invalid(_))
        ));
        assert!(matches!(
            parse_input("!react ZZ"),
            InputAction::Command(Command::Invalid(_))
        ));
        assert!(matches!(
            parse_input("!fav - abc"),
            InputAction::Command(Command::Favorites(FavoriteAction::Remove(_)))
        ));
        assert!(matches!(
            parse_input("!fav nonsense"),
            InputAction::Command(Command::Invalid(_))
        ));
        assert!(matches!(
            parse_input("!fav + RPG #geral extra"),
            InputAction::Command(Command::Invalid(_))
        ));
        assert!(matches!(
            parse_input("??? x unknown:y"),
            InputAction::Command(Command::Invalid(_))
        ));
    }
}
