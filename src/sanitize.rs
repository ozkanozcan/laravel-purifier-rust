//! The cleaning pipeline: profile to `ammonia` builder, escape pre-pass and length limit.

use std::borrow::Cow;

use ammonia::{Builder, UrlRelative};

use crate::options::{Mode, RelativeUrls, Target};
use crate::profile::{ANY_TAG, Profile, StrMap, StrSet};
use crate::rel::{self, Decision, RelFilter};

/// Tags that are never allowed, whatever the profile says.
const BLOCKED_TAGS: &[&str] = &[
    "applet",
    "base",
    "embed",
    "frame",
    "frameset",
    "iframe",
    "link",
    "math",
    "meta",
    "noembed",
    "noframes",
    "noscript",
    "object",
    "plaintext",
    "portal",
    "script",
    "style",
    "svg",
    "template",
    "xmp",
];

/// Disallowed tags that are removed together with their content, because their content is code,
/// foreign markup or raw text rather than prose.
const CLEAN_CONTENT_TAGS: &[&str] = &[
    "applet", "embed", "frame", "frameset", "iframe", "math", "noembed", "noframes", "noscript", "object", "script",
    "style", "svg", "template", "xmp",
];

/// URL schemes that are never allowed.
const BLOCKED_SCHEMES: &[&str] = &["javascript", "vbscript"];

/// Substrings that make an inline `style` value unsafe.
const STYLE_DENY: &[&str] = &[
    "url(",
    "expression",
    "javascript:",
    "vbscript:",
    "@import",
    "behavior",
    "-moz-binding",
    "/*",
    "\\",
    "<",
    ">",
];

fn tag_allowed(profile: &Profile, tag: &str) -> bool {
    profile.tags.contains(tag) && !BLOCKED_TAGS.contains(&tag)
}

fn attribute_allowed(name: &str) -> bool {
    !name.starts_with("on") && name != "srcdoc" && name != "rel" && !name.is_empty()
}

fn style_is_safe(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();

    !STYLE_DENY.iter().any(|needle| lowered.contains(needle))
}

pub(crate) fn clean(profile: &Profile, html: &str) -> String {
    let prepared: Cow<'_, str> = match profile.mode {
        Mode::Strip => Cow::Borrowed(html),
        Mode::Escape => Cow::Owned(escape_disallowed_tags(html, |tag| tag_allowed(profile, tag))),
    };
    let cleaned = run(profile, &prepared);

    match profile.max_length {
        Some(limit) if cleaned.chars().count() > limit => truncate(profile, &cleaned, limit),
        _ => cleaned,
    }
}

fn run(profile: &Profile, html: &str) -> String {
    let tags: StrSet<'_> = profile
        .tags
        .iter()
        .map(String::as_str)
        .filter(|tag| tag_allowed(profile, tag))
        .collect();
    let clean_content: StrSet<'_> = CLEAN_CONTENT_TAGS
        .iter()
        .copied()
        .filter(|tag| !tags.contains(tag))
        .collect();

    // Class lists: `*` expands to every allowed tag; a tag's own list wins over `*`.
    let mut classes: StrMap<'_, StrSet<'_>> = StrMap::new();
    if let Some(any) = profile.classes.get(ANY_TAG) {
        for tag in &tags {
            classes.entry(tag).or_default().extend(any.iter().map(String::as_str));
        }
    }
    for (tag, list) in &profile.classes {
        if tag != ANY_TAG && tags.contains(tag.as_str()) {
            classes.insert(tag, list.iter().map(String::as_str).collect());
        }
    }

    let style_allowed = !profile.style_properties.is_empty();
    let keep = |tag: &str, attribute: &str| {
        attribute_allowed(attribute)
            && (attribute != "style" || style_allowed)
            && (attribute != "target" || tag != "a" || profile.target == Target::Strip)
            && !(attribute == "class" && classes.contains_key(tag))
    };

    let mut tag_attributes: StrMap<'_, StrSet<'_>> = StrMap::new();
    let mut generic: StrSet<'_> = StrSet::new();

    if let Some(list) = profile.attributes.get(ANY_TAG) {
        // Generic `class` conflicts with any per-tag class list in the sanitizer, so it is
        // expanded per tag instead.
        for attribute in list.iter().map(String::as_str) {
            if attribute == "class" {
                for tag in &tags {
                    if !classes.contains_key(tag) {
                        tag_attributes.entry(tag).or_default().insert("class");
                    }
                }
            } else if keep("*", attribute) {
                generic.insert(attribute);
            }
        }
    }
    for (tag, list) in &profile.attributes {
        if tag == ANY_TAG || !tags.contains(tag.as_str()) {
            continue;
        }
        let entry: StrSet<'_> = list
            .iter()
            .map(String::as_str)
            .filter(|attribute| keep(tag, attribute) && *attribute != "target")
            .collect();
        if !entry.is_empty() {
            tag_attributes.entry(tag).or_default().extend(entry);
        }
    }
    tag_attributes.retain(|_, list| !list.is_empty());

    // Per-link `rel` rules (an external value, kept author tokens) need the `link_rel` slot, see
    // the `rel` module. Without them the plain `link_rel` of the sanitizer is enough.
    let authored = if RelFilter::keeps_tokens(profile) {
        RelFilter::harvest(profile, &tags, &clean_content, html)
    } else {
        Vec::new()
    };
    let rel_filter = if tags.contains("a") {
        RelFilter::new(profile, authored)
    } else {
        None
    };
    let rel = match rel_filter {
        Some(_) => Some(rel::SLOT.to_owned()),
        None => profile.effective_rel(),
    };

    let mut builder = Builder::empty();

    let schemes: StrSet<'_> = profile
        .url_schemes
        .iter()
        .map(String::as_str)
        .filter(|scheme| !BLOCKED_SCHEMES.contains(scheme))
        .collect();

    builder
        .tags(tags.clone())
        .clean_content_tags(clean_content)
        .tag_attributes(tag_attributes)
        .generic_attributes(generic)
        .allowed_classes(classes)
        .url_schemes(schemes)
        .link_rel(rel.as_deref())
        .strip_comments(profile.strip_comments)
        .id_prefix(profile.id_prefix.as_deref())
        .url_relative(match profile.relative_urls {
            RelativeUrls::Allow => UrlRelative::PassThrough,
            RelativeUrls::Deny => UrlRelative::Deny,
        })
        .attribute_filter(move |element, attribute, value| {
            if element == "a"
                && let Some(filter) = &rel_filter
            {
                match filter.filter(attribute, value) {
                    Decision::Pass => {}
                    Decision::Value(value) => return Some(value),
                    Decision::Drop => return None,
                }
            }

            if attribute == "style" && !style_is_safe(value) {
                None
            } else {
                Some(Cow::Borrowed(value))
            }
        });

    if style_allowed {
        builder.filter_style_properties(profile.style_properties.iter().map(String::as_str).collect());
    }

    if tags.contains("a") {
        match profile.target {
            Target::Strip => {}
            Target::Keep => {
                builder.add_tag_attribute_values("a", "target", ["_blank", "_self"]);
            }
            Target::Blank => {
                builder.set_tag_attribute_value("a", "target", "_blank");
            }
        }
    }

    let output = builder.clean(html).to_string();

    // The slot is always replaced by the filter. Should a future sanitizer release stop handing it
    // to the filter, the marker is removed here so it can never reach a page.
    if output.contains(rel::SLOT) {
        return output.replace(&format!(" rel=\"{}\"", rel::SLOT), "");
    }

    output
}

/// Turn every tag the profile does not allow into visible text by escaping its `<`.
///
/// This only ever makes markup safer, because the result still goes through the sanitizer; the
/// scan just has to find disallowed tag starts, and it skips over the allowed tags (and the quoted
/// attribute values inside them) so those stay intact.
fn escape_disallowed_tags(input: &str, allowed: impl Fn(&str) -> bool) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len() + 16);
    let mut copied = 0;
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }

        let name_start = if bytes.get(index + 1) == Some(&b'/') {
            index + 2
        } else {
            index + 1
        };
        let name_end = bytes[name_start..]
            .iter()
            .position(|byte| !(byte.is_ascii_alphanumeric() || *byte == b'-'))
            .map_or(bytes.len(), |offset| name_start + offset);

        if name_end == name_start || !bytes[name_start].is_ascii_alphabetic() {
            // Not a tag start (`<3`, `<!--`, `<!doctype`): the parser handles it.
            index += 1;
            continue;
        }

        let name = input[name_start..name_end].to_ascii_lowercase();

        if allowed(&name) {
            index = tag_end(bytes, name_end);
        } else {
            output.push_str(&input[copied..index]);
            output.push_str("&lt;");
            index += 1;
            copied = index;
        }
    }

    output.push_str(&input[copied..]);

    output
}

/// The index after the `>` that closes a tag whose name ends at `from`, skipping quoted values
/// that follow `=`.
fn tag_end(bytes: &[u8], from: usize) -> usize {
    let mut index = from;

    while index < bytes.len() {
        match bytes[index] {
            b'>' => return index + 1,
            b'=' => {
                index += 1;
                while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                    index += 1;
                }
                if let Some(&quote @ (b'"' | b'\'')) = bytes.get(index) {
                    index += 1;
                    while index < bytes.len() && bytes[index] != quote {
                        index += 1;
                    }
                    index += 1;
                }
            }
            _ => index += 1,
        }
    }

    bytes.len()
}

/// Cut already cleaned markup to `limit` characters and clean it again, which closes the tags the
/// cut left open and drops a tag or entity that was cut in half. The cut moves back until the
/// closing tags fit as well.
fn truncate(profile: &Profile, cleaned: &str, limit: usize) -> String {
    // Cleaning the already clean markup again with the limit removed must not recurse.
    let mut inner = profile.clone();
    inner.max_length = None;
    // Escaped text is already text; a second escape pass would double-escape nothing, but the
    // mode has no job left here.
    inner.mode = Mode::Strip;

    let mut cut = limit;

    loop {
        let head = prefix(cleaned, cut);
        let result = run(&inner, head);
        let length = result.chars().count();

        if length <= limit {
            return result;
        }
        if cut == 0 {
            return String::new();
        }

        cut = cut.saturating_sub(length - limit).min(cut - 1);
    }
}

/// The first `characters` characters, without a trailing partial tag or entity.
fn prefix(text: &str, characters: usize) -> &str {
    let end = text
        .char_indices()
        .nth(characters)
        .map_or(text.len(), |(index, _)| index);
    let mut head = &text[..end];

    if let Some(open) = head.rfind('<')
        && !head[open..].contains('>')
    {
        head = &head[..open];
    }
    if let Some(amp) = head.rfind('&')
        && !head[amp..].contains(';')
        && head.len() - amp <= 10
    {
        head = &head[..amp];
    }

    head
}
