# cubata

**cubata** is a small static site generator and uploader for [Neocities](https://neocities.org/). You keep
your pages in a plain source folder, run one command, and it assembles a
complete static site with site-wide header/footer, dated posts, a post archive, and an RSS feed and then uploads it to your Neocities root.

## Features

- Pages in Markdown (via `comrak`: CommonMark plus tables, footnotes, task lists, strikethrough,
  autolinks, superscript, description lists, and `$math$`) or plain HTML.
- A shared header and footer wrapped around every page, with one shared stylesheet.
- Dated posts: automatic titles, newest-first ordering, previous/next navigation, and a
  `<archive>` tag you can drop into any page.
- An RSS 2.0 feed built from your posts.
- Built-in English and Spanish generated text — dates, post navigation, “more posts”, and
  the page/feed language — selected with `--lang=<tag>`, with optional site-supplied
  translations or overrides.
- An optional `--comments` flag that copies your comments script into the build and adds it to
  post pages.
- One-command publishing to Neocities, including a `--recent` mode that uploads the two newest
  posts by default, images used by selected pages, index/archive/about/feed, and `comments.js`
  when `--comments` is used.

## Requirements

A Rust 1.88 or newer toolchain; the crate targets edition 2021. HTTP is built on `rustls`,
so no OpenSSL installation is needed.

## Build and install

```sh
cargo build --release        # binary at ./target/release/cubata
cargo install --path .       # or install `cubata` into ~/.cargo/bin
```

## Quick start

A minimal cubata looks like this:

```text
site/
├── index.md
├── archive.md
├── about.md
├── header.md
├── footer.md
├── style/
│   └── style.css
├── posts/
│   └── 03-10-2025-Hello-World.md
└── images/
    └── favicon.png/ico
    └── logo.png/etc
```

Pages, headers, and footers may use any supported extension (`.md`, `.txt`, `.htm`, `.html`, or
`.htmls`).
This example is Markdown. You can change any of the files to your language or linking.

The result is written to a **sibling** directory named after the source, with `-built` appended:

```text
site-built/
├── index.html
├── archive.html
├── about.html
├── feed.xml
├── posts/
│   └── 30-11-2026-Hello-World.html
├── style/
│   └── style.css
└── images/
    └── favicon.png/ico
    └── logo.*
```

Add `images/favicon.png` (or `favicon.ico`) if you want a favicon; otherwise the build prints a
warning and omits the icon link.

## The cubata format

A source directory **must** contain:

| Path | Purpose |
| --- | --- |
| `index.*` | Mandatory landing page. |
| `header.*` | Site header markup, wrapped in `<header id="header">`. |
| `footer.*` | Site footer markup, wrapped in `<footer id="footer">`. |
| `style/style.css` | The site stylesheet. |

It **may** contain:

| Path | Purpose |
| --- | --- |
| `archive.*`, `about.*`, or other root pages | Optional pages. |
| `images/` | Images, copied flat into the build. Holds the favicon; the icon link points at whichever of `favicon.png` or `favicon.ico` is present. |
| `posts/` | Dated posts (see below). |
| `comments.js` | Optional comments widget script; copied to the build root when `--comments` is used. |
| `lang/<tag>.json` | Optional translations or overrides for generated text, selected with `--lang=<tag>`. |

Rules:

- Supported extensions, for pages, headers, and footers alike: `.htm`, `.html`, `.htmls`, `.md`, `.txt`.
- Files and directories starting with `.` are hidden and skipped.
- `images/` and `style/` are copied **flat**, not recursively — subfolders are not copied.
- `comments.js` at the source root is not a page. With `--comments`, it is copied to the build
  root; without the flag it is ignored. With the flag, a missing file warns but does not stop
  the build.
- The `lang/` directory is reserved for translations. It is never treated as a page directory
  and is not copied to the build or uploaded.
- Symbolic links inside the source are skipped. The `images/` and `style/` directories and
  required stylesheet must be real paths; linked build destinations are rejected, and
  uploads never follow links. A linked favicon is not used.
- Root-level pages are written to `<name>.html` at the build root. Pages in subdirectories are
  always written under `posts/`, so keep nested content in `posts/`.
- The special root pages `index`, `archive`, and `about` always use lowercase output names,
  including when their source names use capitals. An index with usable rendered content is required.
- Output names are compared with Unicode normalization and case folding; collisions are skipped
  with a warning. Generated post links percent-encode filenames, preserving characters such as `#`.
- A `_` in a filename marks where the output name stops (`about_me.md` builds to `about.html`); on
  posts it also selects the dated-only form described below.
- A file that fails to build prints an `ERROR:`/`WARNING:` and the build continues. A missing
  required file aborts the build.

## Pages

Root pages are free-form; any supported extension works. The `<title>` comes from the filename:
hyphens become spaces and each word is capitalised (`about-me.md` → `About Me`). Posts additionally
get an automatic `<h1>` and date line. The page body is inserted into `<article id="content">`,
between the header and the footer. HTML input uses the contents of `#content` when present;
otherwise it is treated as a fragment. Indentation inside `pre`, `textarea`, scripts, and styles
is preserved.

Markdown page links, including reference links, written as `./page` or `../page` are rewritten
to the root-absolute `/page.html`. Images, code, and existing file extensions are left alone;
raw HTML `href="./…"` and `href="../…"` are
flipped between root and nested depth. Writing links as if from the site root
(`./images/photo.jpg`, `./archive.html`) is therefore the safe default — they are adjusted
automatically for posts.

## Posts

Posts live in `posts/` and their filenames must begin with a zero-padded `dd-MM-yyyy` date followed
by `-` or `_`. Anything after the separator is the name. Subdirectories are allowed; output is
flattened, so `posts/2025/03-10-2025-x.md` builds to `posts/03-10-2025-x.html`.

| Filename | Output | Title |
| --- | --- | --- |
| `posts/03-10-2025-Hello-World.md` | `posts/03-10-2025-Hello-World.html` | `Hello World` |
| `posts/03-10-2025_hello-world.md` | `posts/03-10-2025.html` | `Hello World` |
| `posts/03-10-2025_hello_My Fancy Title.md` | `posts/03-10-2025.html` | `My Fancy Title` |

- The second form gives you a clean, dated-only URL: everything before the first `_` becomes the
  output filename.
- The third form sets an **exact** title: the segment after the first `_` is used verbatim, which
  preserves capitalisation and punctuation.
- A post filename containing `_None` (for example `posts/03-10-2025-notes_None.md`) is rendered
  without the automatic `<h1>` and date line, for content that brings its own heading.

Posts normally show the title, the date (`3 October 2025`), and a previous/next nav:

```html
<nav id="nextprev">
<a class="prev" href="./31-12-2024-first.html">« Previous</a>
<a href="../index.html">Home</a>
<a class="next" href="./02-01-2025-second.html">Next »</a>
</nav>
```

Posts are sorted newest first; `« Previous` goes to the older post and `Next »` to the newer one.
The side links carry `prev` and `next` classes so a stylesheet can float them to the edges while
Home stays centered; the bundled sample stylesheet (`site/style/style.css`) does this with
`#nextprev .prev { float: left; }` and `#nextprev .next { float: right; }`.
See [Translations](#translations) to change these labels.
A post without a valid `dd-MM-yyyy` date and `-`/`_` separator, or whose name is empty, is skipped
with a warning.

## Header and footer tags

These custom tags are read out of `header.*` and removed from the emitted markup.

| Tag | Behaviour |
| --- | --- |
| `<rss-title>` | Feed channel title. |
| `<rss-description>` | Feed channel description. |
| `<rss-link>` | Site base URL. Item links are built as `<rss-link>/posts/<file>`; a trailing `/` on the base is optional. |
| `<rss-language>` | Channel language. Defaults to the selected `--lang` tag, or `en`. |
| `<rss-ttl>` | Channel TTL in minutes, default `1440`. |

A feed is generated only when `<rss-title>`, `<rss-description>` and `<rss-link>` are **all**
present. Each post becomes an `<item>` whose description is that post's article HTML (minus the
generated title, date, and nav). Author-written headings and literal text are preserved.
If any of the three is missing, no feed is produced — and the tags
are left in the markup, so make sure the set is complete.

`<archive>` is expanded anywhere on a page. `<style>` is a directive only in the header/footer; a
`<style>` block in page content is left as CSS.

| Tag | Behaviour |
| --- | --- |
| `<style>name</style>` | In the header/footer, uses `style/name.css` as the page stylesheet instead of `style.css`. The `.css` extension is optional. |
| `<archive count="N" more="page">` | Replaced by a `#postlistdiv` list of posts. `count` limits how many (absent or `0` means all); `more` adds a “mais publicações” link to `page.html` when the list is truncated. On a page named `archive`, the list is grouped under `<h3>` year headings. |

`<style>name</style>` points the page's stylesheet link at `style/name.css`, with or without a
favicon. A `<style>` block that isn't a bare filename (inline CSS) is left untouched, whether it
appears in the header/footer or in page content. Inline CSS may precede the stylesheet directive.

`<rss>…</rss>` is a wrapper for your feed link (for example
`<rss><a href="./feed.xml">RSS</a></rss>`): it is stripped from every page when no feed was
generated, so no page carries a dead feed link.

## Translations

Generated text is English by default: without `--lang`, no other locale is selected and no
`lang/` file is read. English (`en`) and Spanish (`es`) are built in, so `--lang=es` works
without any files. `--lang=<tag>` also loads `lang/<tag>.json` when present:
for Spanish, the file overrides only the built-in values it supplies.

The tag is matched exactly and may contain ASCII letters, digits, and hyphens. It also sets
`<html lang="...">` and the RSS channel's `<language>`, unless `<rss-language>` overrides the
feed. A tag with no built-in locale starts from English; variants such as `es-MX` do not use
the Spanish defaults.

A site-supplied translation for another tag looks like:

```json
{
  "Previous": "« Anterior",
  "Home": "Início",
  "Next": "Próximo »",
  "MorePosts": "» mais publicações",
  "Months": ["janeiro", "fevereiro", "março", "abril", "maio", "junho",
             "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"]
}
```

Every key is optional:

| Key | English | Spanish | Replaces |
| --- | --- | --- | --- |
| `Previous` | `« Previous` | `« Anterior` | Previous-post link text |
| `Home` | `Home` | `Inicio` | Home link text in post navigation |
| `Next` | `Next »` | `Siguiente »` | Next-post link text |
| `MorePosts` | `» more posts` | `» más publicaciones` | The truncated `<archive>` link text |
| `Months` | January … December | enero … diciembre | Post date month names, in order |

Translation values are inserted as plain text, so special characters are escaped. `Months`
accepts at most 12 strings. Missing labels or missing/`null` month entries use the built-in
values for that tag (Spanish for `es`, English otherwise), and cubata warns while keeping
the chosen tag. A missing `lang/es.json` silently uses the built-in Spanish; a missing file
for any other tag without a built-in locale warns and builds in English. `en` is built in
and always uses English, even if `lang/en.json` exists.

An unreadable file, malformed JSON, unknown key, wrong value type, more than 12 months, or
invalid tag rejects the file (or tag) with a warning. A rejected Spanish file falls back to
built-in Spanish; any other invalid file or tag builds in English, including
`<html lang="en">`. A default build needs no `lang/` directory.

The repository's sample site includes a Portuguese translation at
`site/lang/pt.json`; run `cargo run -- site --lang=pt` to build it.

## Command line

```text
cubata <path-to-cubata> [flags]
```

| Flag | Effect |
| --- | --- |
| `--upload` | Upload the build directory to Neocities. Requires a stored API key; without one it stops before building. |
| `--recent[=N]` | With `--upload`, upload the N newest posts (default `2`), images referenced by selected pages, index/archive/about/feed, and `comments.js` when `--comments` is used. |
| `--no-index`, `--no-archive`, `--no-about`, `--no-rss` | Leave those files out of the `--recent` upload set. |
| `--comments` | Copy `comments.js` from the source root into the build and add `<script src="../comments.js"></script>` as the last element inside `<body>` on every post page. Root pages do not get the tag. |
| `--lang=<tag>` | Select built-in English or Spanish, or a site translation from `lang/<tag>.json`. Defaults to English. |
| `--upload-config` | Prompt for and store a Neocities API key. No build is run. |

`--comments` copies `comments.js` from the source root to the build root (next to `index.html`),
so a plain `--upload` publishes it to the Neocities root. It also adds the tag on every post page;
root pages (`index.html`, `archive.html`, `about.html`) never receive the tag. If the file is
missing, the build warns but still adds the tag. Builds without `--comments` do not copy it.
See [COMMENTS_SETUP.md](COMMENTS_SETUP.md) for the full setup guide.

`--recent` affects **uploads only** — a build always produces every page, and `--recent` without
`--upload` has no effect. An invalid `--recent=N` prints a warning and falls back to `2`.
`--recent=N` uploads exactly N post pages. If more than N posts are new since the previous
upload (or on a first upload), the oldest uploaded post's "Previous" link may point at an older
post that is not part of that upload set.
`--recent` includes `comments.js` only when `--comments` is used.
Unknown options, extra source paths, and failed uploads exit with a nonzero status. Use `--`
before a source path beginning with a dash; `--upload-config` must be used on its own.

## Publishing to Neocities

Get an API key from <https://neocities.org/settings#api>, then store it:

```sh
cubata --upload-config
```

It is written to `~/.config/cubata/neocities.json` (`%USERPROFILE%\.config\cubata\neocities.json` on
Windows) as `{"ApiKey": "…"}`. The key name is PascalCase so existing config files keep loading.
If no key is stored, `--upload` stops before building and points you at `--upload-config`.
Interactive entry hides the key; piped input is also supported. Config replacement is atomic,
and Unix config files have owner-only permissions (`0600`) from creation.

Then build and publish:

```sh
cubata ./my-site --upload              # every file in the build
cubata ./my-site --comments --upload   # every file, with post comments
cubata ./my-site --upload --recent     # two newest posts, page images, root pages/feed
cubata ./my-site --upload --recent=3 --no-about
```

Uploads go one file per request, 100 ms apart, and each file is reported as it completes. Files
missing from the `--recent` set are skipped with a warning. The Neocities API only creates or
replaces files, so **deletions are not propagated** — remove retired pages through the Neocities
dashboard.

## Output

- The build directory is `<source-name>-built`, next to the source, and is **never cleaned**. Stale
  pages stay behind (and are uploaded by a plain `--upload`), but handmade HTML pages dropped into
  the directory survive rebuilds.
- Root pages, `posts/`, `images/`, `style/`, `comments.js` (with `--comments`), and `feed.xml` are
  written there; the site is complete and static, with no runtime dependencies.

## How it works

`process_zone` in `src/build.rs` walks the source, loads the header and footer, renders each page,
post-processes the markup, then writes the output. The modules:

| File | Responsibility |
| --- | --- |
| `src/main.rs` | CLI parsing, Tokio runtime, `build_once`. |
| `src/build.rs` | Orchestration: walk the cubata, assemble pages, write output, compute the `--recent` set. |
| `src/html.rs` | `lol_html` stream rewrites and `scraper` queries: header/footer tags, `<archive>`, `<rss>`, `<style>`. |
| `src/markdown.rs` | Markdown → HTML via `comrak`, plus relative-link rewriting. |
| `src/dates.rs` | Localized page dates and English RFC 822 feed dates. |
| `src/locale.rs` | Built-in English and Spanish generated text; loads and validates site translation files. |
| `src/paths.rs` | Filename constants, naming rules, depth-aware path rewriting. |
| `src/rss.rs` | Feed `<item>` generation. |
| `src/neocities.rs` | Neocities client, upload glue, and API-key config. |

## Development

Keep source and build folders under your control while Cubata runs. Link checks do not protect
against another process replacing paths concurrently.

```sh
cargo fmt --check
cargo build --locked
cargo clippy --locked
cargo test --locked
cargo run -- ./my-site
```

Run the suite with `cargo test`. Unit tests sit next to each module; the end-to-end build tests
(which assemble throwaway cubata directories and inspect the `*-built` result) are in
`src/build.rs`. GitHub Actions checks formatting and runs locked builds and tests on Linux,
macOS, and Windows, plus a Rust 1.88 compatibility check. For changes that affect
generated markup, build a sample cubata and inspect the output. Detailed behavioural rules and conventions live in
[AGENTS.md](AGENTS.md); treat output naming, stdout wording, and the `///`-annotated functions as a
contract rather than incidental code.

Dependency checks (install the corresponding Cargo subcommands first):

```sh
cargo machete
cargo audit --deny warnings
cargo deny --locked check advisories bans sources
cargo outdated --root-deps-only
```

Golden-site regression tests run with `cargo test --test golden`. For intentional
output changes, install `cargo-insta` and use `cargo insta review` to inspect and
accept snapshot updates. Fixture and normalization rules are in [AGENTS.md](AGENTS.md).
