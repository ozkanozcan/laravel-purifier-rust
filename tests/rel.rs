//! Per-link `rel`: `external_link_rel` with `internal_hosts`, and `keep_rel`.

use laravel_purifier::{Mode, Profile, Purifier, Target};

fn site() -> Profile {
    Profile::standard()
        .external_link_rel(Some("noopener"))
        .internal_hosts(["ozkanozcan.com", "www.ozkanozcan.com"])
}

/// The `rel` of every `<a>` in `html`, in order (`None` when it has none).
fn rels(html: &str) -> Vec<Option<String>> {
    html.split("<a")
        .skip(1)
        .map(|tag| {
            let tag = &tag[..tag.find('>').expect("a closed tag")];

            tag.split("rel=\"")
                .nth(1)
                .map(|rest| rest[..rest.find('"').expect("a closed value")].to_owned())
        })
        .collect()
}

fn rel_of(profile: &Profile, href: &str) -> Option<String> {
    let html = profile.clean(&format!("<a href=\"{href}\">x</a>"));

    rels(&html).remove(0)
}

#[test]
fn only_external_links_get_the_value() {
    let html = r##"<p><a href="https://example.org/x">a</a> <a href="https://ozkanozcan.com/blog">b</a> <a href="https://www.ozkanozcan.com">c</a> <a href="/blog/">d</a> <a href="#top">e</a> <a href="?page=2">f</a> <a href="blog/post">g</a> <a href="../up">h</a></p>"##;

    assert_eq!(
        site().clean(html),
        r##"<p><a href="https://example.org/x" rel="noopener">a</a> <a href="https://ozkanozcan.com/blog">b</a> <a href="https://www.ozkanozcan.com">c</a> <a href="/blog/">d</a> <a href="#top">e</a> <a href="?page=2">f</a> <a href="blog/post">g</a> <a href="../up">h</a></p>"##
    );
}

#[test]
fn internal_means_a_listed_host_without_case_port_or_trailing_dot() {
    let profile = site();

    for href in [
        "HTTPS://OzkanOzcan.COM/x",
        "http://www.ozkanozcan.com/x",
        "https://ozkanozcan.com:8443/x",
        "https://ozkanozcan.com./x",
        "https://user:pass@ozkanozcan.com/x",
        "//ozkanozcan.com/x",
        "//WWW.ozkanozcan.com",
        "\\\\ozkanozcan.com/x",
        "/\\ozkanozcan.com/x",
        "  https://ozkanozcan.com/x  ",
        "htt\tps://ozkanozcan.com/x",
        "https://ozkanozcan.com",
    ] {
        assert_eq!(rel_of(&profile, href), None, "{href:?} is internal");
    }

    let ftp = site().url_schemes(["http", "https", "ftp"]);

    assert_eq!(rel_of(&ftp, "ftp://ozkanozcan.com/file"), None);
    assert_eq!(rel_of(&ftp, "ftp://evil.test/file").as_deref(), Some("noopener"));
}

#[test]
fn lookalike_and_tricky_hosts_are_external() {
    let profile = site();

    for href in [
        "https://ozkanozcan.com.evil.test/",
        "https://evil.test/ozkanozcan.com",
        "https://evil.test/?u=https://ozkanozcan.com",
        "https://evil.test#ozkanozcan.com",
        "https://ozkanozcan.com@evil.test/",
        "https://ozkanozcan.com:80@evil.test/",
        "https://sub.ozkanozcan.com/",
        "https://notozkanozcan.com/",
        "https://ozkanozcan.co/",
        "//evil.test/x",
        "//a.invalid/x",
        "//b.invalid/x",
        "https://a.invalid/",
        "\\\\evil.test/x",
        "http://[::1]/x",
        "http://127.0.0.1/x",
        "https://\u{00f6}zkanozcan.com/",
    ] {
        assert_eq!(
            rel_of(&profile, href).as_deref(),
            Some("noopener"),
            "{href:?} is external"
        );
    }
}

#[test]
fn an_unparsable_href_is_removed_by_the_sanitizer_before_the_rel_rules_see_it() {
    assert_eq!(
        site().clean("<a href=\"https://ozkanozcan.com%40evil.test/\">x</a>"),
        "<a>x</a>"
    );
}

#[test]
fn mailto_and_tel_are_internal_and_other_schemes_without_a_host_are_not() {
    let profile = site();

    assert_eq!(rel_of(&profile, "mailto:me@example.org"), None);
    assert_eq!(rel_of(&profile, "MAILTO:me@example.org"), None);
    assert_eq!(rel_of(&profile, "tel:+900000000"), None);

    // `data:` is not allowed by the standard profile, so allow it to see the classification.
    let data = site().url_schemes(["http", "https", "data"]);

    assert_eq!(rel_of(&data, "data:text/plain,hi").as_deref(), Some("noopener"));
}

#[test]
fn the_host_comparison_follows_the_url_parser() {
    // An internationalized host and its punycode form are the same host.
    let profile = Profile::standard()
        .external_link_rel(Some("noopener"))
        .internal_hosts(["B\u{00fc}cher.example"]);

    assert_eq!(rel_of(&profile, "https://xn--bcher-kva.example/"), None);
    assert_eq!(rel_of(&profile, "https://BÜCHER.example/"), None);
    assert_eq!(rel_of(&profile, "https://books.example/").as_deref(), Some("noopener"));

    // Hosts can be given as URLs; blank entries are ignored.
    let profile =
        Profile::standard()
            .external_link_rel(Some("noopener"))
            .internal_hosts(["https://Example.com/path", "  ", ""]);

    assert_eq!(rel_of(&profile, "https://example.com/x"), None);
}

#[test]
fn without_internal_hosts_every_absolute_link_is_external() {
    let profile = Profile::standard().external_link_rel(Some("noopener"));

    assert_eq!(rel_of(&profile, "https://ozkanozcan.com/").as_deref(), Some("noopener"));
    assert_eq!(rel_of(&profile, "/relative"), None);
}

#[test]
fn a_link_without_href_gets_no_external_value_and_state_does_not_leak() {
    let html = "<a href=\"https://example.org\">a</a><a name=\"x\">b</a><a href=\"/c\">c</a><a href=\"https://example.org\">d</a><a>e</a>";

    assert_eq!(
        rels(&site().clean(html)),
        [
            Some("noopener".to_owned()),
            None,
            None,
            Some("noopener".to_owned()),
            None
        ]
    );
}

#[test]
fn external_link_rel_replaces_link_rel_and_the_default() {
    let html = "<a href=\"https://example.org\">a</a><a href=\"/b\">b</a>";

    // The default `noopener noreferrer` does not reach any link.
    assert_eq!(
        site().clean(html),
        "<a href=\"https://example.org\" rel=\"noopener\">a</a><a href=\"/b\">b</a>"
    );
    // A custom `link_rel` does not either, whatever the call order.
    assert_eq!(
        Profile::standard()
            .link_rel(Some("ugc"))
            .external_link_rel(Some("noopener noreferrer"))
            .clean(html),
        "<a href=\"https://example.org\" rel=\"noopener noreferrer\">a</a><a href=\"/b\">b</a>"
    );
    assert_eq!(
        Profile::standard()
            .external_link_rel(Some("noopener noreferrer"))
            .link_rel(Some("ugc"))
            .clean(html),
        "<a href=\"https://example.org\" rel=\"noopener noreferrer\">a</a><a href=\"/b\">b</a>"
    );
    // `None` and blank turn the feature off again: `link_rel` applies to every link.
    for off in [None, Some(""), Some("  ")] {
        assert_eq!(
            Profile::standard()
                .external_link_rel(Some("noopener"))
                .external_link_rel(off)
                .clean(html),
            "<a href=\"https://example.org\" rel=\"noopener noreferrer\">a</a><a href=\"/b\" rel=\"noopener noreferrer\">b</a>"
        );
    }
}

#[test]
fn nofollow_still_applies_to_every_link() {
    let html = "<a href=\"https://example.org\">a</a><a href=\"/b\">b</a>";

    assert_eq!(
        site().nofollow(true).clean(html),
        "<a href=\"https://example.org\" rel=\"noopener nofollow\">a</a><a href=\"/b\" rel=\"nofollow\">b</a>"
    );
    // No duplicate when the external value already has it.
    assert_eq!(
        Profile::standard()
            .external_link_rel(Some("nofollow noopener"))
            .nofollow(true)
            .clean("<a href=\"https://example.org\">a</a>"),
        "<a href=\"https://example.org\" rel=\"nofollow noopener\">a</a>"
    );
}

#[test]
fn target_blank_never_goes_without_noopener() {
    let html = "<a href=\"/in\" target=\"_blank\">a</a><a href=\"https://example.org\" target=\"_blank\">b</a><a href=\"/self\" target=\"_self\">c</a><a href=\"/other\" target=\"x\">d</a>";

    let kept = site().target(Target::Keep).clean(html);

    assert_eq!(
        kept,
        "<a href=\"/in\" target=\"_blank\" rel=\"noopener\">a</a><a href=\"https://example.org\" target=\"_blank\" rel=\"noopener\">b</a><a href=\"/self\" target=\"_self\">c</a><a href=\"/other\">d</a>"
    );

    let forced = site()
        .target(Target::Blank)
        .clean("<a href=\"/in\">a</a><a href=\"https://example.org\">b</a>");

    assert_eq!(
        forced,
        "<a href=\"/in\" target=\"_blank\" rel=\"noopener\">a</a><a href=\"https://example.org\" target=\"_blank\" rel=\"noopener\">b</a>"
    );

    // An external value that lacks `noopener` still gets it next to a `_blank` target.
    let ugc = Profile::standard()
        .external_link_rel(Some("ugc"))
        .target(Target::Blank)
        .clean("<a href=\"https://example.org\">a</a><a href=\"/in\">b</a>");

    assert_eq!(
        ugc,
        "<a href=\"https://example.org\" target=\"_blank\" rel=\"ugc noopener\">a</a><a href=\"/in\" target=\"_blank\" rel=\"noopener\">b</a>"
    );

    // Same with kept tokens and the plain `link_rel`.
    let keep = Profile::standard()
        .link_rel(None)
        .keep_rel(["nofollow"])
        .target(Target::Blank)
        .clean("<a href=\"/in\" rel=\"nofollow\">a</a>");

    // `link_rel(None)` with a target is the old rule: every link gets `noopener noreferrer`.
    assert_eq!(
        keep,
        "<a href=\"/in\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">a</a>"
    );

    // With a custom `link_rel` the target still gets `noopener`.
    let custom = Profile::standard()
        .link_rel(Some("ugc"))
        .keep_rel(["nofollow"])
        .target(Target::Blank)
        .clean("<a href=\"/in\" rel=\"nofollow\">a</a>");

    assert_eq!(
        custom,
        "<a href=\"/in\" target=\"_blank\" rel=\"ugc noopener nofollow\">a</a>"
    );
}

#[test]
fn author_rel_is_still_removed_by_default_and_with_external_link_rel() {
    let html = "<a href=\"https://example.org\" rel=\"opener nofollow\">a</a><a href=\"/b\" rel=\"noopener\">b</a>";

    assert_eq!(
        Profile::standard().clean(html),
        "<a href=\"https://example.org\" rel=\"noopener noreferrer\">a</a><a href=\"/b\" rel=\"noopener noreferrer\">b</a>"
    );
    assert_eq!(
        site().clean(html),
        "<a href=\"https://example.org\" rel=\"noopener\">a</a><a href=\"/b\">b</a>"
    );
}

#[test]
fn keep_rel_keeps_only_listed_tokens() {
    let profile =
        Profile::standard()
            .link_rel(None)
            .keep_rel(["noopener", "noreferrer", "nofollow", "ugc", "sponsored"]);
    let clean = |rel: &str| rels(&profile.clean(&format!("<a href=\"https://a.test\" rel=\"{rel}\">x</a>"))).remove(0);

    assert_eq!(clean("nofollow").as_deref(), Some("nofollow"));
    assert_eq!(
        clean("nofollow ugc sponsored").as_deref(),
        Some("nofollow ugc sponsored")
    );
    assert_eq!(clean("me nofollow author friend").as_deref(), Some("nofollow"));
    assert_eq!(clean("NOFOLLOW UgC").as_deref(), Some("nofollow ugc"));
    assert_eq!(clean("nofollow nofollow NoFollow").as_deref(), Some("nofollow"));
    assert_eq!(clean("\tnofollow\n\r\u{c}ugc  ").as_deref(), Some("nofollow ugc"));
    assert_eq!(clean("no&#x66;ollow").as_deref(), Some("nofollow"));
    // Nothing allowed is left: no attribute.
    assert_eq!(clean("opener me"), None);
    assert_eq!(clean(""), None);
    assert_eq!(clean("   "), None);
    // Not separated by ASCII whitespace: one unknown token.
    assert_eq!(clean("nofollow,ugc"), None);
    assert_eq!(clean("nofollow;ugc"), None);
    assert_eq!(clean("nofollow/ugc"), None);
    assert_eq!(clean("nofollow\u{a0}ugc"), None);
    assert_eq!(clean("nofollow\u{2003}ugc"), None);
    assert_eq!(clean("nofollow\u{200b}"), None);
    assert_eq!(clean("\u{ff4e}ofollow"), None);
    assert_eq!(clean("nofollowx"), None);
}

#[test]
fn keep_rel_is_off_by_default_and_when_empty() {
    let html = "<a href=\"https://a.test\" rel=\"nofollow\">x</a>";

    assert_eq!(
        Profile::standard().link_rel(None).clean(html),
        "<a href=\"https://a.test\">x</a>"
    );
    assert_eq!(
        Profile::standard()
            .link_rel(None)
            .keep_rel(Vec::<String>::new())
            .clean(html),
        "<a href=\"https://a.test\">x</a>"
    );
    assert_eq!(
        Profile::standard()
            .link_rel(None)
            .keep_rel(["nofollow"])
            .keep_rel(["", "  "])
            .clean(html),
        "<a href=\"https://a.test\">x</a>"
    );
}

#[test]
fn keep_rel_adds_to_the_profile_value() {
    let html = "<a href=\"https://a.test\" rel=\"nofollow noopener\">x</a><a href=\"https://b.test\">y</a>";

    // `link_rel` applies to every link; kept tokens come after it, without duplicates.
    assert_eq!(
        Profile::standard().keep_rel(["nofollow", "noopener"]).clean(html),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer nofollow\">x</a><a href=\"https://b.test\" rel=\"noopener noreferrer\">y</a>"
    );
    // The profile's own value is never dropped because the author did not write it.
    assert_eq!(
        Profile::standard()
            .keep_rel(["ugc"])
            .clean("<a href=\"https://a.test\" rel=\"ugc\">x</a>"),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer ugc\">x</a>"
    );
    // `nofollow(true)` comes with the profile value.
    assert_eq!(
        Profile::comment()
            .keep_rel(["ugc", "nofollow"])
            .clean("<a href=\"https://a.test\" rel=\"ugc\">x</a>"),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer nofollow ugc\">x</a>"
    );
}

#[test]
fn keep_rel_combines_with_external_link_rel() {
    let profile = site().keep_rel(["nofollow", "ugc", "noopener"]);
    let html = "<a href=\"https://example.org\" rel=\"ugc nofollow\">a</a><a href=\"/in\" rel=\"ugc evil\">b</a><a href=\"/in2\">c</a><a href=\"https://example.org/2\">d</a><a href=\"https://example.org/3\" rel=\"noopener\">e</a>";

    assert_eq!(
        profile.clean(html),
        "<a href=\"https://example.org\" rel=\"noopener ugc nofollow\">a</a><a href=\"/in\" rel=\"ugc\">b</a><a href=\"/in2\">c</a><a href=\"https://example.org/2\" rel=\"noopener\">d</a><a href=\"https://example.org/3\" rel=\"noopener\">e</a>"
    );
}

#[test]
fn rel_values_stay_with_their_own_link() {
    let profile = Profile::standard().link_rel(None).keep_rel(["nofollow", "ugc"]);
    let html = "<p><a href=\"https://a.test\" rel=\"ugc\">1</a> <a href=\"https://b.test\">2</a> <a rel=\"nofollow\" href=\"https://c.test\">3</a> <b><a href=\"https://d.test\">4</a></b> <a href=\"https://e.test\" rel=\"ugc nofollow\">5</a></p>";

    assert_eq!(
        rels(&profile.clean(html)),
        [
            Some("ugc".to_owned()),
            None,
            Some("nofollow".to_owned()),
            None,
            Some("ugc nofollow".to_owned()),
        ]
    );
}

#[test]
fn links_that_are_dropped_do_not_shift_the_kept_tokens() {
    // Nested links, links inside removed containers and malformed markup change the tree; the
    // tokens must stay with the link they were written on.
    let profile = Profile::standard().link_rel(None).keep_rel(["nofollow", "ugc"]);
    let html = "<a href=\"https://1.test\" rel=\"ugc\"><a href=\"https://2.test\" rel=\"nofollow\">n</a></a>\
                <script><a href=\"https://3.test\" rel=\"ugc\">s</a></script>\
                <svg><a href=\"https://4.test\" rel=\"ugc\">v</a></svg>\
                <a href=\"https://5.test\" rel=\"nofollow\">5</a>\
                <table><a href=\"https://6.test\" rel=\"ugc\">t</a><tr><td>x</td></tr></table>\
                <a href=\"https://7.test\">7</a><a href=\"https://8.test\" rel=\"ugc\">8";
    let output = profile.clean(html);

    for (host, rel) in [
        ("1", Some("ugc")),
        ("2", Some("nofollow")),
        ("5", Some("nofollow")),
        ("6", Some("ugc")),
        ("7", None),
        ("8", Some("ugc")),
    ] {
        let tag_start = output
            .find(&format!("href=\"https://{host}.test\""))
            .unwrap_or_else(|| panic!("link {host} in {output}"));
        let tag = &output[output[..tag_start].rfind("<a").unwrap()..];
        let tag = &tag[..tag.find('>').unwrap()];

        assert_eq!(
            tag.split("rel=\"").nth(1).map(|rest| rest.split('"').next().unwrap()),
            rel,
            "link {host} in {output}"
        );
    }
    assert!(!output.contains("3.test") && !output.contains("4.test"), "{output}");
}

#[test]
fn escape_mode_and_max_length_keep_the_rules() {
    let profile = site().mode(Mode::Escape).keep_rel(["ugc"]);

    assert_eq!(
        profile.clean("<blink>x</blink><a href=\"https://example.org\" rel=\"ugc\">a</a><a href=\"/b\">b</a>"),
        "&lt;blink&gt;x&lt;/blink&gt;<a href=\"https://example.org\" rel=\"noopener ugc\">a</a><a href=\"/b\">b</a>"
    );

    let limited = site()
        .keep_rel(["ugc"])
        .max_length(Some(90))
        .clean("<a href=\"https://example.org\" rel=\"ugc\">abc</a><a href=\"/in\" rel=\"ugc\">def</a><a href=\"/third\">ghi</a>");

    assert_eq!(
        limited,
        "<a href=\"https://example.org\" rel=\"noopener ugc\">abc</a><a href=\"/in\" rel=\"ugc\">def</a>"
    );
}

#[test]
fn cleaning_is_idempotent_with_the_new_options() {
    let profile = site().keep_rel(["ugc", "nofollow"]).nofollow(true).target(Target::Keep);
    let html = "<a href=\"https://example.org\" target=\"_blank\" rel=\"ugc evil\">a</a><a href=\"/in\" rel=\"nofollow\">b</a><a href=\"https://www.ozkanozcan.com\">c</a>";
    let once = profile.clean(html);

    assert_eq!(profile.clean(&once), once);

    let keep_only = Profile::standard().keep_rel(["ugc"]);
    let once = keep_only.clean(html);

    assert_eq!(keep_only.clean(&once), once);
}

#[test]
fn text_and_strict_profiles_have_no_links_so_nothing_happens() {
    let html = "<a href=\"https://a.test\" rel=\"nofollow\">x</a>";

    assert_eq!(
        Profile::text()
            .external_link_rel(Some("noopener"))
            .keep_rel(["nofollow"])
            .clean(html),
        "x"
    );
    assert_eq!(
        Profile::strict()
            .external_link_rel(Some("noopener"))
            .keep_rel(["nofollow"])
            .clean(html),
        "x"
    );
}

#[test]
fn comment_profile_with_relative_urls_denied() {
    let profile = Profile::comment()
        .external_link_rel(Some("noopener ugc"))
        .internal_hosts(["a.test"]);

    assert_eq!(
        profile.clean("<a href=\"https://a.test/x\">i</a><a href=\"https://b.test\">e</a><a href=\"/rel\">r</a>"),
        "<a href=\"https://a.test/x\" rel=\"nofollow\">i</a><a href=\"https://b.test\" rel=\"noopener ugc nofollow\">e</a><a rel=\"nofollow\">r</a>"
    );
}

mod security {
    use super::*;

    /// Event handlers, forbidden tags and schemes must not survive any of the new settings.
    fn profiles() -> Vec<(&'static str, Profile)> {
        let all = [
            "noopener",
            "noreferrer",
            "nofollow",
            "ugc",
            "sponsored",
            "onclick",
            "javascript:alert(1)",
        ];

        vec![
            ("external", site()),
            ("keep", Profile::standard().keep_rel(all)),
            ("keep-no-link-rel", Profile::standard().link_rel(None).keep_rel(all)),
            ("both", site().keep_rel(all)),
            (
                "rich-text-both",
                Profile::rich_text()
                    .target(Target::Keep)
                    .external_link_rel(Some("noopener"))
                    .keep_rel(all),
            ),
            (
                "hostile",
                Profile::rich_text()
                    .add_tags(["script", "style", "svg", "iframe", "math", "object"])
                    .add_attributes("*", ["onclick", "onerror", "srcdoc", "rel"])
                    .add_attributes("a", ["onfocus", "rel", "target"])
                    .url_schemes(["http", "https", "javascript", "vbscript"])
                    .external_link_rel(Some("noopener"))
                    .keep_rel(all),
            ),
        ]
    }

    #[test]
    fn rel_never_smuggles_attributes_or_markup() {
        let vectors = [
            "<a href=\"https://a.test\" rel=\"noopener\" onclick=\"alert(1)\">x</a>",
            "<a rel=\"noopener\" onclick=\"alert(1)\" href=\"https://a.test\">x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\" onfocus=alert(1) autofocus>x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\" onmouseover=alert(1)>x</a>",
            "<a href=\"https://a.test\" rel=\"noopener&quot; onclick=&quot;alert(1)\">x</a>",
            "<a href=\"https://a.test\" rel='noopener\" onclick=\"alert(1)'>x</a>",
            "<a href=\"https://a.test\" rel=\"noopener><script>alert(1)</script>\">x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\"><script>alert(1)</script></a>",
            "<a href=\"javascript:alert(1)\" rel=\"noopener\">x</a>",
            "<a rel=\"noopener\" href=\"JaVaScRiPt:alert(1)\">x</a>",
            "<a rel=\"noopener\" href=\" jav&#x09;ascript:alert(1)\">x</a>",
            "<a href=\"vbscript:msgbox(1)\" rel=\"ugc\">x</a>",
            "<a href=\"data:text/html,<script>alert(1)</script>\" rel=\"ugc\">x</a>",
            "<a href=\"//ozkanozcan.com/\" rel=\"noopener\" onclick=alert(1)>x</a>",
            "<a href=\"https://ozkanozcan.com/\" rel=\"nofollow\" srcdoc=\"<script>alert(1)</script>\">x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\" style=\"x:expression(alert(1))\">x</a>",
            "<a href=\"https://a.test\" REL=\"NOFOLLOW\" ONCLICK=\"alert(1)\">x</a>",
            "<a href=\"https://a.test\" rel=nofollow onclick=alert(1)>x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\" rel=\"opener\" onclick=alert(1)>x</a>",
            "<a href=\"https://a.test\" rel=\"nofollow\"/onclick=alert(1)>x</a>",
            "<a href=\"https://a.test\" rel=\"\u{0}nofollow\" onclick=alert(1)>x</a>",
            "<a href=\"https://a.test\" rel=\"\u{0}laravel-purifier-rel-slot\" onclick=alert(1)>x</a>",
            "<a href=\"https://a.test\" data-laravel-purifier-end=\"\" rel=\"ugc\" onclick=alert(1)>x</a>",
            "<svg><a href=\"https://a.test\" rel=\"noopener\" onclick=alert(1)><text>x</text></a></svg>",
            "<math><a href=\"https://a.test\" rel=\"noopener\" onclick=alert(1)>x</a></math>",
            "<iframe src=\"https://a.test\" rel=\"noopener\" onload=alert(1)></iframe>",
            "<area href=\"https://a.test\" rel=\"noopener\" onclick=alert(1)>",
            "<form action=\"https://a.test\" rel=\"noopener\" onsubmit=alert(1)></form>",
            "<link rel=\"noopener\" href=\"javascript:alert(1)\">",
            "<img src=x rel=\"noopener\" onerror=alert(1)>",
        ];

        for (name, profile) in profiles() {
            for vector in vectors {
                let output = profile.clean(vector);
                let lowered = output.to_ascii_lowercase();

                assert!(!lowered.contains("<script"), "{name}: {vector} -> {output}");
                assert!(
                    !lowered.contains("<svg") && !lowered.contains("<iframe") && !lowered.contains("<math"),
                    "{name}: {vector} -> {output}"
                );
                assert!(
                    !lowered.contains("<area") && !lowered.contains("<form") && !lowered.contains("<link"),
                    "{name}: {vector} -> {output}"
                );
                assert!(
                    !lowered.contains("javascript:") && !lowered.contains("vbscript:"),
                    "{name}: {vector} -> {output}"
                );
                assert!(
                    !lowered.contains("onclick=") && !lowered.contains("onfocus=") && !lowered.contains("onerror="),
                    "{name}: {vector} -> {output}"
                );
                assert!(
                    !lowered.contains("onmouseover=")
                        && !lowered.contains("srcdoc=")
                        && !lowered.contains("expression("),
                    "{name}: {vector} -> {output}"
                );
                assert!(
                    !output.contains('\u{0}') && !lowered.contains("laravel-purifier"),
                    "{name}: {vector} -> {output}"
                );
                assert!(!lowered.contains("data-"), "{name}: {vector} -> {output}");
                // Every `rel` is on an `<a>` and holds only tokens without markup characters.
                for rel in lowered.split("rel=\"").skip(1) {
                    let value = &rel[..rel.find('"').unwrap()];

                    assert!(
                        value.split(' ').all(|token| !token.is_empty()
                            && token.chars().all(|c| c.is_ascii_alphanumeric()
                                || c == '-'
                                || c == ':'
                                || c == '('
                                || c == ')'
                                || c == '.')),
                        "{name}: {vector} -> {output}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_listed_tokens_are_the_only_ones_that_come_through() {
        let profile = Profile::standard().link_rel(None).keep_rel(["nofollow"]);

        for rel in [
            "opener",
            "external",
            "me",
            "author",
            "stylesheet",
            "noopener",
            "noreferrer",
            "ugc",
            "icon",
            "dns-prefetch",
            "javascript:alert(1)",
            "onclick=alert(1)",
        ] {
            assert_eq!(
                profile.clean(&format!("<a href=\"https://a.test\" rel=\"{rel} nofollow\">x</a>")),
                "<a href=\"https://a.test\" rel=\"nofollow\">x</a>",
                "{rel}"
            );
        }
    }

    #[test]
    fn rel_stays_off_every_other_element() {
        let profile = site().keep_rel(["noopener", "nofollow"]);

        assert_eq!(
            profile.clean("<p rel=\"nofollow\">a</p><img src=\"https://a.test/i.png\" rel=\"nofollow\"><span rel=\"noopener\">b</span>"),
            "<p>a</p><img src=\"https://a.test/i.png\"><span>b</span>"
        );
        // Not even when the profile lists `rel` for them.
        assert_eq!(
            profile
                .add_attributes("*", ["rel"])
                .add_attributes("p", ["rel"])
                .clean("<p rel=\"nofollow\">a</p>"),
            "<p>a</p>"
        );
    }

    #[test]
    fn target_blank_without_href_or_with_a_bad_scheme_is_safe_too() {
        let profile = Profile::rich_text()
            .external_link_rel(Some("noopener"))
            .keep_rel(["nofollow"]);

        assert_eq!(
            profile.clean("<a href=\"javascript:alert(1)\" target=\"_blank\">x</a><a target=\"_blank\">y</a>"),
            "<a target=\"_blank\" rel=\"noopener\">x</a><a target=\"_blank\" rel=\"noopener\">y</a>"
        );
    }

    #[test]
    fn the_default_output_does_not_change() {
        // The new settings are off in every preset.
        let html = "<a href=\"https://a.test\" rel=\"nofollow\">x</a><a href=\"/b\">y</a>";

        for profile in [Profile::standard(), Profile::comment(), Profile::rich_text()] {
            assert!(!profile.clean(html).contains("ugc"));
        }
        assert_eq!(
            Profile::standard().clean(html),
            "<a href=\"https://a.test\" rel=\"noopener noreferrer\">x</a><a href=\"/b\" rel=\"noopener noreferrer\">y</a>"
        );
        assert_eq!(
            Purifier::new().clean(html),
            "<a href=\"https://a.test\" rel=\"noopener noreferrer\">x</a><a href=\"/b\" rel=\"noopener noreferrer\">y</a>"
        );
    }
}

#[test]
fn many_links_clean_quickly_and_in_order() {
    let profile = site().keep_rel(["ugc"]);
    let html: String = (0..2_000)
        .map(|i| {
            if i % 2 == 0 {
                format!("<a href=\"https://e{i}.test\" rel=\"ugc\">e</a>")
            } else {
                format!("<a href=\"/i{i}\" rel=\"ugc\">i</a>")
            }
        })
        .collect();
    let rels = rels(&profile.clean(&html));

    assert_eq!(rels.len(), 2_000);
    for (i, rel) in rels.iter().enumerate() {
        let expected = if i % 2 == 0 { "noopener ugc" } else { "ugc" };

        assert_eq!(rel.as_deref(), Some(expected), "link {i}");
    }
}
