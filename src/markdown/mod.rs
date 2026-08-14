pub fn render_markdown(input: &str) -> String {
    let mut output = input.to_string();
    output = output.replace("```", "");
    output = replace_wrapped(&output, "**", "\u{001b}[1m", "\u{001b}[0m");
    output = replace_wrapped(&output, "__", "\u{001b}[4m", "\u{001b}[0m");
    output = replace_wrapped(&output, "~~", "\u{001b}[9m", "\u{001b}[0m");
    output = replace_wrapped(&output, "*", "\u{001b}[3m", "\u{001b}[0m");
    output = replace_wrapped(&output, "`", "\u{001b}[7m", "\u{001b}[0m");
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
