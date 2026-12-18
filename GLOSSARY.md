# cubata

A static site generator for Neocities: it turns a **cubata** into a complete static site and can upload it.

## Language

**Cubata**:
A source directory that the builder reads to produce a complete static site.
_Avoid_: site source, project

**Generated text**:
Words and dates the builder adds to a page or feed rather than taking them from the cubata's source content: post dates, post navigation, the truncated archive link, and language metadata.
_Avoid_: template strings, UI text, chrome

**Locale**:
The set of translations for **generated text** in one language. English is the default **locale**; English and Spanish are built in. A site owner can supply other locales, or override built-in Spanish values, with a **translation file**.
_Avoid_: translation pack, language pack, i18n strings

**Language tag**:
The identifier that selects a **locale** when passed as `--lang=<tag>`. It is matched exactly against built-in locale names and the **translation file** name, and is also used as the page language and the default feed language.
_Avoid_: locale code, language code

**Translation file**:
The optional site-owned file at `lang/<tag>.json` holding translations for a **locale**, or overrides for built-in Spanish. It is not a page and never becomes part of the built site.
_Avoid_: dictionary, messages file, lang file
