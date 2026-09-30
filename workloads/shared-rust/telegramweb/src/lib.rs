pub mod auth;
#[cfg(feature = "login")]
pub mod login;
pub mod rate_limit;
pub mod signing;
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
