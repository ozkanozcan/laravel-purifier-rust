# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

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
