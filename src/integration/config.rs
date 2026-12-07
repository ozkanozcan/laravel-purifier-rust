use ::laravel::config::Section;

use crate::error::Result;
use crate::options::Mode;
use crate::profile::Profile;
use crate::purifier::Purifier;

/// The `purifier` configuration section.
///
/// The environment picks the default profile and a few global switches. The profiles themselves
/// are code: add or replace them in `src/app.rs` with `with_config`, or in a
/// `#[laravel::config::section]` function:
///
/// ```ignore
/// use laravel_purifier::{Profile, PurifierConfig};
///
/// Application::configure().with_config(|config, _env| {
///     config.section_mut::<PurifierConfig>().profiles.insert(
///         "blog".to_owned(),
///         Profile::rich_text().add_tags(["figure"]).max_length(Some(20_000)),
///     );
/// })
/// ```
///
/// Profiles take every `Profile` setting, the link `rel` ones included. There are no environment
/// variables for them; read the host list from the environment where the profile is built:
///
/// ```ignore
/// Application::configure().with_config(|config, env| {
///     let host: String = env.get("SITE_HOST").unwrap_or_else(|| "example.com".to_owned());
///
///     config.section_mut::<PurifierConfig>().profiles.insert(
///         "site".to_owned(),
///         Profile::standard().external_link_rel(Some("noopener")).internal_hosts([host]),
///     );
/// })
/// ```
#[derive(Debug, Clone, Section)]
pub struct PurifierConfig {
    /// The profile `Purifier::clean` uses.
    #[env("PURIFIER_PROFILE", default = "default")]
    pub profile: String,
    /// Force `strip` or `escape` on every profile. Unset keeps each profile's own mode.
    #[env("PURIFIER_MODE")]
    pub mode: Option<Mode>,
    /// Add `rel="nofollow"` to links in every profile.
    #[env("PURIFIER_NOFOLLOW", default = false)]
    pub nofollow: bool,
    /// Limit every profile to this many characters of markup. Unset keeps each profile's own limit.
    #[env("PURIFIER_MAX_LENGTH")]
    pub max_length: Option<usize>,
    /// Profiles defined in code, by name. They replace presets with the same name. Not read from
    /// the environment.
    pub profiles: std::collections::BTreeMap<String, Profile>,
}

impl PurifierConfig {
    /// The [`Purifier`] for this section: presets, then `profiles`, then the global switches.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownProfile`](crate::Error::UnknownProfile) when `profile` names no profile.
    pub fn purifier(&self) -> Result<Purifier> {
        let mut purifier = Purifier::new();

        for (name, profile) in &self.profiles {
            purifier = purifier.profile(name, profile.clone());
        }

        let (mode, nofollow, max_length) = (self.mode, self.nofollow, self.max_length);

        purifier
            .map_profiles(move |mut profile| {
                if let Some(mode) = mode {
                    profile = profile.mode(mode);
                }
                if nofollow {
                    profile = profile.nofollow(true);
                }
                if max_length.is_some() {
                    profile = profile.max_length(max_length);
                }

                profile
            })
            .default_profile(&self.profile)
    }
}
