use clap::ValueEnum;
use serde::Serialize;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputMode {
    Table,
    Json,
}

#[derive(Debug, Serialize)]
pub struct OutputEnvelope<T> {
    pub description: Option<String>,
    pub data: T,
}

impl<T> OutputEnvelope<T> {
    pub fn new(description: impl Into<String>, data: T) -> Self {
        Self {
            description: Some(description.into()),
            data,
        }
    }
}

impl OutputEnvelope<String> {
    pub fn message(message: impl Into<String>) -> Self {
        OutputEnvelope {
            description: None,
            data: message.into(),
        }
    }
}
