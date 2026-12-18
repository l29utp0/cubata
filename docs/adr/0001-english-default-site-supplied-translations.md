# English by default, translations supplied by the site

_Superseded by [ADR 0004](0004-built-in-translations.md): generated-text translations are built into cubata again._

Generated text — post dates, post navigation, the truncated archive link, and language metadata — is English by default. A translation is a site-owned `lang/<tag>.json` file selected explicitly with `--lang=<tag>`; cubata ships no translation catalog. An explicit choice keeps existing builds deterministic and avoids guessing the site's language from its content, while site-owned files keep wording and month names with the publisher, who knows the site's voice.

## Considered Options

- **Bundled translations maintained in cubata** — rejected: every language would need review, and a shared translation could not match each site's voice.
- **Auto-selecting a locale from the site content** — rejected: the builder has no reliable language signal, and a guess would change generated output without the author asking for it.
