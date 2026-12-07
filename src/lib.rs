//! HTML sanitizing for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`Purifier`], [`Profile`], [`clean`]) does not depend on any framework and
//!   compiles with `--no-default-features`. It is a thin, allow-list based layer over the
//!   [`ammonia`] sanitizer.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`PurifierServiceProvider`] and, with the `minijinja` feature, the `purify`
//!   view filter.
//!
//! ```
//! use laravel_purifier::{Profile, Purifier};
//!
//! let purifier = Purifier::new();
//!
//! assert_eq!(
//!     purifier.clean(r#"<a href="javascript:alert(1)" onclick="x()">hi</a><script>x()</script>"#),
//!     r#"<a rel="noopener noreferrer">hi</a>"#,
//! );
//! assert_eq!(Profile::comment().clean(r#"<a href="https://a.test">x</a>"#),
//!     r#"<a href="https://a.test" rel="noopener noreferrer nofollow">x</a>"#);
//! ```

mod error;
mod options;
mod profile;
mod purifier;
mod rel;
mod sanitize;

#[cfg(feature = "laravel")]
pub mod integration;

pub use error::{Error, Result};
pub use options::{Mode, RelativeUrls, Target};
pub use profile::{ANY_TAG, Profile};
pub use purifier::{DEFAULT_PROFILE, Purifier, clean, clean_with};

#[cfg(feature = "laravel")]
pub use integration::{PurifierConfig, PurifierServiceProvider};
