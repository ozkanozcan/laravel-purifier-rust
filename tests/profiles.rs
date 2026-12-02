//! Allowed markup survives, per profile, and the profile options do what they say.

use laravel_purifier::{Mode, Profile, Purifier, RelativeUrls, Target};

const ARTICLE: &str = concat!(
    "<h2>Title</h2><p>Some <strong>bold</strong>, <em>italic</em> and <u>underlined</u> text with ",
    "<a href=\"https://example.com/a?b=1&amp;c=2\" title=\"Example\">a link</a>.</p>",
    "<ul><li>one</li><li>two</li></ul><blockquote>quote</blockquote><pre><code>let x = 1;</code></pre>",
    "<img src=\"https://example.com/i.png\" alt=\"pic\" width=\"10\" height=\"10\">",
    "<table><thead><tr><th scope=\"col\">A</th></tr></thead><tbody><tr><td colspan=\"2\">1</td></tr></tbody></table>",
);

#[test]
fn the_default_profile_keeps_ordinary_markup() {
    let cleaned = Purifier::new().clean(ARTICLE);

    for expected in [
        "<h2>Title</h2>",
        "<strong>bold</strong>",
        "<em>italic</em>",
        "<u>underlined</u>",
        "href=\"https://example.com/a?b=1&amp;c=2\"",
        "title=\"Example\"",
        "<ul><li>one</li><li>two</li></ul>",
        "<blockquote>quote</blockquote>",
        "<pre><code>let x = 1;</code></pre>",
        "<img src=\"https://example.com/i.png\" alt=\"pic\" width=\"10\" height=\"10\">",
        "<th scope=\"col\">A</th>",
        "<td colspan=\"2\">1</td>",
    ] {
        assert!(cleaned.contains(expected), "missing `{expected}` in {cleaned}");
    }
}

#[test]
fn the_default_profile_is_the_clean_function() {
    assert_eq!(laravel_purifier::clean(ARTICLE), Purifier::new().clean(ARTICLE));
    assert_eq!(
        laravel_purifier::clean_with(ARTICLE, "strict"),
        Purifier::new().clean_with(ARTICLE, "strict")
    );
}

#[test]
fn strict_keeps_only_inline_formatting() {
    let cleaned = Purifier::new()
        .clean_with("<h1>T</h1><p class=\"x\">a <b>b</b><br><i>c</i> <a href=\"https://a.test\">l</a><img src=\"https://a.test/i.png\"></p>", "strict")
        .unwrap_or_default();

    assert_eq!(cleaned, "T<p>a <b>b</b><br><i>c</i> l</p>");
}

#[test]
fn text_removes_all_markup() {
    let cleaned = Purifier::new().clean_with("<p>Hello <b>world</b></p><script>x()</script> &amp; more", "text");

    assert_eq!(cleaned.unwrap_or_default(), "Hello world &amp; more");
}

#[test]
fn comment_allows_basic_markup_and_marks_links_nofollow() {
    let cleaned = Purifier::new()
        .clean_with(
            "<p>Hi <b>you</b> <a href=\"https://a.test\" target=\"_blank\" onclick=\"x()\">link</a> <a href=\"/relative\">rel</a><img src=\"https://a.test/i.png\"></p>",
            "comment",
        )
        .unwrap_or_default();

    assert_eq!(
        cleaned,
        "<p>Hi <b>you</b> <a href=\"https://a.test\" rel=\"noopener noreferrer nofollow\">link</a> \
         <a rel=\"noopener noreferrer nofollow\">rel</a></p>"
    );
}

#[test]
fn rich_text_keeps_editor_output() {
    let html = concat!(
        "<p class=\"lead\" style=\"text-align: center; color: #333\" lang=\"en\">Intro</p>",
        "<figure><img src=\"https://a.test/i.png\" alt=\"x\" loading=\"lazy\"><figcaption>cap</figcaption></figure>",
        "<ol start=\"3\"><li>a</li></ol>",
        "<table border=\"1\" width=\"100%\"><colgroup><col span=\"1\"></colgroup><tr><td align=\"center\" valign=\"top\">c</td></tr></table>",
        "<details open><summary>s</summary>d</details>",
        "<a href=\"https://a.test\" target=\"_blank\">out</a>",
    );
    let cleaned = Purifier::new().clean_with(html, "rich-text").unwrap_or_default();

    for expected in [
        "<p class=\"lead\" lang=\"en\" style=\"text-align:center;color:#333\">",
        "<figure><img src=\"https://a.test/i.png\" alt=\"x\" loading=\"lazy\"><figcaption>cap</figcaption></figure>",
        "<ol start=\"3\">",
        "<td align=\"center\" valign=\"top\">",
        "<details open=\"\"><summary>s</summary>d</details>",
        "target=\"_blank\"",
        "rel=\"noopener noreferrer\"",
    ] {
        // Attribute order is the sanitizer's choice; compare by presence per attribute.
        let found = expected
            .trim_matches(['<', '>'])
            .split(' ')
            .all(|part| cleaned.contains(part.trim_matches(['<', '>'])));

        assert!(found, "missing `{expected}` in {cleaned}");
    }
    assert!(!cleaned.contains("script"));
}

#[test]
fn tags_attributes_and_classes_are_configurable() {
    let profile = Profile::empty()
        .tags(["p", "span", "a"])
        .attributes("a", ["href"])
        .attributes("*", ["data-id", "class"])
        .classes("span", ["keep"])
        .url_schemes(["https"]);

    assert_eq!(
        profile.clean("<p data-id=\"1\" class=\"any\">x</p>"),
        "<p data-id=\"1\" class=\"any\">x</p>"
    );
    assert_eq!(
        profile.clean("<span class=\"keep drop\">x</span>"),
        "<span class=\"keep\">x</span>"
    );
    assert_eq!(
        profile.clean("<span class=\"drop\">x</span>"),
        "<span class=\"\">x</span>"
    );
    assert_eq!(
        profile.clean("<a href=\"http://a.test\">x</a>"),
        "<a rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(profile.clean("<div>x</div>"), "x");
}

#[test]
fn a_class_list_for_every_tag_applies_to_each_allowed_tag() {
    let profile = Profile::empty()
        .tags(["p", "b"])
        .classes("*", ["a"])
        .classes("b", ["b-only"]);

    assert_eq!(
        profile.clean("<p class=\"a z\">x</p><b class=\"a b-only\">y</b>"),
        "<p class=\"a\">x</p><b class=\"b-only\">y</b>"
    );
}

#[test]
fn add_and_remove_tags() {
    let profile = Profile::strict().add_tags(["S", " del "]).remove_tags(["u"]);

    assert_eq!(profile.clean("<s>a</s><del>b</del><u>c</u>"), "<s>a</s><del>b</del>c");
}

#[test]
fn link_rel_defaults_and_overrides() {
    let html = "<a href=\"https://a.test\" rel=\"me\">x</a>";

    assert_eq!(
        Profile::standard().clean(html),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(
        Profile::standard().nofollow(true).clean(html),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer nofollow\">x</a>"
    );
    assert_eq!(
        Profile::standard()
            .link_rel(Some("noopener ugc"))
            .nofollow(true)
            .clean(html),
        "<a href=\"https://a.test\" rel=\"noopener ugc nofollow\">x</a>"
    );
    assert_eq!(
        Profile::standard().link_rel(None).clean(html),
        "<a href=\"https://a.test\">x</a>"
    );
    assert_eq!(
        Profile::standard().link_rel(None).nofollow(true).clean(html),
        "<a href=\"https://a.test\" rel=\"nofollow\">x</a>"
    );
}

#[test]
fn author_supplied_rel_cannot_be_kept_by_allowing_the_attribute() {
    let profile = Profile::standard()
        .add_attributes("a", ["rel"])
        .add_attributes("*", ["rel"]);

    assert_eq!(
        profile.clean("<a href=\"https://a.test\" rel=\"opener\">x</a>"),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer\">x</a>"
    );
}

#[test]
fn target_handling() {
    let html = "<a href=\"https://a.test\" target=\"_blank\">a</a><a href=\"https://b.test\" target=\"somewindow\">b</a><a href=\"https://c.test\">c</a>";

    assert_eq!(
        Profile::standard().clean(html),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer\">a</a><a href=\"https://b.test\" rel=\"noopener noreferrer\">b</a><a href=\"https://c.test\" rel=\"noopener noreferrer\">c</a>"
    );

    let kept = Profile::standard().target(Target::Keep).clean(html);

    assert!(
        kept.contains("<a href=\"https://a.test\" target=\"_blank\" rel=\"noopener noreferrer\">a</a>")
            || kept.contains("target=\"_blank\"")
    );
    assert!(!kept.contains("somewindow"));
    assert!(kept.contains("rel=\"noopener noreferrer\""));
    assert_eq!(kept.matches("target=").count(), 1);

    let forced = Profile::standard().target(Target::Blank).clean(html);

    assert_eq!(forced.matches("target=\"_blank\"").count(), 3);
    assert_eq!(forced.matches("rel=\"noopener noreferrer\"").count(), 3);

    // Even when the profile asks for no rel at all, a target never goes without noopener.
    let bare = Profile::standard()
        .target(Target::Blank)
        .link_rel(None)
        .clean("<a href=\"https://a.test\">a</a>");

    assert!(bare.contains("noopener"));
}

#[test]
fn relative_urls_can_be_denied() {
    let html = "<a href=\"/docs\">d</a><img src=\"a.png\"><a href=\"https://a.test/x\">e</a>";

    assert_eq!(
        Profile::standard().clean(html),
        "<a href=\"/docs\" rel=\"noopener noreferrer\">d</a><img src=\"a.png\"><a href=\"https://a.test/x\" rel=\"noopener noreferrer\">e</a>"
    );
    assert_eq!(
        Profile::standard().relative_urls(RelativeUrls::Deny).clean(html),
        "<a rel=\"noopener noreferrer\">d</a><img><a href=\"https://a.test/x\" rel=\"noopener noreferrer\">e</a>"
    );
}

#[test]
fn comments_can_be_kept() {
    assert_eq!(
        Profile::standard().strip_comments(false).clean("a<!-- note -->b"),
        "a<!-- note -->b"
    );
}

#[test]
fn ids_can_be_prefixed() {
    let profile = Profile::standard().add_attributes("*", ["id"]).id_prefix(Some("user-"));

    assert_eq!(profile.clean("<p id=\"intro\">x</p>"), "<p id=\"user-intro\">x</p>");
}

#[test]
fn max_length_cuts_markup_and_never_exceeds_the_limit() {
    let html = "<p>The quick <b>brown fox</b> jumps over the lazy dog</p>";

    for limit in 0..=html.len() + 5 {
        let cleaned = Profile::standard().max_length(Some(limit)).clean(html);

        assert!(cleaned.chars().count() <= limit, "limit {limit}: {cleaned}");
        assert!(
            !cleaned.contains("<b>") || cleaned.contains("</b>"),
            "unclosed tag at {limit}: {cleaned}"
        );
    }

    assert_eq!(Profile::standard().max_length(Some(1000)).clean(html), html);
    assert_eq!(Profile::standard().max_length(Some(0)).clean(html), "");
    assert_eq!(
        Profile::text().max_length(Some(9)).clean("<p>Hello there, world</p>"),
        "Hello the"
    );
}

#[test]
fn max_length_counts_characters_and_does_not_cut_entities() {
    assert_eq!(Profile::text().max_length(Some(4)).clean("ağış üç"), "ağış");
    assert_eq!(Profile::text().max_length(Some(7)).clean("a &amp; b"), "a &amp;");
    assert_eq!(Profile::text().max_length(Some(6)).clean("a &amp; b"), "a ");
    assert_eq!(Profile::text().max_length(Some(9)).clean("a &amp; b"), "a &amp; b");
}

#[test]
fn max_length_applies_in_escape_mode() {
    let cleaned = Profile::standard()
        .mode(Mode::Escape)
        .max_length(Some(12))
        .clean("<blink>a long text</blink>");

    assert!(cleaned.chars().count() <= 12, "{cleaned}");
    assert!(!cleaned.contains('<'));
}

#[test]
fn the_purifier_picks_profiles_by_name() {
    let purifier = Purifier::new()
        .profile("headline", Profile::empty().tags(["em"]).max_length(Some(10)))
        .default_profile("headline")
        .unwrap_or_default();

    assert_eq!(purifier.default_profile_name(), "headline");
    assert_eq!(purifier.clean("<em>big</em> <b>news</b> today"), "<em>b</em>");
    assert_eq!(
        purifier.clean_with("<b>x</b>", "strict").unwrap_or_default(),
        "<b>x</b>"
    );
    assert!(purifier.get("comment").is_some());
    assert_eq!(
        purifier.profile_names().collect::<Vec<_>>(),
        ["comment", "default", "headline", "rich-text", "strict", "text"]
    );
}

#[test]
fn input_helpers() {
    let purifier = Purifier::new();
    let mut value = String::from("<b>x</b><script>y()</script>");

    purifier.clean_in_place(&mut value);

    assert_eq!(value, "<b>x</b>");
    assert_eq!(
        purifier.clean_option(Some("<i>a</i><script></script>")),
        Some("<i>a</i>".to_owned())
    );
    assert_eq!(purifier.clean_option(None), None);
}

#[test]
fn options_parse_from_text() {
    assert_eq!("Escape".parse::<Mode>(), Ok(Mode::Escape));
    assert_eq!(" strip ".parse::<Mode>(), Ok(Mode::Strip));
    assert_eq!("blank".parse::<Target>(), Ok(Target::Blank));
    assert_eq!("deny".parse::<RelativeUrls>(), Ok(RelativeUrls::Deny));
    assert_eq!(Mode::Escape.to_string(), "escape");
    assert!("sideways".parse::<Mode>().is_err());
}

#[test]
fn empty_and_plain_input() {
    assert_eq!(Profile::standard().clean(""), "");
    assert_eq!(Profile::standard().clean("plain"), "plain");
    assert_eq!(Profile::standard().clean("a & b < c"), "a &amp; b &lt; c");
}
