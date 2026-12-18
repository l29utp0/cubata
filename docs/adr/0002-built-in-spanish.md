# Spanish is a built-in locale

_Superseded by [ADR 0003](0003-all-other-locales-are-site-supplied.md): Spanish is supplied by the site._

Spanish (`es`) is built in alongside English. `--lang=es` uses built-in Spanish when `lang/es.json` is absent, and a valid `lang/es.json` overrides only the labels and month names it supplies. This supersedes the statement in [ADR 0001](0001-english-default-site-supplied-translations.md) that cubata ships no translation catalog. English remains the default, and tags other than `en` and `es` remain site-supplied.

## Considered Options

- **Spanish supplied only through `lang/es.json`** — rejected: a common locale should work without a translation file, as English does.
- **Built-in Spanish with no site override** — rejected: publishers should keep control of wording and month names through `lang/es.json`.
- **Bundled translations for every language** — not adopted: each language needs review and a site's voice; this decision covers only Spanish. Other languages remain site-supplied over the English base.
