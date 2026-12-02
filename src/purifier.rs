use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::error::{Error, Result};
use crate::profile::Profile;

/// The name of the general purpose profile that [`Purifier::new`] starts with as its default.
pub const DEFAULT_PROFILE: &str = "default";

/// A set of named [`Profile`]s and the entry point for cleaning HTML.
///
/// [`Purifier::new`] registers the presets `default`, `strict`, `comment`, `rich-text` and `text`.
/// Replace or add profiles with [`Purifier::profile`]; `clean(html)` uses the default profile and
/// `clean_with(html, "name")` a named one.
///
/// ```
/// use laravel_purifier::{Profile, Purifier};
///
/// let purifier = Purifier::new().profile("note", Profile::strict().max_length(Some(40)));
///
/// assert_eq!(purifier.clean("<b>hi</b><script>x()</script>"), "<b>hi</b>");
/// assert_eq!(purifier.clean_with("<i onclick=x()>a</i>", "note")?, "<i>a</i>");
/// # Ok::<(), laravel_purifier::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purifier {
    profiles: BTreeMap<String, Profile>,
    default: String,
}

impl Default for Purifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Purifier {
    /// A purifier with the preset profiles and `default` as the default profile.
    #[must_use]
    pub fn new() -> Self {
        let mut profiles = BTreeMap::new();

        profiles.insert(DEFAULT_PROFILE.to_owned(), Profile::standard());
        profiles.insert("strict".to_owned(), Profile::strict());
        profiles.insert("comment".to_owned(), Profile::comment());
        profiles.insert("rich-text".to_owned(), Profile::rich_text());
        profiles.insert("text".to_owned(), Profile::text());

        Self {
            profiles,
            default: DEFAULT_PROFILE.to_owned(),
        }
    }

    /// Register or replace a profile.
    #[must_use]
    pub fn profile(mut self, name: &str, profile: Profile) -> Self {
        self.profiles.insert(name.to_owned(), profile);
        self
    }

    /// Pick the profile `clean` uses.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownProfile`] when no profile has this name.
    pub fn default_profile(mut self, name: &str) -> Result<Self> {
        if !self.profiles.contains_key(name) {
            return Err(Error::UnknownProfile(name.to_owned()));
        }

        name.clone_into(&mut self.default);

        Ok(self)
    }

    /// Apply `change` to every registered profile. Handy for settings that should hold
    /// everywhere, such as `nofollow` or a length limit.
    #[must_use]
    pub fn map_profiles(mut self, change: impl Fn(Profile) -> Profile) -> Self {
        self.profiles = self
            .profiles
            .into_iter()
            .map(|(name, profile)| (name, change(profile)))
            .collect();
        self
    }

    /// The registered profile names, sorted.
    pub fn profile_names(&self) -> impl Iterator<Item = &str> {
        self.profiles.keys().map(String::as_str)
    }

    /// The name `clean` uses.
    #[must_use]
    pub fn default_profile_name(&self) -> &str {
        &self.default
    }

    /// A registered profile.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Profile> {
        self.profiles.get(name)
    }

    /// Clean `html` with the default profile.
    #[must_use]
    pub fn clean(&self, html: &str) -> String {
        match self.profiles.get(&self.default) {
            Some(profile) => profile.clean(html),
            // `default_profile` keeps the name registered, so this is only a safe fallback.
            None => Profile::empty().clean(html),
        }
    }

    /// Clean `html` with the profile called `name`.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownProfile`] when no profile has this name.
    pub fn clean_with(&self, html: &str, name: &str) -> Result<String> {
        self.profiles
            .get(name)
            .map(|profile| profile.clean(html))
            .ok_or_else(|| Error::UnknownProfile(name.to_owned()))
    }

    /// Clean a string in place with the default profile, for request input.
    pub fn clean_in_place(&self, html: &mut String) {
        *html = self.clean(html);
    }

    /// Clean an optional string with the default profile.
    #[must_use]
    pub fn clean_option(&self, html: Option<&str>) -> Option<String> {
        html.map(|html| self.clean(html))
    }
}

static DEFAULT: LazyLock<Purifier> = LazyLock::new(Purifier::new);

/// Clean `html` with the built-in `default` profile.
///
/// ```
/// assert_eq!(laravel_purifier::clean("<p onclick=x()>hi</p><script>x()</script>"), "<p>hi</p>");
/// ```
#[must_use]
pub fn clean(html: &str) -> String {
    DEFAULT.clean(html)
}

/// Clean `html` with a built-in profile: `default`, `strict`, `comment`, `rich-text` or `text`.
///
/// # Errors
///
/// [`Error::UnknownProfile`] for any other name.
pub fn clean_with(html: &str, profile: &str) -> Result<String> {
    DEFAULT.clean_with(html, profile)
}
