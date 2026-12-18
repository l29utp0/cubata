# Every non-English locale is supplied by the site

_Superseded by [ADR 0004](0004-built-in-translations.md): translations are built in rather than site-supplied._

English (`en`) is the only built-in locale and remains the default. Every other language, including Spanish (`es`), needs its own `lang/<tag>.json`; a missing or incomplete file falls back to English. This supersedes [ADR 0002](0002-built-in-spanish.md) and restores the decision in [ADR 0001](0001-english-default-site-supplied-translations.md) that cubata ships no translation catalog.

## Considered Options

- **Spanish as the only additional built-in locale** — rejected: all non-English locales should follow one predictable file-based path, and a site can supply Spanish without a cubata release.
- **Built-in translations for every language** — rejected: every language would need review, and a shared translation could not match each site's voice.
