# AGENTS.md

Guidance for agents (and humans) working in this repository.

## What this is

`cubata` is a static site generator for Neocities. It reads a source cubata
directory, renders Markdown/HTML into a complete static site, and can optionally
upload the result to Neocities.

Existing behaviour is deliberate: method names, output naming and stdout wording
are part of the contract. Change them only for an explicit bug fix, and prefer
matching the surrounding style over rewriting a module.

## Commands

```sh
cargo build            # compile
cargo clippy           # lint
cargo test             # run tests
cargo run -- /path/to/cubata                  # build only
cargo run -- /path/to/cubata --upload         # build + upload everything
cargo run -- /path/to/cubata --upload --recent=2 
cargo run -- --upload-config                  # store Neocities API key
```

CLI flags: `--upload`, `--recent[=N]` (default `2`), `--comments`, `--no-index`,
`--no-archive`, `--no-about`, `--no-rss`.

Tests are in-module `#[cfg(test)]` unit tests plus end-to-end build tests in
`src/build.rs`; run them with `cargo test`. GitHub Actions runs Clippy, tests, and release builds on Linux, macOS, and Windows. For changes that
affect generated markup, also build a sample cubata directory and inspect the
`*-built` output.

## Module map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | CLI parsing, Tokio runtime, `build_once` |
| `src/build.rs` | Orchestration: walk the cubata, assemble pages, write output |
| `src/html.rs` | HTML manipulation (`lol_html` streaming + `scraper` queries) |
| `src/markdown.rs` | Markdown → HTML via `comrak` (+ relative-link rewrite) |
| `src/dates.rs` | Localized page dates and RFC 822 feed dates |
| `src/locale.rs` | Built-in English and Spanish generated text; loads and validates site translation files |
| `src/paths.rs` | Filename constants, naming helpers, relative-path rewriting |
| `src/rss.rs` | RSS `<item>` generation |
| `src/neocities.rs` | Neocities client, upload glue, API-key config |

## Cubata input format

A source cubata **must** contain:

- `index.*` — mandatory landing page
- `header.*` and `footer.*` — mandatory header and footer files
- `style/style.css` — mandatory stylesheet

Optional: `images/` (including `favicon.ico` or `favicon.png`), `posts/`,
`lang/` (translations; see Translation files), and `comments.js` at the source root.

Rules:

- Supported extensions, for pages, headers, and footers: `.htm`, `.html`,
  `.htmls`, `.md`, `.txt`.
- Files starting with `.` are hidden and skipped.
- Posts live in `posts/` and follow `dd-MM-yyyy-<name>` (zero-padded,
  `dd-MM-yyyy` prefix = first 10 chars, then `-` or `_`, then the name).
  Posts with an invalid date or missing separator are skipped with a warning.
  Subdirectories are allowed and their output is flattened into `posts/`.
- `images/` and `style/` are copied **flat** (not recursively) into the build.
- `comments.js` is not a page; page processing skips it. With `--comments`, it is
  copied to the build root; without the flag it is ignored. With the flag, a
  missing file warns but does not abort the build.
- `lang/` is reserved for translations and is skipped by page traversal; it is
  never copied into the build or uploaded.
- Skip source and upload symlinks; reject links in asset roots, the required stylesheet,
  and generated destinations. Choose favicons only from regular source files.
- Output is written to a sibling directory named after the source directory,
  with a `-built` suffix.

## Output and path rules

- Root-level pages → `<stem>.html` at the build root.
- Nested pages (e.g. in `posts/`) → `posts/<stem>.html`. Duplicate output
  filenames (compared case-insensitively) are skipped with a warning instead
  of silently overwriting.
- `paths::extract_post_filename` truncates the filename at the first `_`.
- Relative URLs differ by depth: `paths::replace_relative_paths` converts
  `"../` ↔ `"./` for root vs nested pages.
- `--comments` copies `comments.js` from the source root to the build root and
  appends `<script src="../comments.js"></script>` as the last element in
  `<body>` on post pages only. Root pages do not get the tag. The copied file is
  included in `--recent`; without the flag it is not copied or added to the
  recent upload set.
- Markdown links `(./x)` / `(../x)` become `(/x.html)` via
  `markdown::rewrite_relative_links`.

## Custom header/footer tags

These are scanned out of `header`/`footer` and stripped from the emitted markup:

- `<rss-title>`, `<rss-description>`, `<rss-link>`, `<rss-language>`,
  `<rss-ttl>` — feed metadata; a feed is only produced when title,
  description and link are all present.

- `<style>` — a bare filename in the text names a custom stylesheet
  (`style/<name>.css`), replacing the page's stylesheet `<link>`. Other
  `<style>` blocks are left untouched.

Page-level tags handled by `html::finalize_page`:

- `<rss>` — removed from every page when the feed was not generated.
- `<archive count="N" more="...">` — replaced by a `#postlistdiv` list;
  grouped by year when the page's filename base is `archive`.

## Translation files

- Generated text — page dates, post navigation, the “more posts” link,
  `<html lang>`, and the feed language — defaults to English via
  `Locale::english()`. Spanish is built in via `Locale::spanish()` for the
  exact tag `es`.
- `--lang=<tag>` loads `lang/<tag>.json`. Tags are ASCII letters, digits, and
  hyphens, matched exactly. `en` is built in and ignores `lang/en.json`. `es`
  uses built-in Spanish; a valid `lang/es.json` overlays the values it supplies.
  Other tags start from English, including variants such as `es-MX`.
  `<rss-language>` still overrides the feed channel language.
- JSON keys are PascalCase and optional: `Previous`, `Home`, `Next`,
  `MorePosts`, `Months` (at most 12 entries). Missing labels and
  missing/`null` month entries warn and use the built-in values for that tag
  (Spanish for `es`, English otherwise) while keeping the tag.
- A missing `lang/es.json` silently uses built-in Spanish. Missing files for
  other tags without a built-in locale warn and build English (`lang="en"`).
- Unknown keys, wrong shapes, malformed JSON, unreadable files, more than 12
  months, and invalid tags warn. A rejected Spanish file falls back to built-in
  Spanish; all other rejected files and invalid tags build English with
  `lang="en"`.
- `lang/` is reserved: skip it in page traversal and never copy or upload it.
- Translation values are plain text and are HTML-escaped when inserted.

## Conventions

- Top-level flows return `anyhow::Result`; per-file failures are printed and
  the build continues.
- stdout messages are user-facing UX. Keep the `SUCCESS:` / `WARNING:` /
  `ERROR:` phrasing stable — scripts and users rely on it.
- Config structs use PascalCase JSON keys via `#[serde(rename = "...")]`.
  Existing config files on disk must keep loading, so never rename these keys
  without an `alias`.
- Compile regexes once with `OnceLock`.
- RSS strips only headings marked `data-cubata-generated`, preserving author headings.
- `comrak`'s `render.unsafe_` must stay `true` — raw HTML (e.g. custom tags)
  must pass through.
- If `lol_html` rewriting fails, the original HTML is returned unchanged.
- Comments like `/// BuildPageHtml` above a function mark behaviour that is
  relied upon; treat them as spec, not decoration.

## Gotchas

- `comrak` option field names shift between releases — check the installed
  version when editing `src/markdown.rs`.
- The favicon `<link>` is only emitted when `images/favicon.ico` or
  `images/favicon.png` exists, and points at the file that is there.
- Page dates use the selected locale's month names (English by default); RSS
  dates use English RFC 822 names and a `+0000` suffix.
- `reqwest` uses `rustls-tls` (no OpenSSL); keep `default-features = false`.
- Markdown is rendered with raw HTML enabled, so `<archive>` and the custom
  tags survive the Markdown pass and are only handled later, in `html.rs`.


## Golden-site regression tests

- Run `cargo test --test golden`; the existing `cargo test` CI step discovers it.
- Inputs live in `tests/fixtures/`, with complete, minimal, and edge-case sites.
  Expected output lives in `tests/snapshots/`. Compare the complete output file
  set, including copied binary assets and the absence of skipped inputs.
- Fixtures cover missing optional files, leap days, invalid dates/separators,
  empty posts, normalized/case-insensitive filename collisions, hidden inputs,
  flat asset copying, nested posts, heading suppression, and HTML/XML escaping.
- Validate RSS as well-formed XML **before** normalization. Never repair malformed
  XML or CDATA in the comparison; invalid feeds must fail even if canonicalization
  could otherwise make them match an approved snapshot.
- Normalize only line endings, HTML attribute order, and dynamic RSS build time.
  Preserve text, links, element order, post dates, and preformatted indentation.
  Reassemble adjacent CDATA sections before normalizing the HTML they contain,
  then escape CDATA terminators again for the snapshot representation.
- Inspect `.snap.new` diffs with `cargo insta review` before accepting intentional
  changes. Do not blindly regenerate snapshots to make a failing test pass.
- Keep fixture and snapshot files free of local paths, identities, credentials,
  timestamps, and unrelated application changes. `*.snap.new` is ignored.

## Dependency maintenance

- `cargo deny` currently uses default advisory, duplicate-version, and source
  checks. License approval requires a project license and an explicit policy.
- Keep comrak 0.29 heading markup and reqwest 0.12 TLS configuration stable when
  updating dependencies. Their newer major versions need separate behavior review.
  The CLI/syntax-highlighter and HTML-parser default features are intentionally off.
