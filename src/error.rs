//! Typed errors.

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while picking a profile.
///
/// Cleaning itself never fails: markup that cannot be made safe is removed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// No profile is registered under this name.
    #[error("unknown purifier profile `{0}`")]
    UnknownProfile(String),
    /// The text is not a valid [`Mode`](crate::Mode), [`Target`](crate::Target) or
    /// [`RelativeUrls`](crate::RelativeUrls).
    #[error("invalid {kind} `{value}`")]
    InvalidOption {
        /// What was being parsed.
        kind: &'static str,
        /// The rejected text.
        value: String,
    },
}
