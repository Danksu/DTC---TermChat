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
        write!(f, "{:?}", self)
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
            return InputAction::Command(Command::Unknown(raw.to_string()));
        }
        return InputAction::Command(Command::Search {
            query: query.to_string(),
            filters: parse_filters(query),
        });
    }
    if let Some(value) = raw.strip_prefix('>') {
        return if value.is_empty() {
            InputAction::Command(Command::Unknown(raw.to_string()))
        } else {
            InputAction::NavigateChannel(value.trim().to_string())
        };
    }
    if let Some(value) = raw.strip_prefix('<') {
        return if value.is_empty() {
            InputAction::Command(Command::Unknown(raw.to_string()))
        } else {
            InputAction::NavigateGuild(value.trim().to_string())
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
            return InputAction::Command(Command::Unknown(raw.to_string()));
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
        return Command::Unknown(String::new());
    };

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
        "raw" => Command::Raw(parts.next().unwrap_or_default().to_string()),
        "edit" => Command::Edit(parts.next().unwrap_or_default().to_string()),
        "delete" => Command::Delete(parts.next().unwrap_or_default().to_string()),
        "reply" => Command::Reply(parts.next().unwrap_or_default().to_string()),
        "react" => {
            let hex = parts.next().unwrap_or_default().to_string();
            let choice = parts.next().and_then(|value| value.parse::<usize>().ok());
            Command::React { hex, choice }
        }
        "fav" => parse_favorite(parts.collect()),
        _ => Command::Unknown(input.to_string()),
    }
}

fn parse_favorite(args: Vec<&str>) -> Command {
    match args.as_slice() {
        [] => Command::Favorites(FavoriteAction::List),
        ["+"] => Command::Favorites(FavoriteAction::AddCurrent),
        ["-", value] => Command::Favorites(FavoriteAction::Remove((*value).to_string())),
        [value] if value.starts_with('>') => {
            Command::Favorites(FavoriteAction::Enter(value[1..].to_string()))
        }
        ["+", rest @ ..] if !rest.is_empty() => {
            Command::Favorites(FavoriteAction::AddExplicit(rest.join(" ")))
        }
        _ => Command::Favorites(FavoriteAction::List),
    }
}

fn parse_filters(query: &str) -> Vec<(String, String)> {
    query
        .split_whitespace()
        .filter_map(|part| {
            let (key, value) = part.split_once(':')?;
            match key {
                "from" | "before" | "after" | "in" | "has" => {
                    Some((key.to_string(), value.to_string()))
                }
                _ => None,
            }
        })
        .collect()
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
}
