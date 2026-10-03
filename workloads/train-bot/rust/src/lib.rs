pub mod activity;
pub mod app;
pub mod bot;
pub mod bundles;
pub mod config;
pub mod jobs;
pub mod operators;
pub mod reports;
pub mod ride;
pub mod routes;
pub mod runtime;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
struct ContextError {
    message: String,
    cause: Error,
}
impl std::fmt::Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ContextError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}
pub fn context(message: impl Into<String>, cause: Error) -> Error {
    Box::new(ContextError {
        message: message.into(),
        cause,
    })
}
pub mod cache;
pub mod db_types;
pub mod domain;
pub mod schedule;
pub mod spacetime;
pub mod state;
pub mod time;
pub mod web;
