use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::options::{Mode, RelativeUrls, Target};
use crate::{rel, sanitize};

/// The attribute list key for attributes allowed on every tag, and the class list key for classes
/// allowed on every tag.
pub const ANY_TAG: &str = "*";

/// One set of rules: which tags, attributes, classes and URL schemes survive cleaning.
///
/// A profile is plain data, so build it in code and register it under a name with
/// [`Purifier::profile`](crate::Purifier::profile). The presets ([`Profile::standard`],
/// [`Profile::strict`], [`Profile::comment`], [`Profile::rich_text`], [`Profile::text`]) are
/// starting points; every setter replaces or extends them.
///
/// Links get a `rel` from [`Profile::link_rel`] (every link, `noopener noreferrer` by default),
/// or from [`Profile::external_link_rel`] and [`Profile::internal_hosts`] (external links only);
/// [`Profile::keep_rel`] keeps allow-listed tokens of an author's `rel`.
///
/// Some things are never allowed, whatever the profile says: `script`, `style`, `iframe`,
/// `object`, `embed`, `svg`, `math` and similar containers, `on*` event attributes, `srcdoc`, and
/// the `javascript:` and `vbscript:` URL schemes. `data:` URLs are removed unless you add `data`
/// to [`Profile::url_schemes`] (which applies to every URL attribute, links included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub(crate) tags: BTreeSet<String>,
    pub(crate) attributes: BTreeMap<String, BTreeSet<String>>,
    pub(crate) classes: BTreeMap<String, BTreeSet<String>>,
    pub(crate) url_schemes: BTreeSet<String>,
    pub(crate) style_properties: BTreeSet<String>,
    pub(crate) link_rel: Option<String>,
    pub(crate) external_link_rel: Option<String>,
    pub(crate) internal_hosts: BTreeSet<String>,
    pub(crate) keep_rel: BTreeSet<String>,
    pub(crate) nofollow: bool,
    pub(crate) target: Target,
    pub(crate) mode: Mode,
    pub(crate) relative_urls: RelativeUrls,
    pub(crate) strip_comments: bool,
    pub(crate) id_prefix: Option<String>,
    pub(crate) max_length: Option<usize>,
}

impl Default for Profile {
    /// Same as [`Profile::standard`].
    fn default() -> Self {
        Self::standard()
    }
}

fn names<I, S>(items: I) -> BTreeSet<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    items
        .into_iter()
        .map(|item| item.as_ref().trim().to_ascii_lowercase())
        .filter(|item| !item.is_empty())
        .collect()
}

impl Profile {
    /// A profile that allows nothing: every tag is removed and only text stays.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            tags: BTreeSet::new(),
            attributes: BTreeMap::new(),
            classes: BTreeMap::new(),
            url_schemes: BTreeSet::new(),
            style_properties: BTreeSet::new(),
            link_rel: Some("noopener noreferrer".to_owned()),
            external_link_rel: None,
            internal_hosts: BTreeSet::new(),
            keep_rel: BTreeSet::new(),
            nofollow: false,
            target: Target::Strip,
            mode: Mode::Strip,
            relative_urls: RelativeUrls::Allow,
            strip_comments: true,
            id_prefix: None,
            max_length: None,
        }
    }

    /// Plain text: all markup is removed and only the text content stays.
    #[must_use]
    pub fn text() -> Self {
        Self::empty()
    }

    /// Inline formatting only: bold, italic, underline, line breaks and paragraphs. No attributes,
    /// no links, no images.
    #[must_use]
    pub fn strict() -> Self {
        Self::empty().tags(["b", "strong", "i", "em", "u", "br", "p"])
    }

    /// The general purpose profile: headings, paragraphs, lists, tables, links and images with the
    /// usual attributes, `http`, `https`, `mailto` and `tel` URLs, no styles and no classes.
    #[must_use]
    pub fn standard() -> Self {
        Self::empty()
            .tags([
                "a",
                "abbr",
                "b",
                "blockquote",
                "br",
                "caption",
                "cite",
                "code",
                "dd",
                "del",
                "div",
                "dl",
                "dt",
                "em",
                "h1",
                "h2",
                "h3",
                "h4",
                "h5",
                "h6",
                "hr",
                "i",
                "img",
                "ins",
                "li",
                "mark",
                "ol",
                "p",
                "pre",
                "q",
                "s",
                "small",
                "span",
                "strong",
                "sub",
                "sup",
                "table",
                "tbody",
                "td",
                "tfoot",
                "th",
                "thead",
                "tr",
                "u",
                "ul",
            ])
            .attributes("a", ["href", "title"])
            .attributes("img", ["src", "alt", "title", "width", "height"])
            .attributes("td", ["colspan", "rowspan"])
            .attributes("th", ["colspan", "rowspan", "scope"])
            .attributes("abbr", ["title"])
            .url_schemes(["http", "https", "mailto", "tel"])
    }

    /// For untrusted user comments: basic formatting, quotes, code, lists and links. Links get
    /// `rel="noopener noreferrer nofollow"`, relative URLs are removed, nothing else is allowed.
    #[must_use]
    pub fn comment() -> Self {
        Self::empty()
            .tags([
                "a",
                "b",
                "blockquote",
                "br",
                "code",
                "em",
                "i",
                "li",
                "ol",
                "p",
                "pre",
                "s",
                "strong",
                "u",
                "ul",
            ])
            .attributes("a", ["href", "title"])
            .url_schemes(["http", "https", "mailto"])
            .relative_urls(RelativeUrls::Deny)
            .nofollow(true)
    }

    /// For WYSIWYG editors such as TinyMCE, Quill or Trix: everything in [`Profile::standard`]
    /// plus figures, definition and details elements, `class` and `lang`/`dir`/`title` on every
    /// tag, a safe subset of inline `style` properties, `target` on links (`_blank` or `_self`
    /// only, with `rel="noopener noreferrer"`), image `loading` and table layout attributes.
    #[must_use]
    pub fn rich_text() -> Self {
        Self::standard()
            .add_tags([
                "address",
                "article",
                "aside",
                "col",
                "colgroup",
                "details",
                "dfn",
                "figcaption",
                "figure",
                "footer",
                "header",
                "kbd",
                "nav",
                "samp",
                "section",
                "summary",
                "var",
                "wbr",
            ])
            .add_attributes(ANY_TAG, ["class", "lang", "dir", "title", "style"])
            .add_attributes("a", ["hreflang"])
            .add_attributes("img", ["loading"])
            .add_attributes("ol", ["start", "type"])
            .add_attributes("li", ["value"])
            .add_attributes("td", ["align", "valign", "width", "height"])
            .add_attributes("th", ["align", "valign", "width", "height"])
            .add_attributes("table", ["border", "cellpadding", "cellspacing", "width"])
            .add_attributes("col", ["span", "width"])
            .add_attributes("colgroup", ["span", "width"])
            .add_attributes("details", ["open"])
            .style_properties([
                "background-color",
                "border",
                "border-collapse",
                "border-color",
                "border-style",
                "border-width",
                "color",
                "direction",
                "font-family",
                "font-size",
                "font-style",
                "font-weight",
                "height",
                "line-height",
                "list-style-type",
                "margin",
                "margin-bottom",
                "margin-left",
                "margin-right",
                "margin-top",
                "padding",
                "padding-bottom",
                "padding-left",
                "padding-right",
                "padding-top",
                "text-align",
                "text-decoration",
                "text-indent",
                "vertical-align",
                "width",
            ])
            .target(Target::Keep)
    }

    /// Replace the allowed tags.
    #[must_use]
    pub fn tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.tags = names(tags);
        self
    }

    /// Allow more tags.
    #[must_use]
    pub fn add_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.tags.extend(names(tags));
        self
    }

    /// Disallow tags.
    #[must_use]
    pub fn remove_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for tag in names(tags) {
            self.tags.remove(&tag);
        }
        self
    }

    /// Replace the attributes allowed on `tag`. Use [`ANY_TAG`] (`"*"`) for attributes allowed on
    /// every tag. An empty list removes the entry.
    ///
    /// `class` is handled by [`Profile::classes`] when the tag has a class list; otherwise it
    /// allows any class. `style` needs [`Profile::style_properties`] and is dropped without it.
    #[must_use]
    pub fn attributes<I, S>(mut self, tag: &str, attributes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let attributes = names(attributes);
        let tag = tag.trim().to_ascii_lowercase();

        if attributes.is_empty() {
            self.attributes.remove(&tag);
        } else {
            self.attributes.insert(tag, attributes);
        }
        self
    }

    /// Allow more attributes on `tag` (or on every tag with [`ANY_TAG`]).
    #[must_use]
    pub fn add_attributes<I, S>(mut self, tag: &str, attributes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.attributes
            .entry(tag.trim().to_ascii_lowercase())
            .or_default()
            .extend(names(attributes));
        self
    }

    /// Restrict the `class` attribute of `tag` (or of every tag with [`ANY_TAG`]) to these class
    /// names. Other classes are removed. Replaces the list for that tag.
    #[must_use]
    pub fn classes<I, S>(mut self, tag: &str, classes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let classes: BTreeSet<String> = classes
            .into_iter()
            .map(|class| class.as_ref().trim().to_owned())
            .filter(|class| !class.is_empty())
            .collect();
        let tag = tag.trim().to_ascii_lowercase();

        if classes.is_empty() {
            self.classes.remove(&tag);
        } else {
            self.classes.insert(tag, classes);
        }
        self
    }

    /// Replace the URL schemes allowed in `href`, `src` and other URL attributes, without the
    /// colon: `["http", "https"]`. `javascript` and `vbscript` are ignored if listed.
    #[must_use]
    pub fn url_schemes<I, S>(mut self, schemes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.url_schemes = names(schemes);
        self
    }

    /// The CSS properties an inline `style` attribute may keep. Values that contain `url(`,
    /// `expression`, `javascript:`, `@import`, `behavior`, comments or escapes are dropped with
    /// the whole attribute. Without properties the `style` attribute is always removed.
    #[must_use]
    pub fn style_properties<I, S>(mut self, properties: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.style_properties = names(properties);
        self
    }

    /// The `rel` value forced onto every link; `None` leaves `rel` alone (it is still removed
    /// from the input unless [`Profile::keep_rel`] keeps some of it). Defaults to
    /// `noopener noreferrer`.
    ///
    /// Ignored while [`Profile::external_link_rel`] is set: that setting decides which links get
    /// a `rel`, so the profile no longer has a value for "every link".
    #[must_use]
    pub fn link_rel(mut self, rel: Option<&str>) -> Self {
        self.link_rel = rel.map(str::to_owned);
        self
    }

    /// The `rel` value for external links only, such as `noopener`. Internal links get no `rel`
    /// from the profile. `None` (the default) and an empty value turn the feature off.
    ///
    /// A link is internal when its `href` is relative (`/a`, `a/b`, `?q=1`, `#top`), when it is a
    /// `mailto:` or `tel:` link, or when it is an absolute URL (`http`, `https`, `ftp`, `//host/x`)
    /// whose host is in [`Profile::internal_hosts`]. Every other link is external, including any
    /// `href` that cannot be parsed and any scheme without a host (`data:`). A link without an
    /// `href` is not a link and gets no external value.
    ///
    /// Setting this replaces [`Profile::link_rel`]: its value (the default `noopener noreferrer`
    /// included) is not applied to any link, so there is no need to call `link_rel(None)`.
    /// [`Profile::nofollow`] still adds `nofollow` to every link, and a link that ends up with
    /// `target="_blank"` always gets `noopener`, internal or not. Author `rel` values are removed
    /// unless [`Profile::keep_rel`] keeps some of them.
    ///
    /// ```
    /// use laravel_purifier::Profile;
    ///
    /// let profile = Profile::standard()
    ///     .external_link_rel(Some("noopener"))
    ///     .internal_hosts(["example.com", "www.example.com"]);
    ///
    /// assert_eq!(
    ///     profile.clean(r#"<a href="https://other.test/">a</a> <a href="https://WWW.Example.com/b">b</a> <a href="/c">c</a>"#),
    ///     r#"<a href="https://other.test/" rel="noopener">a</a> <a href="https://WWW.Example.com/b">b</a> <a href="/c">c</a>"#,
    /// );
    /// ```
    #[must_use]
    pub fn external_link_rel(mut self, rel: Option<&str>) -> Self {
        self.external_link_rel = rel
            .filter(|rel| !rel.trim().is_empty())
            .map(|rel| rel.trim().to_owned());
        self
    }

    /// The hosts that count as internal for [`Profile::external_link_rel`], such as
    /// `["example.com", "www.example.com"]`. Replaces the list. Hosts are compared exactly (no
    /// wildcards, so list `www.` separately), without case, ports or a trailing dot. Only the host
    /// counts: `https://example.com:8080/` is internal when `example.com` is listed. Has no effect
    /// without `external_link_rel`.
    #[must_use]
    pub fn internal_hosts<I, S>(mut self, hosts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.internal_hosts = hosts
            .into_iter()
            .map(|host| rel::normalize_host(host.as_ref()))
            .filter(|host| !host.is_empty())
            .collect();
        self
    }

    /// Keep these tokens of an author's `rel` attribute, such as
    /// `["noopener", "noreferrer", "nofollow", "ugc", "sponsored"]`. Replaces the list; an empty
    /// list (the default) removes every author `rel`, as before.
    ///
    /// The `rel` value is split at ASCII whitespace and compared without case. Tokens that are not
    /// listed are dropped, and so is anything that is not separated by whitespace (`a,b` is one
    /// token). Kept tokens are written lowercase, after the profile's own value
    /// ([`Profile::link_rel`] or [`Profile::external_link_rel`]), without duplicates. When no token
    /// is left and the profile adds none, the attribute is not written. Nothing else about the
    /// link changes: no attribute, tag or URL scheme that the profile does not allow is let
    /// through, and `target="_blank"` still gets `noopener`.
    ///
    /// List only tokens you trust an author with. `opener` is the one that weakens a link.
    ///
    /// ```
    /// use laravel_purifier::Profile;
    ///
    /// let profile = Profile::standard()
    ///     .link_rel(None)
    ///     .keep_rel(["nofollow", "ugc"]);
    ///
    /// assert_eq!(
    ///     profile.clean(r#"<a href="https://a.test" rel="NoFollow me ugc">a</a>"#),
    ///     r#"<a href="https://a.test" rel="nofollow ugc">a</a>"#,
    /// );
    /// ```
    #[must_use]
    pub fn keep_rel<I, S>(mut self, tokens: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.keep_rel = tokens
            .into_iter()
            .flat_map(|item| rel::tokens(item.as_ref()).collect::<Vec<_>>())
            .collect();
        self
    }

    /// Add `nofollow` to the `rel` value of every link.
    #[must_use]
    pub const fn nofollow(mut self, nofollow: bool) -> Self {
        self.nofollow = nofollow;
        self
    }

    /// How to treat the `target` attribute of links.
    #[must_use]
    pub const fn target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    /// Strip or escape markup that the profile does not allow.
    #[must_use]
    pub const fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Keep or remove relative URLs.
    #[must_use]
    pub const fn relative_urls(mut self, policy: RelativeUrls) -> Self {
        self.relative_urls = policy;
        self
    }

    /// Keep HTML comments (`false`) or remove them (`true`, the default).
    #[must_use]
    pub const fn strip_comments(mut self, strip: bool) -> Self {
        self.strip_comments = strip;
        self
    }

    /// Prefix every `id` attribute, which protects the page from DOM clobbering. Only has an
    /// effect when `id` is an allowed attribute.
    #[must_use]
    pub fn id_prefix(mut self, prefix: Option<&str>) -> Self {
        self.id_prefix = prefix.map(str::to_owned);
        self
    }

    /// Cut the result to at most this many characters of markup. The cut is made before the last
    /// open tag or entity, the remaining tags are closed again and the result never exceeds the
    /// limit.
    #[must_use]
    pub const fn max_length(mut self, max_length: Option<usize>) -> Self {
        self.max_length = max_length;
        self
    }

    /// The allowed tags.
    #[must_use]
    pub const fn allowed_tags(&self) -> &BTreeSet<String> {
        &self.tags
    }

    /// The attributes allowed on `tag`, not counting [`ANY_TAG`] attributes.
    #[must_use]
    pub fn allowed_attributes(&self, tag: &str) -> Option<&BTreeSet<String>> {
        self.attributes.get(&tag.to_ascii_lowercase())
    }

    /// The allowed URL schemes.
    #[must_use]
    pub const fn allowed_url_schemes(&self) -> &BTreeSet<String> {
        &self.url_schemes
    }

    /// The configured limit.
    #[must_use]
    pub const fn limit(&self) -> Option<usize> {
        self.max_length
    }

    /// The configured mode.
    #[must_use]
    pub const fn current_mode(&self) -> Mode {
        self.mode
    }

    /// Clean `html` with this profile.
    #[must_use]
    pub fn clean(&self, html: &str) -> String {
        sanitize::clean(self, html)
    }

    /// Whether `rel` needs per-link decisions: an external value or kept author tokens.
    pub(crate) fn rel_hook(&self) -> bool {
        self.external_link_rel.is_some() || !self.keep_rel.is_empty()
    }

    /// The `rel` value that links get, if any.
    pub(crate) fn effective_rel(&self) -> Option<String> {
        let mut rel = self.link_rel.clone();

        if rel.is_none() && self.target != Target::Strip {
            rel = Some("noopener noreferrer".to_owned());
        }

        if self.nofollow {
            let existing = rel.unwrap_or_default();

            if existing.split_whitespace().any(|token| token == "nofollow") {
                rel = Some(existing);
            } else if existing.is_empty() {
                rel = Some("nofollow".to_owned());
            } else {
                rel = Some(format!("{existing} nofollow"));
            }
        }

        rel
    }
}

pub(crate) type StrSet<'a> = HashSet<&'a str>;
pub(crate) type StrMap<'a, V> = HashMap<&'a str, V>;
