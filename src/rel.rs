//! Per-link `rel` handling: a `rel` value for external links only, and author supplied `rel`
//! tokens that survive when they are on an allow-list.
//!
//! `ammonia` can force one `rel` value onto every link (`Builder::link_rel`) and nothing else, and
//! it refuses (panics) when `rel` is also an allowed attribute. Its only per-attribute hook,
//! `Builder::attribute_filter`, sees one attribute at a time and cannot add an attribute. So the
//! cleaner uses `link_rel` as a *slot*: every link gets a `rel` attribute carrying a marker value
//! that no author can write (HTML parsing turns `NUL` into U+FFFD). `ammonia` adds that attribute
//! after all the author's attributes, so by the time the filter sees the slot it has already seen
//! the link's `href` and `target`, and it replaces the marker with the final value (or drops it).
//!
//! Author `rel` values are removed by `ammonia` before the filter runs, because `rel` cannot be an
//! allowed attribute while `link_rel` is set. When tokens are kept, a first, throw-away pass over
//! the same input (same tags, so the same links in the same order) harvests them per link. That
//! pass allows `rel` and has no slot. The real pass then takes the tokens of its n-th link from the
//! harvest. A harvest that does not line up can only lose tokens, never add any.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use ammonia::{Builder, Url};

use crate::profile::{Profile, StrSet};

/// The `rel` value `ammonia` writes on every link, replaced by the filter before it leaves the
/// cleaner. It contains a `NUL`, which the HTML parser never lets through in an attribute value.
pub(crate) const SLOT: &str = "\u{0}laravel-purifier-rel-slot";

/// The attribute that marks the end of one link's attributes in the harvesting pass.
const MARKER: &str = "data-laravel-purifier-end";

/// Two base hosts that no real link can both inherit; see [`is_external`].
const BASE_A: &str = "a.invalid";
const BASE_B: &str = "b.invalid";

/// The `rel` tokens of `value`: split at ASCII whitespace, lowercased, empty parts dropped.
pub(crate) fn tokens(value: &str) -> impl Iterator<Item = String> + '_ {
    value.split_ascii_whitespace().map(str::to_ascii_lowercase)
}

/// The host in the form that [`is_external`] compares: what a browser would resolve, lowercased,
/// IDNA encoded, without a trailing dot. Accepts a bare host or a URL.
pub(crate) fn normalize_host(host: &str) -> String {
    let host = host.trim();
    let parsed = if host.contains("://") {
        Url::parse(host)
    } else {
        Url::parse(&format!("https://{host}/"))
    };
    let host = parsed
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| host.to_ascii_lowercase());

    host.trim_end_matches('.').to_owned()
}

/// Whether `href` leaves the site: it resolves to a host that is not in `internal_hosts`.
///
/// Internal are relative references (`/a`, `a`, `?q`, `#top`, an empty value), `mailto:` and
/// `tel:` links (they open no page, so there is no opener or referrer to protect), and absolute
/// URLs whose host is listed. Everything else is external, including any URL that cannot be
/// parsed and any scheme without a host other than `mailto` and `tel`.
///
/// The `href` is resolved with the WHATWG URL parser the way a browser does it, so `//host/x`,
/// backslashes, tabs and newlines inside the scheme, `user@host` tricks and upper case hosts are
/// all handled by the parser, not by string matching. A relative reference inherits the host of its
/// base, so it is recognised by resolving it against two different bases: if the host follows
/// the base, the `href` named none.
pub(crate) fn is_external(href: &str, internal_hosts: &BTreeSet<String>) -> bool {
    let resolve = |base: &str| {
        Url::parse(&format!("https://{base}/"))
            .ok()
            .and_then(|base| Url::options().base_url(Some(&base)).parse(href).ok())
    };
    let (Some(a), Some(b)) = (resolve(BASE_A), resolve(BASE_B)) else {
        return true;
    };

    if a.host_str() == Some(BASE_A) && b.host_str() == Some(BASE_B) {
        return false;
    }

    match a.host_str() {
        Some(host) => !internal_hosts.contains(host.trim_end_matches('.')),
        None => !matches!(a.scheme(), "mailto" | "tel"),
    }
}

/// What the filter decided for one attribute.
pub(crate) enum Decision<'u> {
    /// Not a `rel` matter: the caller's other rules apply.
    Pass,
    /// Replace the value.
    Value(Cow<'u, str>),
    /// Remove the attribute.
    Drop,
}

#[derive(Default)]
struct LinkState {
    /// Whether the link's `href` is external; `None` until an `href` was seen.
    external: Option<bool>,
    blank: bool,
    /// Index of the next link, into `authored`.
    next: usize,
}

/// The `rel` rules of one cleaning run.
pub(crate) struct RelFilter {
    /// Tokens every link gets.
    all: Vec<String>,
    /// Tokens only external links get.
    external: Vec<String>,
    internal_hosts: BTreeSet<String>,
    /// Author tokens by link, in document order.
    authored: Vec<Vec<String>>,
    state: Mutex<LinkState>,
}

impl RelFilter {
    /// The rules for `profile`, or `None` when it needs none: neither an external `rel` nor kept
    /// tokens, so the plain `link_rel` of `ammonia` does the work.
    pub(crate) fn new(profile: &Profile, authored: Vec<Vec<String>>) -> Option<Self> {
        if !profile.rel_hook() {
            return None;
        }

        let external = profile.external_link_rel.as_deref();
        let all = match external {
            // The profile names the external value itself, so `link_rel` does not apply.
            Some(_) => profile.nofollow.then(|| "nofollow".to_owned()).into_iter().collect(),
            None => profile
                .effective_rel()
                .map(|rel| rel.split_ascii_whitespace().map(str::to_owned).collect())
                .unwrap_or_default(),
        };

        Some(Self {
            all,
            external: external
                .map(|rel| rel.split_ascii_whitespace().map(str::to_owned).collect())
                .unwrap_or_default(),
            internal_hosts: profile.internal_hosts.clone(),
            authored,
            state: Mutex::new(LinkState::default()),
        })
    }

    /// Whether the profile keeps author tokens, so that [`RelFilter::harvest`] has work to do.
    pub(crate) fn keeps_tokens(profile: &Profile) -> bool {
        profile.rel_hook() && !profile.keep_rel.is_empty()
    }

    /// The decision for one attribute of an `<a>` element.
    pub(crate) fn filter<'u>(&self, attribute: &str, value: &'u str) -> Decision<'u> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);

        match attribute {
            "href" => {
                state.external = Some(is_external(value, &self.internal_hosts));
                Decision::Pass
            }
            "target" => {
                state.blank = value.trim().eq_ignore_ascii_case("_blank");
                Decision::Pass
            }
            "rel" if value == SLOT => {
                let index = state.next;
                // A link without an `href` (or whose `href` the profile removed) navigates
                // nowhere, so it is not external.
                let external = state.external.unwrap_or(false);
                let blank = state.blank;
                *state = LinkState {
                    next: index + 1,
                    ..LinkState::default()
                };
                drop(state);

                let mut rel: Vec<&str> = Vec::new();
                if external {
                    rel.extend(self.external.iter().map(String::as_str));
                }
                rel.extend(self.all.iter().map(String::as_str));
                if blank {
                    rel.push("noopener");
                }
                if let Some(kept) = self.authored.get(index) {
                    rel.extend(kept.iter().map(String::as_str));
                }

                let mut seen = BTreeSet::new();
                rel.retain(|token| seen.insert(token.to_ascii_lowercase()));

                if rel.is_empty() {
                    Decision::Drop
                } else {
                    Decision::Value(Cow::Owned(rel.join(" ")))
                }
            }
            // An author `rel` cannot reach this point; if one ever does, it is not trusted.
            "rel" => Decision::Drop,
            _ => Decision::Pass,
        }
    }

    /// The allowed `rel` tokens of every link in `html`, in document order. `tags` and
    /// `clean_content` must be the sets of the real pass, so that both passes see the same links.
    pub(crate) fn harvest(
        profile: &Profile,
        tags: &StrSet<'_>,
        clean_content: &StrSet<'_>,
        html: &str,
    ) -> Vec<Vec<String>> {
        if !tags.contains("a") {
            return Vec::new();
        }

        let keep = profile.keep_rel.clone();
        // The tokens of the link being read, and the finished links.
        let found = Arc::new(Mutex::new((Vec::<String>::new(), Vec::<Vec<String>>::new())));
        let sink = Arc::clone(&found);

        let mut builder = Builder::empty();
        builder
            .tags(tags.clone())
            .clean_content_tags(clean_content.clone())
            .tag_attributes(HashMap::from([("a", StrSet::from(["rel"]))]))
            .link_rel(None)
            .set_tag_attribute_value("a", MARKER, "")
            .attribute_filter(move |element, attribute, value| {
                if element == "a" {
                    let mut found = sink.lock().unwrap_or_else(PoisonError::into_inner);

                    match attribute {
                        "rel" => {
                            for token in tokens(value) {
                                if keep.contains(&token) && !found.0.contains(&token) {
                                    found.0.push(token);
                                }
                            }
                        }
                        MARKER => {
                            let link = std::mem::take(&mut found.0);
                            found.1.push(link);
                        }
                        _ => {}
                    }
                }

                None
            });
        let _ = builder.clean(html);

        let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);

        std::mem::take(&mut found.1)
    }
}
