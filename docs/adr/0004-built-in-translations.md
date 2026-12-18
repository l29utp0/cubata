# Translations live in cubata

Generated-text translations — post dates, post navigation, the truncated archive link, and language metadata — are built into `src/locale.rs`. English remains the default. Spanish (`es`) and Portuguese (`pt`) are built in and selected with `--lang=<tag>`; unknown tags warn and build English. There are no translation files and `lang/` is not a reserved folder. This supersedes [ADR 0001](0001-english-default-site-supplied-translations.md) and [ADR 0003](0003-all-other-locales-are-site-supplied.md).

## Considered Options

- **Site-supplied `lang/<tag>.json` translation files** — rejected: there are few generated strings, so keeping the translations in the Rust source removes a file format, a loading path, and partial-file fallback rules.
- **English and Spanish only, with other locales supplied by the site** — rejected: Portuguese belongs beside them in the built-in catalog.
