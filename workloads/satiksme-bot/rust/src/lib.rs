pub mod catalog_import;
pub mod live;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
#[cfg(feature = "server")]
pub mod config;
#[cfg(feature = "server")]
pub mod time;

#[cfg(feature = "server")]
pub mod spacetime;

#[cfg(feature = "server")]
pub mod model;

#[cfg(feature = "server")]
pub mod store;

#[cfg(feature = "server")]
pub mod privacy;

#[cfg(feature = "server")]
pub mod reports;

#[cfg(feature = "server")]
mod privacy_repair;

#[cfg(feature = "server")]
pub mod catalog;
#[cfg(feature = "server")]
pub mod runtime;

#[cfg(feature = "server")]
pub mod analyzer;

#[cfg(feature = "server")]
pub mod dump;
#[cfg(feature = "server")]
pub(crate) mod json_compat;
#[cfg(feature = "server")]
pub mod live_fetch;
#[cfg(feature = "server")]
pub mod web;

#[cfg(feature = "server")]
pub mod telegram;

#[cfg(feature = "server")]
pub mod bundle;

#[cfg(feature = "server")]
pub mod jobs;
