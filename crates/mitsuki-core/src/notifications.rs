// push from any thread; bridge drains on a poll tick and emits a signal per item

use crate::event_queue::EventQueue;
use crate::i18n::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

impl Level {
    pub fn as_str(&self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Success => "success",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub level: Level,
    pub title: Text,
    pub message: Text,
}

static QUEUE: EventQueue<Notification> = EventQueue::new(50);

pub fn push(level: Level, title: impl Into<Text>, message: impl Into<Text>) {
    QUEUE.push(Notification {
        level,
        title: title.into(),
        message: message.into(),
    });
}

pub fn info(title: impl Into<Text>, message: impl Into<Text>) {
    push(Level::Info, title, message);
}

pub fn success(title: impl Into<Text>, message: impl Into<Text>) {
    push(Level::Success, title, message);
}

pub fn warning(title: impl Into<Text>, message: impl Into<Text>) {
    push(Level::Warning, title, message);
}

pub fn error(title: impl Into<Text>, message: impl Into<Text>) {
    push(Level::Error, title, message);
}

pub fn take_pending() -> Vec<Notification> {
    QUEUE.drain()
}
