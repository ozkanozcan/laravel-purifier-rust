# laravel-purifier

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

HTML sanitizing for [Laravel Rust](https://laravel.com/rust): named profiles, allowed tags, attributes, classes and
URL schemes, safe links, request input helpers and a `purify` view filter. It is the Rust counterpart of the PHP
packages [`mews/purifier`](https://github.com/mewebstudio/Purifier) and
[`stevebauman/purify`](https://github.com/stevebauman/purify), built on the
[`ammonia`](https://crates.io/crates/ammonia) sanitizer (html5ever parser, allow-list model). The core does not
depend on the framework and also works in plain Rust.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer.

## Installation

```shell
cargo add laravel-purifier
```

Use only the sanitizer, without Laravel Rust:

```shell
cargo add laravel-purifier --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_purifier::PurifierServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(PurifierServiceProvider);
})
```

The provider registers the `purifier` config section, a `Purifier` singleton in the container and the `purify`
view filter.

## Configuration

Environment variables pick the default profile and a few switches that apply to every profile. Put them in `.env`:

| Variable | Default | Meaning |
| --- | --- | --- |
| `PURIFIER_PROFILE` | `default` | The profile `Purifier::clean` uses. |
| `PURIFIER_MODE` | unset | `strip` or `escape` for every profile. Unset keeps each profile's own mode. |
| `PURIFIER_NOFOLLOW` | `false` | Add `rel="nofollow"` to links in every profile. |
| `PURIFIER_MAX_LENGTH` | unset | Limit every profile to this many characters of markup. |

Profiles are code, not environment. Add or replace them in `src/app.rs`:

```rust
use laravel_purifier::{Profile, PurifierConfig, Target};

Application::configure().with_config(|config, _env| {
    config.section_mut::<PurifierConfig>().profiles.insert(
        "blog".to_owned(),
        Profile::rich_text()
            .add_tags(["mark"])
            .classes("code", ["language-rust", "language-php"])
            .target(Target::Blank)
            .max_length(Some(50_000)),
    );
})
```

## Profiles

| Name | For | Allows |
| --- | --- | --- |
| `default` | general content | headings, paragraphs, lists, tables, links, images, `http` `https` `mailto` `tel`. No styles or classes. |
| `strict` | short inline text | `b strong i em u br p`. No attributes, links or images. |
| `comment` | untrusted comments | basic formatting, quotes, code, lists, links with `rel="noopener noreferrer nofollow"`, no relative URLs. |
| `rich-text` | WYSIWYG editors (TinyMCE, Quill, Trix) | `default` plus figures, details, more table attributes, `class`, `lang`, `dir`, safe inline `style` properties, `target` on links. |
| `text` | plain text | nothing: every tag is removed. |

Everything is configurable on `Profile`: `tags`, `add_tags`, `remove_tags`, `attributes(tag, ..)` (`"*"` for every
tag), `classes(tag, ..)`, `url_schemes`, `style_properties`, `link_rel`, `nofollow`, `target`
(`Strip`, `Keep`, `Blank`), `relative_urls`, `mode` (`Strip` or `Escape`), `strip_comments`, `id_prefix` and
`max_length`.

What can never be allowed, whatever the profile says: `script`, `style`, `iframe`, `object`, `embed`, `svg`, `math`,
`template` and similar containers, `on*` attributes, `srcdoc`, and the `javascript:` and `vbscript:` schemes.
`data:` URLs are removed unless you add `data` to `url_schemes`; that applies to links as well as images, so only do
it for a profile that never renders links from untrusted authors.

## Usage

```rust
use laravel::prelude::*;
use laravel_purifier::Purifier;

async fn store(purifier: Inject<Purifier>, body: Valid<NewPost>) -> laravel::Result<()> {
    let html = purifier.clean_with(&body.html, "rich-text")?; // named profile
    let teaser = purifier.clean(&body.teaser);                // default profile
    // ...
    Ok(())
}
```

### Plain Rust

```rust
use laravel_purifier::{Mode, Profile, Purifier};

let cleaned = laravel_purifier::clean(r#"<p onclick="x()">Hi</p><script>x()</script>"#);
assert_eq!(cleaned, "<p>Hi</p>");

let purifier = Purifier::new().profile("note", Profile::strict().mode(Mode::Escape).max_length(Some(200)));
let note = purifier.clean_with("<blink>hi</blink>", "note")?; // "&lt;blink&gt;hi&lt;/blink&gt;"
```

`Mode::Strip` (default) removes unknown tags and keeps their text; `Mode::Escape` shows them as visible text.
`max_length` cuts the markup, closes the tags that were open and never returns more characters than the limit.

### Request input

Laravel Rust 0.1.4 has no sanitizing hook in validation: `#[transform(..)]` only supports `lowercase` and
`uppercase`. Sanitize after validation with the injected purifier:

```rust
let mut post = body.into_inner();
purifier.clean_in_place(&mut post.html);
let teaser = purifier.clean_option(post.teaser.as_deref());
```

### Models

Laravel Rust 0.1.4 models have no attribute cast or mutator hook, so there is no `Purified` cast. Clean the value
before it is stored, as above, or clean it when it is rendered with `|purify`.

### Views

With the `minijinja` feature the provider adds a `purify` filter. Its output is marked safe, so it is not escaped
again:

```jinja
{{ post.body|purify }}
{{ comment.body|purify("comment") }}
```

An unknown profile name is a render error.

## Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `laravel` | yes | Config section, service provider, container singleton. |
| `minijinja` | yes | The `purify` view filter (needs `laravel`). |

## Testing

`cargo test` covers more than fifty XSS vectors (script tags, event handlers, `javascript:` and `data:` URLs, SVG and
MathML tricks, style expressions, malformed nesting) against every preset and a hostile configuration, and checks
that cleaning is idempotent. No test touches the network.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-purifier-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE).
