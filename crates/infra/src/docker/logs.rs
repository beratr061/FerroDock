use std::pin::Pin;

use bollard::container::LogOutput;
use bollard::query_parameters::LogsOptionsBuilder;
use ferrodock_core::AppResult;
use futures_util::{Stream, StreamExt};
use serde::Serialize;

use super::{DockerEngine, docker_error, validate_reference};

const MAX_TAIL_LINES: u32 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogSource {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLine {
    pub source: LogSource,
    pub text: String,
}

#[derive(Debug, Clone, Copy)]
pub struct LogQuery {
    pub tail: u32,
    pub follow: bool,
}

pub type LogStream = Pin<Box<dyn Stream<Item = AppResult<LogLine>> + Send>>;

fn to_line(output: LogOutput) -> Option<LogLine> {
    let (source, message) = match output {
        LogOutput::StdOut { message } | LogOutput::Console { message } => {
            (LogSource::Stdout, message)
        }
        LogOutput::StdErr { message } => (LogSource::Stderr, message),
        LogOutput::StdIn { .. } => return None,
    };
    Some(LogLine {
        source,
        text: String::from_utf8_lossy(&message).into_owned(),
    })
}

impl DockerEngine {
    pub fn container_logs(&self, reference: &str, query: LogQuery) -> AppResult<LogStream> {
        let reference = validate_reference(reference)?;
        let tail = query.tail.min(MAX_TAIL_LINES);
        Ok(self.open_logs(reference, LogQuery { tail, ..query }))
    }

    pub async fn proxy_logs(&self, tail: u32) -> AppResult<Option<LogStream>> {
        let proxy = self.proxy_containers().await?.into_iter().next();
        let query = LogQuery {
            tail,
            follow: false,
        };
        Ok(proxy.map(|(id, _)| self.open_logs(&id, query)))
    }

    fn open_logs(&self, reference: &str, query: LogQuery) -> LogStream {
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .follow(query.follow)
            .tail(&query.tail.to_string())
            .build();
        let stream = self
            .client
            .logs(reference, Some(options))
            .filter_map(|item| async move {
                match item {
                    Ok(output) => to_line(output).map(Ok),
                    Err(error) => Some(Err(docker_error(error))),
                }
            });
        Box::pin(stream)
    }
}
