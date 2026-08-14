use twilight_gateway::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Ready,
    Message,
    Guild,
    Channel,
    Thread,
    Typing,
    Other,
}

pub fn classify(event: &Event) -> EventKind {
    let debug = format!("{event:?}");
    if debug.starts_with("Ready") {
        EventKind::Ready
    } else if debug.starts_with("Message") {
        EventKind::Message
    } else if debug.starts_with("Guild") {
        EventKind::Guild
    } else if debug.starts_with("Channel") {
        EventKind::Channel
    } else if debug.starts_with("Thread") {
        EventKind::Thread
    } else if debug.starts_with("Typing") {
        EventKind::Typing
    } else {
        EventKind::Other
    }
}
