use crate::models::Message;

#[derive(Debug, Clone)]
pub struct Cache {
    pub max_messages: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Self { max_messages: 50 }
    }
}

impl Cache {
    pub fn recent_refs<'a>(&self, messages: &'a [&'a Message]) -> &'a [&'a Message] {
        if messages.len() <= self.max_messages {
            messages
        } else {
            &messages[messages.len() - self.max_messages..]
        }
    }
}
