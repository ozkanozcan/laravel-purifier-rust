//! XSS vectors must not survive any profile, and neither must their dangerous parts.

use laravel_purifier::{Mode, Profile, Purifier};

const VECTORS: &[&str] = &[
    "<script>alert(1)</script>",
    "<SCRIPT SRC=//evil.test/x.js></SCRIPT>",
    "<scr<script>ipt>alert(1)</scr</script>ipt>",
    "<img src=x onerror=alert(1)>",
    "<img src=\"x\" onerror=\"alert(1)\">",
    "<img/src=x/onerror=alert(1)>",
    "<body onload=alert(1)>",
    "<div onmouseover=\"alert(1)\">hover</div>",
    "<a href=\"javascript:alert(1)\">x</a>",
    "<a href=\"JaVaScRiPt:alert(1)\">x</a>",
    "<a href=\"&#106;avascript:alert(1)\">x</a>",
    "<a href=\"jav&#x09;ascript:alert(1)\">x</a>",
    "<a href=\" javascript:alert(1)\">x</a>",
    "<a href=\"vbscript:msgbox(1)\">x</a>",
    "<a href=\"data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==\">x</a>",
    "<img src=\"data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=\">",
    "<svg onload=alert(1)>",
    "<svg><script>alert(1)</script></svg>",
    "<svg><a xlink:href=\"javascript:alert(1)\"><text>x</text></a></svg>",
    "<svg><animate onbegin=alert(1) attributeName=x dur=1s>",
    "<svg><foreignObject><iframe src=\"javascript:alert(1)\"></iframe></foreignObject></svg>",
    "<math><mi xlink:href=\"data:x,<script>alert(1)</script>\">x</mi></math>",
    "<math><style><img src=x onerror=alert(1)></style></math>",
    "<iframe src=\"javascript:alert(1)\"></iframe>",
    "<iframe srcdoc=\"<script>alert(1)</script>\"></iframe>",
    "<object data=\"javascript:alert(1)\"></object>",
    "<embed src=\"javascript:alert(1)\">",
    "<style>body{background:url(javascript:alert(1))}</style>",
    "<p style=\"background:url(javascript:alert(1))\">x</p>",
    "<p style=\"width:expression(alert(1))\">x</p>",
    "<p style=\"color:red;behavior:url(x.htc)\">x</p>",
    "<p style=\"-moz-binding:url(x)\">x</p>",
    "<link rel=stylesheet href=\"javascript:alert(1)\">",
    "<meta http-equiv=\"refresh\" content=\"0;url=javascript:alert(1)\">",
    "<base href=\"javascript:alert(1)//\">",
    "<form action=\"javascript:alert(1)\"><button>x</button></form>",
    "<input autofocus onfocus=alert(1)>",
    "<details open ontoggle=alert(1)>",
    "<video><source onerror=alert(1)>",
    "<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\">",
    "<template><script>alert(1)</script></template>",
    "<xmp><script>alert(1)</script></xmp>",
    "<textarea><script>alert(1)</script></textarea>",
    "<title><script>alert(1)</script></title>",
    "<p title=\"\"><script>alert(1)</script>\">x</p>",
    "<a href=\"x\" title=\"x\" onclick=alert(1) \"\">x</a>",
    "<<script>script>alert(1)<</script>/script>",
    "<b><script>alert(1)</script></b>",
    "<table><td><script>alert(1)</script></td></table>",
    "<select><template><script>alert(1)</script></template></select>",
    "<a href=\"//evil.test\" target=\"_blank\">x</a>",
    "<!--[if gte IE 4]><script>alert(1)</script><![endif]-->",
    "<!-- --><script>alert(1)</script><!-- -->",
    "<a href=\"x:y\" onfocus=alert(1) autofocus>x</a>",
    "<div style=\"position:fixed;width:100%;height:100%\" onclick=alert(1)>",
    "<button formaction=\"javascript:alert(1)\">x</button>",
    "<img src=\"x\" srcset=\"javascript:alert(1)\">",
    "<p><svg><p><style><a title=\"</style><img src=x onerror=alert(1)>\">",
    "<form><math><mtext></form><form><mglyph><style></math><img src onerror=alert(1)>",
];

const FORBIDDEN: &[&str] = &[
    "<script",
    "javascript:",
    "vbscript:",
    "data:",
    "<svg",
    "<math",
    "<iframe",
    "<object",
    "<embed",
    "<style",
    "<link",
    "<meta",
    "<base",
    "<form",
    "<input",
    "<button",
    "<template",
    "<xmp",
    "srcdoc",
    "expression",
    "behavior",
    "-moz-binding",
    "<img src=x",
    "<img src onerror",
    "autofocus",
    "formaction",
    "srcset",
];

const REL_TOKENS: [&str; 7] = [
    "noopener",
    "noreferrer",
    "nofollow",
    "ugc",
    "sponsored",
    "onclick",
    "javascript:alert(1)",
];

fn profiles() -> Vec<(&'static str, Profile)> {
    vec![
        ("standard", Profile::standard()),
        ("strict", Profile::strict()),
        ("comment", Profile::comment()),
        ("rich-text", Profile::rich_text()),
        ("text", Profile::text()),
        ("standard+escape", Profile::standard().mode(Mode::Escape)),
        ("rich-text+escape", Profile::rich_text().mode(Mode::Escape)),
        // Everything allowed that the profile model lets a developer allow, including attributes
        // that would be dangerous on their own.
        (
            "hostile-config",
            Profile::rich_text()
                .add_tags(["script", "style", "svg", "iframe", "math", "object"])
                .add_attributes("*", ["onclick", "onerror", "onload", "srcdoc", "formaction", "rel"])
                .add_attributes("a", ["onfocus", "rel", "target"])
                .url_schemes(["http", "https", "javascript", "vbscript"]),
        ),
        // The per-link `rel` options, alone and in the hostile configuration.
        (
            "external-rel",
            Profile::standard()
                .external_link_rel(Some("noopener"))
                .internal_hosts(["a.test", "evil.test"]),
        ),
        ("keep-rel", Profile::standard().link_rel(None).keep_rel(REL_TOKENS)),
        (
            "rich-text+rel-options",
            Profile::rich_text()
                .mode(Mode::Escape)
                .external_link_rel(Some("noopener"))
                .internal_hosts(["a.test"])
                .keep_rel(REL_TOKENS),
        ),
        (
            "hostile-config+rel-options",
            Profile::rich_text()
                .add_tags(["script", "style", "svg", "iframe", "math", "object"])
                .add_attributes("*", ["onclick", "onerror", "onload", "srcdoc", "formaction", "rel"])
                .add_attributes("a", ["onfocus", "rel", "target"])
                .url_schemes(["http", "https", "javascript", "vbscript"])
                .external_link_rel(Some("noopener"))
                .keep_rel(REL_TOKENS),
        ),
    ]
}

/// Event handler attribute names, which are only dangerous as attributes, not inside a value.
const HANDLERS: &[&str] = &[
    "onerror=",
    "onload=",
    "onclick=",
    "onmouseover=",
    "onfocus=",
    "onbegin=",
    "ontoggle=",
];

/// The markup with the content of quoted attribute values removed.
fn without_values(markup: &str) -> String {
    let mut output = String::new();
    let mut quote = None;

    for character in markup.chars() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), close) if open == close => quote = None,
            (None, _) => output.push(character),
            _ => {}
        }
    }

    output
}

/// Only what the browser would parse as a tag: the text between a literal `<` and `>`. Escaped
/// markup (`&lt;iframe&gt;`) is inert text and may mention anything.
fn live_tags(markup: &str) -> String {
    let mut live = String::new();
    let mut inside = false;

    for character in markup.chars() {
        match character {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                live.push(' ');
            }
            _ if inside => live.push(character),
            _ => {}
        }
    }

    live
}

fn assert_clean(name: &str, vector: &str, output: &str) {
    let lowered = output.to_ascii_lowercase();
    let live = live_tags(&lowered);
    let attributes = without_values(&live);

    for handler in HANDLERS {
        assert!(
            !attributes.contains(handler),
            "profile `{name}` kept `{handler}`\ninput:  {vector}\noutput: {output}"
        );
    }

    for needle in FORBIDDEN {
        let haystack = if needle.starts_with('<') { &lowered } else { &live };

        assert!(
            !haystack.contains(needle),
            "profile `{name}` kept `{needle}`\ninput:  {vector}\noutput: {output}"
        );
    }
}

#[test]
fn no_profile_lets_a_vector_through() {
    for (name, profile) in profiles() {
        for vector in VECTORS {
            let output = profile.clean(vector);

            assert_clean(name, vector, &output);
        }
    }
}

#[test]
fn cleaning_is_idempotent() {
    for (name, profile) in profiles() {
        for vector in VECTORS {
            let once = profile.clean(vector);
            let twice = profile.clean(&once);

            assert_eq!(once, twice, "profile `{name}` is not idempotent for {vector}");
        }
    }
}

#[test]
fn script_content_is_removed_not_shown() {
    let profile = Profile::standard();

    assert_eq!(profile.clean("a<script>steal()</script>b"), "ab");
    assert_eq!(profile.clean("a<style>p{color:red}</style>b"), "ab");
    assert_eq!(profile.clean("a<svg><title>t</title></svg>b"), "ab");
    assert_eq!(profile.clean("a<iframe>fallback</iframe>b"), "ab");
}

#[test]
fn event_handlers_are_removed_but_the_element_stays() {
    let profile = Profile::standard();

    assert_eq!(profile.clean("<p onclick=\"x()\">hi</p>"), "<p>hi</p>");
    assert_eq!(
        profile.clean("<img src=\"https://a.test/i.png\" onerror=\"x()\" alt=\"a\">"),
        "<img src=\"https://a.test/i.png\" alt=\"a\">"
    );
}

#[test]
fn dangerous_url_schemes_are_removed_from_links_and_images() {
    let profile = Profile::standard();

    assert_eq!(
        profile.clean("<a href=\"javascript:alert(1)\">x</a>"),
        "<a rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(
        profile.clean("<a href=\" JaVa\tScRiPt:alert(1)\">x</a>"),
        "<a rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(
        profile.clean("<a href=\"data:text/html,x\">x</a>"),
        "<a rel=\"noopener noreferrer\">x</a>"
    );
    assert_eq!(profile.clean("<img src=\"data:image/png;base64,AAAA\">"), "<img>");
}

#[test]
fn javascript_stays_blocked_even_when_a_profile_lists_it() {
    let profile = Profile::standard().url_schemes(["http", "javascript", "vbscript"]);

    assert_eq!(
        profile.clean("<a href=\"javascript:x()\">a</a>"),
        "<a rel=\"noopener noreferrer\">a</a>"
    );
    assert_eq!(
        profile.clean("<a href=\"vbscript:x\">a</a>"),
        "<a rel=\"noopener noreferrer\">a</a>"
    );
    assert_eq!(
        profile.clean("<a href=\"http://a.test\">a</a>"),
        "<a href=\"http://a.test\" rel=\"noopener noreferrer\">a</a>"
    );
}

#[test]
fn data_urls_need_an_explicit_opt_in() {
    let profile = Profile::standard().url_schemes(["http", "data"]);

    assert_eq!(
        profile.clean("<img src=\"data:image/png;base64,AAAA\">"),
        "<img src=\"data:image/png;base64,AAAA\">"
    );
}

#[test]
fn blocked_tags_stay_blocked_even_when_a_profile_allows_them() {
    let profile = Profile::rich_text().add_tags(["script", "iframe", "svg", "style", "object"]);

    assert_eq!(
        profile.clean("<p>a</p><script>x()</script><iframe src=\"https://a.test\"></iframe><svg></svg>"),
        "<p>a</p>"
    );
}

#[test]
fn event_attributes_stay_blocked_even_when_a_profile_allows_them() {
    let profile = Profile::standard()
        .add_attributes("*", ["onclick", "srcdoc"])
        .add_attributes("p", ["onmouseover"]);

    assert_eq!(
        profile.clean("<p onclick=x() onmouseover=y() srcdoc=z>hi</p>"),
        "<p>hi</p>"
    );
}

#[test]
fn style_attributes_are_filtered_by_property_and_value() {
    let profile = Profile::rich_text();

    assert_eq!(
        profile.clean("<p style=\"color: red; position: fixed\">x</p>"),
        "<p style=\"color:red\">x</p>"
    );
    assert_eq!(
        profile.clean("<p style=\"width:expression(alert(1))\">x</p>"),
        "<p>x</p>"
    );
    assert_eq!(
        profile.clean("<p style=\"color:red;background-color:url(javascript:x)\">x</p>"),
        "<p>x</p>"
    );
    assert_eq!(profile.clean("<p style=\"color:\\72 ed\">x</p>"), "<p>x</p>");
    // A profile without style properties never keeps the attribute.
    assert_eq!(
        Profile::standard()
            .add_attributes("p", ["style"])
            .clean("<p style=\"color:red\">x</p>"),
        "<p>x</p>"
    );
}

#[test]
fn malformed_nesting_is_repaired_without_losing_safety() {
    let profile = Profile::standard();

    assert_eq!(profile.clean("<b><i>text</b></i>"), "<b><i>text</i></b>");
    assert_eq!(profile.clean("<p>one<p>two"), "<p>one</p><p>two</p>");
    assert_eq!(profile.clean("<b>unclosed"), "<b>unclosed</b>");
    assert_eq!(profile.clean("<div><span>x</div></span>"), "<div><span>x</span></div>");
    assert_eq!(profile.clean("text <<<>>> more"), "text &lt;&lt;&lt;&gt;&gt;&gt; more");
    assert_eq!(
        profile.clean("<a href=\"https://a.test\"<b>x</b>"),
        "<a href=\"https://a.test\" rel=\"noopener noreferrer\">x</a>"
    );
}

#[test]
fn comments_are_removed() {
    let profile = Profile::standard();

    assert_eq!(profile.clean("a<!-- <script>x()</script> -->b"), "ab");
    assert_eq!(profile.clean("a<!--[if IE]><b>x</b><![endif]-->b"), "ab");
}

#[test]
fn escape_mode_shows_disallowed_markup_as_text() {
    let profile = Profile::standard().mode(Mode::Escape);

    assert_eq!(
        profile.clean("<blink>hi</blink> <b>ok</b>"),
        "&lt;blink&gt;hi&lt;/blink&gt; <b>ok</b>"
    );
    assert_eq!(
        profile.clean("<script>alert(1)</script>"),
        "&lt;script&gt;alert(1)&lt;/script&gt;"
    );
    assert_eq!(
        profile.clean("<a title=\"a <i> b\">x</a><u>"),
        "<a title=\"a &lt;i&gt; b\" rel=\"noopener noreferrer\">x</a><u></u>"
    );
    assert_eq!(profile.clean("1 < 2 and 3 > 2"), "1 &lt; 2 and 3 &gt; 2");
}

#[test]
fn strip_mode_is_the_default_and_keeps_the_text() {
    let profile = Profile::standard();

    assert_eq!(profile.clean("<blink>hi</blink> <b>ok</b>"), "hi <b>ok</b>");
}

#[test]
fn unknown_profiles_are_an_error_not_a_bypass() {
    let purifier = Purifier::new();

    assert!(purifier.clean_with("<script>x()</script>", "nope").is_err());
    assert!(purifier.default_profile("nope").is_err());
}

#[test]
fn huge_and_deeply_nested_input_does_not_overflow() {
    let deep = "<div>".repeat(2_000) + "x" + &"</div>".repeat(2_000);
    let output = Profile::standard().clean(&deep);

    assert!(output.contains('x'));

    let wide = "<b>x</b>".repeat(10_000);

    assert!(Profile::standard().clean(&wide).len() >= wide.len());
}
