pub fn render_markdown(input: &str) -> String {
    let mut output = strip_terminal_controls(input);
    output = output.replace("```", "");
    output = replace_wrapped(&output, "**", "\u{001b}[1m", "\u{001b}[0m");
    output = replace_wrapped(&output, "__", "\u{001b}[4m", "\u{001b}[0m");
    output = replace_wrapped(&output, "~~", "\u{001b}[9m", "\u{001b}[0m");
    output = replace_wrapped(&output, "*", "\u{001b}[3m", "\u{001b}[0m");
    output = replace_wrapped(&output, "`", "\u{001b}[7m", "\u{001b}[0m");
    output
}

fn strip_terminal_controls(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\u{001b}' {
            if character.is_control() && !matches!(character, '\n' | '\r' | '\t') {
                continue;
            }
            output.push(character);
            continue;
        }

        match chars.next() {
            Some('[') => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(next) = chars.next() {
                    if next == '\u{0007}' {
                        break;
                    }
                    if next == '\u{001b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            Some(_) | None => {}
        }
    }
    output
}

fn replace_wrapped(value: &str, marker: &str, open: &str, close: &str) -> String {
    let mut result = String::new();
    let mut remaining = value;
    let mut active = false;
    while let Some(index) = remaining.find(marker) {
        result.push_str(&remaining[..index]);
        result.push_str(if active { close } else { open });
        active = !active;
        remaining = &remaining[index + marker.len()..];
    }
    result.push_str(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::render_markdown;

    #[test]
    fn strips_external_terminal_escape_sequences() {
        let rendered = render_markdown("antes\u{001b}[31mvermelho\u{001b}[0m depois");
        assert_eq!(rendered, "antesvermelho depois");
        assert!(!rendered.contains('\u{001b}'));
    }

    #[test]
    fn keeps_application_markdown_styling() {
        let rendered = render_markdown("**forte**");
        assert!(rendered.contains("\u{001b}[1mforte\u{001b}[0m"));
    }
}
