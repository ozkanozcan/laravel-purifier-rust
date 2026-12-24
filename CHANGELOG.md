# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.6] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.5] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.4] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.3] - 2026-12-07

### Added

- `Profile::external_link_rel` and `Profile::internal_hosts`: a `rel` value for external links only. Relative
  links, `mailto:` and `tel:` links and absolute links to a listed host (compared without case, port or trailing
  dot; `//host/x`, backslash and whitespace tricks are resolved by the URL parser) are internal and get none.
  Setting it replaces `link_rel` (including its default), `nofollow` still applies to every link, and a link with
  `target="_blank"` always gets `noopener`.
- `Profile::keep_rel`: keep the tokens of an author's `rel` that are on an allow-list (`noopener`, `noreferrer`,
  `nofollow`, `ugc`, `sponsored` ...), written after the profile's own value; everything else is dropped, and
  no empty `rel` is written. Off by default, so author `rel` is still removed.
- Both settings work on profiles defined through `PurifierConfig` and in the `purify` view filter; no new
  environment variables.

### Changed

- Nothing changes for existing profiles: the new settings are off in every preset and default output is identical.

## [0.1.2] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.1] - 2026-12-02

### Changed

- README states that this is a community package, not an official Laravel package, and links to the full list of OzSuite packages.

## [0.1.0] - 2026-12-02

First release, a Rust counterpart of the PHP packages `mews/purifier` and `stevebauman/purify`.

### Added

- `Profile`: allowed tags, attributes (per tag or on every tag), classes, URL schemes, inline `style`
  properties, `rel` / `nofollow`, `target` handling, relative URL policy, comment handling, `id` prefix,
  strip or escape mode and a maximum length.
- Presets `default`, `strict`, `comment`, `rich-text` (WYSIWYG output) and `text` (plain text).
- `Purifier`: named profiles with `clean(html)` and `clean_with(html, profile)`, plus the free functions
  `clean` and `clean_with` for the built-in profiles and in-place helpers for request input.
- Built on `ammonia` (html5ever). Scripts, styles, frames, objects, SVG, MathML, `on*` attributes, `srcdoc` and the
  `javascript:` / `vbscript:` schemes can never be allowed; `data:` URLs need an explicit opt-in.
- `laravel` feature (default): `PurifierConfig` section (`PURIFIER_PROFILE`, `PURIFIER_MODE`, `PURIFIER_NOFOLLOW`,
  `PURIFIER_MAX_LENGTH`, profiles defined in code), `PurifierServiceProvider` (singleton in the container).
- `minijinja` feature (default): the `purify` view filter, `{{ body|purify("comment") }}`.
