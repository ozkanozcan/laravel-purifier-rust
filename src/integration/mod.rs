//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::Purifier`], [`crate::Profile`]) never depends on it.

mod config;
mod provider;
#[cfg(feature = "minijinja")]
mod view;

pub use config::PurifierConfig;
pub use provider::PurifierServiceProvider;
