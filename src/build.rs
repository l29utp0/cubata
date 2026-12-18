use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{anyhow, bail, Context, Result};
use percent_encoding::percent_decode_str;
use reqwest::Url;
use scraper::{Html, Selector};
use time::Date;

use crate::html;
use crate::locale::{self, Locale};
use crate::markdown;
use crate::paths::{
    self, extract_post_filename, extract_title, replace_relative_paths, COMMENTS_FILENAME,
    FAVICON_ICO, FAVICON_PNG, FOOTER_FILENAME, HEADER_FILENAME, IMAGES_FOLDER, INDEX_FILENAME,
    LANG_FOLDER, POSTS_FOLDER, RSS_FEED_FILE, STYLE_FILENAME, STYLE_FOLDER,
};
use crate::rss;

pub struct Options {
    pub source: PathBuf,
    pub recent_count: usize,
    pub include_index: bool,
    pub include_archive: bool,
    pub include_about: bool,
    pub include_rss: bool,
    pub include_comments: bool,
    pub lang: Option<String>,
}

pub struct BuildOutput {
    pub build_dir: PathBuf,
    pub recent_uploads: Vec<String>,
}

pub struct Post {
    /// output filename inside posts/, e.g. "03-10-2025.html"
    pub archive: String,
    pub title: String,
    pub date: Date,
}

/// A page that passed validation, waiting for every post to be vetted before
/// `<archive>`, navigation, and the feed are generated.
struct Draft {
    stem: String,
    title: String,
    date: Option<Date>,
    content: String,
    is_root: bool,
    output: String,
}

struct Zone<'a> {
    opts: &'a Options,
    header: String,
    footer: String,
    favicon: Option<&'static str>,
    custom_stylesheet: Option<String>,
    comments_script: Option<PathBuf>,
    posts: Vec<Post>,
    built: Vec<(Post, PathBuf)>,
    drafts: Vec<Draft>,
    pages: Vec<(String, String)>,
    rss: String,
    rss_website_link: String,
    locale: Locale,
}

pub fn process_zone(opts: &Options) -> Result<BuildOutput> {
    paths::check_site_path(&opts.source, &opts.source)?;
    let locale = locale::load(&opts.source, opts.lang.as_deref());
    let mut zone = Zone {
        opts,
        header: String::new(),
        footer: String::new(),
        favicon: None,
        custom_stylesheet: None,
        comments_script: None,
        posts: Vec::new(),
        built: Vec::new(),
        drafts: Vec::new(),
        pages: Vec::new(),
        rss: String::new(),
        rss_website_link: String::new(),
        locale,
    };

    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    queue.push_back(opts.source.clone());

    let mut visited: Vec<PathBuf> = Vec::new();

    while let Some(dir) = queue.pop_front() {
        let canonical = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if visited.contains(&canonical) {
            continue;
        }
        visited.push(canonical);

        let files = list_files(&dir)?;
        let is_root = dir == opts.source;

        if is_root {
            if files.is_empty() {
                bail!("There are no files in your source directory!");
            }
            zone.load_site_chrome(&files)?;
        }

        if dir == opts.source.join(IMAGES_FOLDER)
            || dir == opts.source.join(STYLE_FOLDER)
            || dir == opts.source.join(LANG_FOLDER)
        {
            continue;
        }

        zone.process_files(&dir, &files);

        for subdir in list_dirs(&dir)? {
            queue.push_back(subdir);
        }
    }

    if !zone.drafts.iter().any(|draft| draft.output == "index.html") {
        bail!("You don't have an index file in your top directory, this is a required file!");
    }

    zone.finish_pages();

    let feed = if zone.rss.is_empty() {
        String::new()
    } else {
        rss::build_feed(&zone.rss, &zone.posts, &zone.pages, &zone.rss_website_link)
    };

    let recent_uploads = zone.recent_uploads()?;
    let build_dir = write_output(opts, &zone.pages, &feed, zone.comments_script.as_deref())?;

    Ok(BuildOutput {
        build_dir,
        recent_uploads,
    })
}

impl<'a> Zone<'a> {
    /// ValidateAndProcessRootDirectory + ProcessHeaderAndFooter
    fn load_site_chrome(&mut self, files: &[PathBuf]) -> Result<()> {
        if !paths::file_exists(files, INDEX_FILENAME) {
            bail!("You don't have an index file in your top directory, this is a required file!");
        }

        let images_dir = self.opts.source.join(IMAGES_FOLDER);
        paths::check_site_path(&self.opts.source, &images_dir)?;
        self.favicon = [FAVICON_PNG, FAVICON_ICO].into_iter().find(|name| {
            fs::symlink_metadata(images_dir.join(name)).is_ok_and(|metadata| metadata.is_file())
        });
        if self.favicon.is_none() {
            println!(
                "WARNING: There's no favicon in your images folder; site will be built without one."
            );
        }

        let style_dir = self.opts.source.join(STYLE_FOLDER);
        paths::check_site_path(&self.opts.source, &style_dir.join(STYLE_FILENAME))?;
        if !style_dir.is_dir() {
            bail!("You must have a style folder containing a style.css file.");
        }
        if !style_dir.join(STYLE_FILENAME).is_file() {
            bail!("You need to have a style.css file in your style folder.");
        }

        if self.opts.include_comments {
            self.comments_script = files
                .iter()
                .find(|file| {
                    file.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name == COMMENTS_FILENAME)
                })
                .cloned();
            if self.comments_script.is_none() {
                println!(
                    "WARNING: You enabled --comments but there is no '{}' in your cubata root; post pages will link to a missing script.",
                    COMMENTS_FILENAME
                );
            }
        }

        for file in files {
            if !paths::is_valid_file_type(file) {
                continue;
            }
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let tag = stem.to_ascii_lowercase();
            if tag != HEADER_FILENAME && tag != FOOTER_FILENAME {
                continue;
            }

            let content = load_file_content(file, false);
            if content.trim().is_empty() {
                bail!("'{}' is empty, this is a required file.", file.display());
            }

            let chrome = html::process_chrome(&content);

            if let Some(head) = html::rss_head(&chrome.scan, &self.locale.tag) {
                self.rss = head;
                self.rss_website_link = chrome.scan.rss_link.clone().unwrap_or_default();
            } else if chrome.scan.rss_title.is_some()
                || chrome.scan.rss_description.is_some()
                || chrome.scan.rss_link.is_some()
            {
                println!(
                    "WARNING: '{}' has incomplete RSS metadata; a feed needs <rss-title>, <rss-description> and <rss-link>.",
                    file.display()
                );
            }

            if let Some(style) = chrome.scan.custom_style.clone() {
                if tag == HEADER_FILENAME || self.custom_stylesheet.is_none() {
                    self.custom_stylesheet = Some(style);
                }
            }

            let wrapped = format!("<{tag} id=\"{tag}\">\n{}</{tag}>\n", chrome.html);
            if tag == HEADER_FILENAME {
                self.header = wrapped;
            } else {
                self.footer = wrapped;
            }
            println!("Processed file: '{}'.", file.display());
        }

        if self.header.trim().is_empty() {
            bail!("There's no header file in your top directory, this is a required file!");
        }
        if self.footer.trim().is_empty() {
            bail!("There's no footer file in your top directory, this is a required file!");
        }

        Ok(())
    }

    fn process_files(&mut self, dir: &Path, files: &[PathBuf]) {
        let is_root = dir == self.opts.source;
        for file in files {
            if let Err(e) = self.process_file(file, is_root) {
                println!("ERROR processing file '{}': {e:#}", file.display());
            }
        }
    }

    fn process_file(&mut self, file: &Path, is_root: bool) -> Result<()> {
        if file.file_name().and_then(|name| name.to_str()) == Some(COMMENTS_FILENAME) {
            return Ok(());
        }

        let stem = file
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| anyhow!("unsupported filename"))?;

        let tag = stem.to_ascii_lowercase();
        if tag == HEADER_FILENAME || tag == FOOTER_FILENAME {
            return Ok(());
        }

        // Title
        let name_no_date: String = if is_root || stem.chars().count() <= 10 {
            stem.to_string()
        } else {
            stem.chars().skip(11).collect()
        };
        let title = extract_title(&name_no_date);
        if !is_root && title.trim().is_empty() {
            println!(
                "WARNING: '{}' filename has no title, post will not be built!",
                file.display()
            );
            return Ok(());
        }

        // Date
        let post_date: Option<Date> = if stem.chars().count() > 10 {
            crate::dates::parse_prefix(stem)
        } else {
            None
        };
        if post_date.is_none() && !is_root {
            println!(
                "WARNING: '{}' has no date or an invalid date prepending the filename, post will not be built! Make sure your date is formatted as dd-MM-yyyy, tailing with a dash!",
                file.display()
            );
            return Ok(());
        }
        if !is_root && !matches!(stem.chars().nth(10), Some('-') | Some('_')) {
            println!(
                "WARNING: '{}' needs '-' or '_' after the date prefix, post will not be built!",
                file.display()
            );
            return Ok(());
        }

        if !paths::is_valid_file_type(file) {
            println!(
                "WARNING: '{}' is either not a supported filetype or an image that should go in your images folder, will not be built.",
                file.display()
            );
            return Ok(());
        }

        let content = load_file_content(file, true);
        if content.trim().is_empty() {
            println!("WARNING: '{}' is empty, will not be built.", file.display());
            return Ok(());
        }

        let output_name = if is_root {
            paths::root_page_filename(stem)
        } else {
            format!("{POSTS_FOLDER}/{}", extract_post_filename(stem))
        };
        if self
            .drafts
            .iter()
            .any(|draft| caseless::canonical_caseless_match_str(&draft.output, &output_name))
        {
            println!(
                "WARNING: '{}' maps to '{}', which is already in use; skipping it.",
                file.display(),
                output_name
            );
            return Ok(());
        }

        if !is_root {
            if let Some(date) = post_date {
                self.built.push((
                    Post {
                        archive: extract_post_filename(stem),
                        title: title.clone(),
                        date,
                    },
                    file.to_path_buf(),
                ));
            }
        }

        self.drafts.push(Draft {
            stem: stem.to_string(),
            title,
            date: post_date,
            content,
            is_root,
            output: output_name,
        });

        println!("Processed file: '{}'.", file.display());
        Ok(())
    }

    /// Assemble pages once every post has been vetted, so `<archive>`, prev/next
    /// nav, and the feed only reference pages that actually exist.
    fn finish_pages(&mut self) {
        let mut built = std::mem::take(&mut self.built);
        built.sort_by(|a, b| {
            b.0.date
                .cmp(&a.0.date)
                .then_with(|| depth(&a.1).cmp(&depth(&b.1)))
                .then_with(|| a.1.cmp(&b.1))
        });
        self.posts = built.into_iter().map(|(post, _)| post).collect();

        let post_indices: HashMap<&str, usize> = self
            .posts
            .iter()
            .enumerate()
            .map(|(index, post)| (post.archive.as_str(), index))
            .collect();
        let drafts = std::mem::take(&mut self.drafts);
        let mut pages = Vec::with_capacity(drafts.len());
        for draft in drafts {
            let page = self.build_page(
                &draft.stem,
                &draft.title,
                draft.date,
                &draft.content,
                draft.is_root,
                draft
                    .output
                    .strip_prefix("posts/")
                    .and_then(|archive| post_indices.get(archive))
                    .copied(),
            );
            pages.push((draft.output, page));
        }
        self.pages = pages;
    }

    /// BuildPageHtml
    fn build_page(
        &self,
        stem: &str,
        title: &str,
        date: Option<Date>,
        content: &str,
        is_root: bool,
        post_index: Option<usize>,
    ) -> String {
        let prefix = if is_root { "./" } else { "../" };

        let mut page = String::new();
        page.push_str(&format!(
            "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n",
            rss::escape_xml(&self.locale.tag)
        ));
        page.push_str("<title>");
        page.push_str(&rss::escape_xml(title));
        page.push_str("</title>\n");
        if let Some(favicon) = self.favicon {
            let mime = if favicon.ends_with(".png") {
                "image/png"
            } else {
                "image/x-icon"
            };
            page.push_str(&format!(
                "<link rel=\"icon\" href=\"{prefix}images/{favicon}\" type=\"{mime}\"/>\n"
            ));
        }
        page.push_str(
            "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n",
        );
        page.push_str("<meta charset=\"UTF-8\">\n");
        page.push_str(&format!(
            "<link href=\"{prefix}style/{STYLE_FILENAME}\" rel=\"stylesheet\" type=\"text/css\" media=\"all\">\n"
        ));
        page.push_str("</head>\n<body>\n");
        page.push_str("<div id=\"container\">\n");
        page.push_str(&replace_relative_paths(&self.header, is_root));
        page.push_str("<article id=\"content\">\n");

        if !is_root && !stem.contains("_None") {
            page.push_str(&format!(
                "<h1 data-cubata-generated=\"title\">{}</h1>\n",
                rss::escape_xml(title)
            ));
            if let Some(date) = date {
                let date = crate::dates::display(date, &self.locale.months);
                page.push_str(&format!(
                    "<h4 data-cubata-generated=\"date\">{}</h4>\n",
                    rss::escape_xml(&date)
                ));
            }
        }

        page.push_str(&replace_relative_paths(content, is_root));

        if let Some(index) = post_index {
            page.push_str(&self.post_navigation(index));
        }

        page.push_str("</article>\n");
        page.push_str(&replace_relative_paths(&self.footer, is_root));
        page.push_str("</div>\n");
        if self.opts.include_comments && !is_root {
            page.push_str(&format!("<script src=\"{prefix}comments.js\"></script>\n"));
        }
        page.push_str("</body>\n</html>");

        let archive_base = stem.split('_').next().unwrap_or(stem);
        let show_years = archive_base.eq_ignore_ascii_case("archive");

        html::finalize_page(
            &page,
            &self.posts,
            is_root,
            self.rss.is_empty(),
            show_years,
            self.custom_stylesheet.as_deref(),
            &self.locale,
        )
    }

    /// BuildPostNavigation. The index comes from the sorted post list.
    fn post_navigation(&self, index: usize) -> String {
        let mut nav = String::from("<nav id=\"nextprev\">\n");

        if index + 1 < self.posts.len() {
            nav.push_str(&format!(
                "<a class=\"prev\" href=\"./{}\">{}</a>\n",
                paths::url_path_segment(&self.posts[index + 1].archive),
                rss::escape_xml(&self.locale.previous)
            ));
        }

        nav.push_str(&format!(
            "<a class=\"home\" href=\"../index.html\">{}</a>\n",
            rss::escape_xml(&self.locale.home)
        ));

        if index > 0 {
            nav.push_str(&format!(
                "<a class=\"next\" href=\"./{}\">{}</a>\n",
                paths::url_path_segment(&self.posts[index - 1].archive),
                rss::escape_xml(&self.locale.next)
            ));
        }

        nav.push_str("</nav>\n");
        nav
    }

    /// The --recent upload set from ProcessZone's tail.
    fn recent_uploads(&self) -> Result<Vec<String>> {
        let mut files: Vec<String> = Vec::new();

        // Exactly the N newest posts, newest first.
        for post in self.posts.iter().take(self.opts.recent_count) {
            let rel = format!("{POSTS_FOLDER}/{}", post.archive);
            files.push(rel);
        }

        if self.opts.include_index {
            if let Some(out) = built_page(&self.pages, INDEX_FILENAME) {
                files.push(out);
            }
        }
        if self.opts.include_archive {
            if let Some(out) = built_page(&self.pages, "archive") {
                files.push(out);
            }
        }
        if self.opts.include_about {
            if let Some(out) = built_page(&self.pages, "about") {
                files.push(out);
            }
        }
        if self.opts.include_rss && !self.rss.is_empty() {
            files.push(RSS_FEED_FILE.to_string());
        }
        if self.comments_script.is_some() {
            files.push(COMMENTS_FILENAME.to_string());
        }

        let images_dir = self.opts.source.join(IMAGES_FOLDER);
        let available: HashSet<String> = if images_dir.is_dir() {
            list_files(&images_dir)?
                .iter()
                .filter_map(|file| file.file_name()?.to_str())
                .map(|name| format!("{IMAGES_FOLDER}/{name}"))
                .collect()
        } else {
            HashSet::new()
        };
        let pages: HashMap<_, _> = self
            .pages
            .iter()
            .map(|(filename, page)| (filename.as_str(), page.as_str()))
            .collect();
        let mut seen_images = HashSet::new();
        let mut images = Vec::new();
        for filename in &files {
            if let Some(page) = pages.get(filename.as_str()) {
                for image in extract_image_references(page, filename) {
                    if available.contains(&image) && seen_images.insert(image.clone()) {
                        images.push(image);
                    }
                }
            }
        }
        files.extend(images);
        Ok(files)
    }
}

fn built_page(pages: &[(String, String)], name: &str) -> Option<String> {
    let candidate = extract_post_filename(name);
    if pages.iter().any(|(filename, _)| *filename == candidate) {
        Some(candidate)
    } else {
        None
    }
}

/// ExtractImageReferences
fn extract_image_references(html: &str, page_filename: &str) -> Vec<String> {
    static REFERENCES: OnceLock<Selector> = OnceLock::new();
    static BASE: OnceLock<Selector> = OnceLock::new();
    let selector = REFERENCES.get_or_init(|| {
        Selector::parse("[src], [srcset], [poster], link[href], a, image, use, object[data]")
            .unwrap()
    });
    let document = Html::parse_document(html);
    let mut document_url = Url::parse("https://cubata.invalid/").unwrap();
    document_url.set_path(page_filename);
    let base = document
        .select(BASE.get_or_init(|| Selector::parse("base[href]").unwrap()))
        .next()
        .and_then(|element| element.value().attr("href"))
        .and_then(|href| document_url.join(href).ok())
        .filter(|url| !matches!(url.scheme(), "data" | "javascript"))
        .unwrap_or_else(|| document_url.clone());
    if base.origin() != document_url.origin() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for element in document.select(selector) {
        let mut urls: Vec<_> = ["src", "href", "poster", "data"]
            .iter()
            .filter_map(|attribute| element.value().attr(attribute))
            .collect();
        // SVG 1.1 uses namespaced href; SVG 2's plain href takes precedence.
        if matches!(element.value().name(), "image" | "use" | "a")
            && element.value().attr("href").is_none()
        {
            urls.extend(
                element
                    .value()
                    .attrs()
                    .filter(|(name, _)| matches!(*name, "href" | "xlink:href"))
                    .map(|(_, url)| url),
            );
        }
        if let Some(srcset) = element.value().attr("srcset") {
            urls.extend(srcset_urls(srcset));
        }
        for url in urls {
            if let Some(image) = local_image_path(url, &base) {
                found.push(image);
            }
        }
    }
    found
}

fn srcset_urls(mut srcset: &str) -> Vec<&str> {
    let mut urls = Vec::new();
    while !srcset.is_empty() {
        srcset = srcset.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        let end = srcset
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(srcset.len());
        let url = &srcset[..end];
        urls.push(url.trim_end_matches(','));
        srcset = &srcset[end..];
        if !url.ends_with(',') {
            // Skip descriptors; commas inside parentheses do not end a candidate.
            let mut parentheses = 0usize;
            let end = srcset.find(|c| match c {
                '(' => {
                    parentheses += 1;
                    false
                }
                ')' => {
                    parentheses = parentheses.saturating_sub(1);
                    false
                }
                ',' => parentheses == 0,
                _ => false,
            });
            srcset = end.map_or("", |end| &srcset[end + 1..]);
        }
    }
    urls
}

fn local_image_path(url: &str, base: &Url) -> Option<String> {
    let url = url.trim_matches(|c: char| c.is_ascii_whitespace());
    let path = url.split(['?', '#']).next()?;
    if url.is_empty() || path.starts_with("//") || path.split('/').next()?.contains(':') {
        return None;
    }
    let resolved = base.join(url).ok()?;
    if resolved.origin() != base.origin() {
        return None;
    }
    let mut segments = resolved.path_segments()?;
    let folder = percent_decode_str(segments.next()?).decode_utf8().ok()?;
    let filename = percent_decode_str(segments.next()?).decode_utf8().ok()?;
    if folder != IMAGES_FOLDER
        || segments.next().is_some()
        || filename.is_empty()
        || filename.contains(['/', '\\'])
        || filename.chars().any(char::is_control)
    {
        return None;
    }
    Some(format!("{IMAGES_FOLDER}/{filename}"))
}

/// LoadFileContent
fn load_file_content(path: &Path, warn_missing_content: bool) -> String {
    let ext = paths::extension_of(path);

    let result: Result<String> = (|| match ext.as_str() {
        ".htm" | ".html" | ".htmls" => {
            let raw =
                fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            Ok(html::strip_content_indent(&raw, warn_missing_content))
        }
        ".md" | ".txt" => {
            let source =
                fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            Ok(markdown::render(&source))
        }
        _ => Ok(String::new()),
    })();

    result.unwrap_or_else(|e: anyhow::Error| {
        println!(
            "ERROR: could not load file content from '{}': {e}",
            path.display()
        );
        String::new()
    })
}

/// WriteOutput
fn write_output(
    opts: &Options,
    pages: &[(String, String)],
    feed: &str,
    comments_script: Option<&Path>,
) -> Result<PathBuf> {
    let source = &opts.source;
    let zone_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow!("cannot determine cubata name from '{}'", source.display()))?;
    let parent = source
        .parent()
        .ok_or_else(|| anyhow!("cannot determine parent of '{}'", source.display()))?;

    let build_dir = parent.join(format!("{zone_name}-built"));
    println!("Output directory: {}", build_dir.display());
    paths::check_site_path(&build_dir, &build_dir)?;
    fs::create_dir_all(&build_dir)?;

    // Reject linked output directories and pages before copying or replacing files.
    for directory in [IMAGES_FOLDER, STYLE_FOLDER, POSTS_FOLDER] {
        paths::check_site_path(&build_dir, &build_dir.join(directory))?;
    }
    for (filename, _) in pages {
        paths::check_site_path(&build_dir, &build_dir.join(filename))?;
    }
    if !feed.is_empty() {
        paths::check_site_path(&build_dir, &build_dir.join(RSS_FEED_FILE))?;
    }
    if let Some(script) = comments_script {
        paths::check_site_path(source, script)?;
        paths::check_site_path(&build_dir, &build_dir.join(COMMENTS_FILENAME))?;
    }

    copy_flat(&source.join(IMAGES_FOLDER), &build_dir.join(IMAGES_FOLDER))?;
    copy_flat(&source.join(STYLE_FOLDER), &build_dir.join(STYLE_FOLDER))?;

    if let Some(script) = comments_script {
        let target = build_dir.join(COMMENTS_FILENAME);
        fs::copy(script, &target).with_context(|| format!("copying {}", script.display()))?;
    }

    fs::create_dir_all(build_dir.join(POSTS_FOLDER))?;
    for (filename, html) in pages {
        let target = build_dir.join(filename);
        paths::check_site_path(&build_dir, &target)?;
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&target, html).with_context(|| format!("writing {}", target.display()))?;
    }

    if !feed.is_empty() {
        paths::check_site_path(&build_dir, &build_dir.join(RSS_FEED_FILE))?;
        fs::write(
            build_dir.join(RSS_FEED_FILE),
            format!("{feed}</channel>\n</rss>"),
        )?;
    }

    println!(
        "SUCCESS: Your cubata has been built to: '{}'.",
        build_dir.display()
    );
    Ok(build_dir)
}

fn copy_flat(from: &Path, to: &Path) -> Result<()> {
    paths::check_site_path(from, from)?;
    paths::check_site_path(to, to)?;
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            println!("WARNING: Skipping symbolic link '{}'.", path.display());
            continue;
        }
        if !kind.is_file() || is_hidden(&path) {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let target = to.join(name);
        paths::check_site_path(to, &target)?;
        fs::copy(&path, &target).with_context(|| format!("copying {}", path.display()))?;
    }
    Ok(())
}

fn list_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            println!("WARNING: Skipping symbolic link '{}'.", path.display());
            continue;
        }
        if !kind.is_file() || is_hidden(&path) {
            continue;
        }
        files.push(path);
    }
    files.sort();
    Ok(files)
}

fn list_dirs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_dir() || is_hidden(&path) {
            continue;
        }
        dirs.push(path);
    }
    dirs.sort();
    Ok(dirs)
}

fn depth(path: &Path) -> usize {
    path.components().count()
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().starts_with('.'))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A throwaway `<root>/site` cubata; dropping it removes the whole root.
    struct TempSite {
        root: PathBuf,
    }

    impl TempSite {
        fn new(tag: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "cubata-test-{}-{}-{}",
                std::process::id(),
                tag,
                COUNTER.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("site")).unwrap();
            TempSite { root }
        }

        fn source(&self) -> PathBuf {
            self.root.join("site")
        }

        fn build_dir(&self) -> PathBuf {
            self.root.join("site-built")
        }

        fn write(&self, rel: &str, content: &str) {
            let path = self.source().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn read_built(&self, rel: &str) -> String {
            fs::read_to_string(self.build_dir().join(rel)).unwrap()
        }
    }

    impl Drop for TempSite {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn options(source: PathBuf) -> Options {
        Options {
            source,
            recent_count: 2,
            include_index: true,
            include_archive: true,
            include_about: true,
            include_rss: true,
            include_comments: false,
            lang: None,
        }
    }

    fn run(site: &TempSite) -> BuildOutput {
        process_zone(&options(site.source())).unwrap()
    }

    fn run_in(site: &TempSite, lang: &str) -> BuildOutput {
        let mut opts = options(site.source());
        opts.lang = Some(lang.to_string());
        process_zone(&opts).unwrap()
    }

    fn minimal_site(tag: &str) -> TempSite {
        let site = TempSite::new(tag);
        site.write("index.md", "Welcome.\n");
        site.write(
            "header.md",
            "<nav id=\"site-nav\"><a href=\"./index.html\">Home</a></nav>\n",
        );
        site.write(
            "footer.md",
            "<rss-title>Test Site</rss-title>\n\
             <rss-description>Notes</rss-description>\n\
             <rss-link>https://example.com/</rss-link>\n",
        );
        site.write("style/style.css", "body { margin: 0; }\n");
        site
    }

    #[test]
    fn builds_a_minimal_site() {
        let site = minimal_site("minimal");
        let out = run(&site);

        assert_eq!(out.build_dir, site.build_dir());
        assert!(site.build_dir().join("index.html").is_file());
        assert!(site.build_dir().join("style/style.css").is_file());
        assert!(site.build_dir().join("feed.xml").is_file());

        let index = site.read_built("index.html");
        assert!(index.contains("<html lang=\"en\">"));
        assert!(index.contains("<title>Index</title>"));
        assert!(index.contains("<p>Welcome.</p>"));
        assert!(index.contains("href=\"./index.html\""));
        assert!(!index.contains("rss-title"));
        assert_eq!(index.matches("<p>").count(), 1);
        assert!(site
            .read_built("feed.xml")
            .contains("<language>en</language>"));
    }

    #[test]
    fn comments_script_is_opt_in_and_posts_only() {
        let site = minimal_site("comments");
        site.write("archive.md", "# Archive\n");
        site.write("posts/03-10-2025-Post.md", "Body.\n");
        site.write(COMMENTS_FILENAME, "// comments\n");

        let off = run(&site);
        assert!(!site.build_dir().join(COMMENTS_FILENAME).exists());
        assert!(!off
            .recent_uploads
            .iter()
            .any(|path| path.as_str() == COMMENTS_FILENAME));

        let post = site.read_built("posts/03-10-2025-Post.html");
        assert!(!post.contains("comments.js"));

        let mut opts = options(site.source());
        opts.include_comments = true;
        let on = process_zone(&opts).unwrap();

        assert_eq!(site.read_built(COMMENTS_FILENAME), "// comments\n");
        assert!(on
            .recent_uploads
            .iter()
            .any(|path| path.as_str() == COMMENTS_FILENAME));

        let post = site.read_built("posts/03-10-2025-Post.html");
        assert!(post.contains("<script src=\"../comments.js\"></script>"));
        assert!(post.contains("</div>\n<script src=\"../comments.js\"></script>\n</body>"));

        let index = site.read_built("index.html");
        assert!(!index.contains("comments.js"));
        assert!(index.contains("</div>\n</body>"));

        let archive = site.read_built("archive.html");
        assert!(!archive.contains("comments.js"));
    }

    #[test]
    fn missing_comments_script_still_builds_post_pages() {
        let site = minimal_site("comments-missing");
        site.write("posts/03-10-2025-Post.md", "Body.\n");

        let mut opts = options(site.source());
        opts.include_comments = true;
        process_zone(&opts).unwrap();

        assert!(!site.build_dir().join(COMMENTS_FILENAME).exists());
        let post = site.read_built("posts/03-10-2025-Post.html");
        assert!(post.contains("<script src=\"../comments.js\"></script>"));
    }

    #[cfg(unix)]
    #[test]
    fn skips_a_symlinked_comments_script() {
        use std::os::unix::fs::symlink;

        let site = minimal_site("comments-symlink");
        site.write("real-comments.js", "// source\n");
        symlink(
            site.source().join("real-comments.js"),
            site.source().join(COMMENTS_FILENAME),
        )
        .unwrap();

        let mut opts = options(site.source());
        opts.include_comments = true;
        process_zone(&opts).unwrap();

        assert!(!site.build_dir().join(COMMENTS_FILENAME).exists());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlinked_comments_script_destination() {
        use std::os::unix::fs::symlink;

        let site = minimal_site("comments-destination-symlink");
        site.write(COMMENTS_FILENAME, "// comments\n");
        fs::create_dir_all(site.build_dir()).unwrap();
        let outside = site.root.join("outside.js");
        fs::write(&outside, "outside\n").unwrap();
        symlink(&outside, site.build_dir().join(COMMENTS_FILENAME)).unwrap();

        let mut opts = options(site.source());
        opts.include_comments = true;
        assert!(process_zone(&opts).is_err());
    }

    #[test]
    fn skips_pages_that_would_overwrite_an_existing_output() {
        let site = minimal_site("duplicates");
        site.write("posts/03-10-2025_one.md", "First.\n");
        site.write("posts/03-10-2025_two.md", "Second.\n");

        run(&site);

        let post = site.read_built("posts/03-10-2025.html");
        assert!(post.contains("<h1 data-cubata-generated=\"title\">One</h1>"));
        assert!(!post.contains("Second."));
    }

    #[test]
    fn orders_same_date_posts_by_filename() {
        let site = minimal_site("same-date");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("posts/02-10-2025-Bravo.md", "B.\n");
        site.write("posts/02-10-2025-Alpha.md", "A.\n");

        run(&site);

        let index = site.read_built("index.html");
        let alpha = index.find("» Alpha").unwrap();
        let bravo = index.find("» Bravo").unwrap();
        assert!(alpha < bravo);
    }

    #[test]
    fn builds_posts_with_titles_dates_and_navigation() {
        let site = minimal_site("posts");
        site.write("posts/02-10-2025-Older.md", "Old body.\n");
        site.write("posts/03-10-2025-Hello-World.md", "New body.\n");

        run(&site);

        let post = site.read_built("posts/03-10-2025-Hello-World.html");
        assert!(post.contains("<title>Hello World</title>"));
        assert!(post.contains("<h1 data-cubata-generated=\"title\">Hello World</h1>"));
        assert!(post.contains("<h4 data-cubata-generated=\"date\">3 October 2025</h4>"));
        assert!(post.contains("<a class=\"prev\" href=\"./02-10-2025-Older.html\">« Previous</a>"));
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">Home</a>"));
        assert!(!post.contains(" | "));
        assert!(!post.contains("Next »"));

        let older = site.read_built("posts/02-10-2025-Older.html");
        assert!(
            older.contains("<a class=\"next\" href=\"./03-10-2025-Hello-World.html\">Next »</a>")
        );
        assert!(!older.contains("« Previous"));

        let feed = site.read_built("feed.xml");
        assert!(feed.contains("<title>Hello World</title>"));
        assert!(feed.contains("<link>https://example.com/posts/03-10-2025-Hello-World.html</link>"));
        assert!(feed.contains("<pubDate>Fri, 03 Oct 2025 00:00:00 +0000</pubDate>"));
    }

    #[test]
    fn truncates_output_names_and_hides_headings_on_request() {
        let site = minimal_site("names");
        site.write("posts/04-10-2025_hello_Exact Title.md", "Body.\n");
        site.write("posts/05-10-2025-notes_None.md", "Body.\n");

        run(&site);

        let exact = site.read_built("posts/04-10-2025.html");
        assert!(exact.contains("<h1 data-cubata-generated=\"title\">Exact Title</h1>"));

        let no_heading = site.read_built("posts/05-10-2025-notes.html");
        assert!(!no_heading.contains("<h1 data-cubata-generated=\"title\">"));
    }

    #[test]
    fn skips_posts_without_a_valid_date_prefix() {
        let site = minimal_site("dates");
        site.write("posts/not-dated.md", "Body.\n");
        site.write("posts/31-02-2025-impossible.md", "Body.\n");

        run(&site);

        assert!(!site.build_dir().join("posts/not-dated.html").exists());
        assert!(!site
            .build_dir()
            .join("posts/31-02-2025-impossible.html")
            .exists());
    }

    #[test]
    fn archive_page_groups_posts_by_year() {
        let site = minimal_site("archive");
        site.write("archive.md", "# Archive\n\n<archive>\n");
        site.write("posts/03-10-2025-A.md", "Body.\n");
        site.write("posts/02-01-2024-B.md", "Body.\n");

        run(&site);

        let archive = site.read_built("archive.html");
        assert!(archive.contains("<h3>2025</h3>"));
        assert!(archive.contains("<h3>2024</h3>"));
        assert!(archive.contains("» A"));
    }

    #[test]
    fn omits_the_feed_without_complete_metadata() {
        let site = TempSite::new("no-rss");
        site.write("index.md", "Welcome.\n");
        site.write("header.md", "<nav>Home</nav>\n");
        site.write("footer.md", "<rss-title>Only a title</rss-title>\n");
        site.write("style/style.css", "body {}\n");

        run(&site);

        assert!(!site.build_dir().join("feed.xml").exists());
    }

    #[test]
    fn recent_uploads_cover_two_newest_posts_and_their_images() {
        let site = minimal_site("recent");
        site.write("posts/01-10-2025-Oldest.md", "Old.\n");
        site.write("posts/02-10-2025-Middle.md", "Mid.\n");
        site.write(
            "posts/03-10-2025-Newest.md",
            "<img src=\"./images/photo.png\">\n",
        );
        site.write("images/photo.png", "not really a png");

        let out = run(&site);

        let mut got = out.recent_uploads.clone();
        got.sort();
        let mut want = vec![
            "feed.xml".to_string(),
            "images/photo.png".to_string(),
            "index.html".to_string(),
            "posts/02-10-2025-Middle.html".to_string(),
            "posts/03-10-2025-Newest.html".to_string(),
        ];
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn recent_uploads_contain_only_the_requested_posts() {
        let site = minimal_site("recent-limit");
        site.write("posts/01-10-2025-Oldest.md", "Old.\n");
        site.write("posts/02-10-2025-Third.md", "Third.\n");
        site.write("posts/03-10-2025-Second.md", "Second.\n");
        site.write("posts/04-10-2025-Newest.md", "Newest.\n");

        let out = run(&site);

        let mut posts: Vec<&str> = out
            .recent_uploads
            .iter()
            .map(String::as_str)
            .filter(|path| path.starts_with("posts/"))
            .collect();
        posts.sort();
        assert_eq!(
            posts,
            vec![
                "posts/03-10-2025-Second.html",
                "posts/04-10-2025-Newest.html",
            ]
        );
    }

    #[test]
    fn keeps_existing_files_in_the_build_directory() {
        let site = minimal_site("clean");
        fs::create_dir_all(site.build_dir()).unwrap();
        fs::write(site.build_dir().join("handmade.html"), "keep me").unwrap();

        run(&site);

        assert_eq!(site.read_built("handmade.html"), "keep me");
    }

    #[test]
    fn fails_without_an_index_page() {
        let site = TempSite::new("no-index");
        site.write("header.md", "<nav>Home</nav>\n");
        site.write("footer.md", "<p>Foot</p>\n");
        site.write("style/style.css", "body {}\n");

        assert!(process_zone(&options(site.source())).is_err());
    }

    #[test]
    fn skips_posts_without_a_separator_after_the_date() {
        let site = minimal_site("separator");
        site.write("posts/03-10-2025NoSeparator.md", "Body.\n");

        run(&site);

        assert!(!site
            .build_dir()
            .join("posts/03-10-2025NoSeparator.html")
            .exists());
    }

    #[test]
    fn archive_lists_only_posts_that_were_built() {
        let site = minimal_site("archive-consistency");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("posts/03-10-2025_a.md", "First.\n");
        site.write("posts/03-10-2025_b.md", "Second.\n");
        site.write("posts/04-10-2025-Empty.md", "");

        run(&site);

        let index = site.read_built("index.html");
        assert!(index.contains("» A"));
        assert!(!index.contains("» B"));
        assert!(!index.contains("Empty"));
    }

    #[test]
    fn includes_posts_from_nested_post_directories() {
        let site = minimal_site("nested-posts");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("posts/2025/03-10-2025-Nested.md", "Body.\n");

        run(&site);

        assert!(site
            .build_dir()
            .join("posts/03-10-2025-Nested.html")
            .is_file());
        assert!(site.read_built("index.html").contains("» Nested"));
    }

    #[test]
    fn skips_hidden_files_when_copying_assets() {
        let site = minimal_site("hidden-assets");
        site.write("images/.DS_Store", "junk");
        site.write("images/pic.png", "png");

        run(&site);

        assert!(!site.build_dir().join("images/.DS_Store").exists());
        assert!(site.build_dir().join("images/pic.png").is_file());
    }

    #[test]
    fn escapes_html_in_generated_titles_and_links() {
        let site = minimal_site("escape");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("posts/03-10-2025-A&B.md", "Older.\n");
        site.write("posts/04-10-2025-C&D.md", "Newer.\n");

        run(&site);

        let newer = site.read_built("posts/04-10-2025-C&D.html");
        assert!(newer.contains("<title>C&amp;D</title>"));
        assert!(newer.contains("<h1 data-cubata-generated=\"title\">C&amp;D</h1>"));
        assert!(newer.contains("href=\"./03-10-2025-A%26B.html\""));

        let index = site.read_built("index.html");
        assert!(index.contains("» C&amp;D"));
        assert!(index.contains("» A&amp;B"));
        assert!(index.contains("href=\"./posts/03-10-2025-A%26B.html\""));

        let feed = site.read_built("feed.xml");
        assert!(feed.contains("posts/03-10-2025-A%26B.html"));
    }

    #[test]
    fn archive_ignores_posts_with_no_rendered_content() {
        let site = minimal_site("render-empty");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("posts/03-10-2025-Ref.md", "[unused]: /somewhere\n");

        run(&site);

        assert!(!site.read_built("index.html").contains("» Ref"));
        assert!(!site.build_dir().join("posts/03-10-2025-Ref.html").exists());
    }

    #[test]
    fn skips_case_only_duplicate_outputs() {
        let site = minimal_site("case-duplicates");
        site.write("posts/a/03-10-2025-Case.md", "One.\n");
        site.write("posts/b/03-10-2025-case.md", "Two.\n");

        run(&site);

        let posts = site.build_dir().join("posts");
        let count = fs::read_dir(posts)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("03-10-2025-case.html")
            })
            .count();
        assert_eq!(count, 1);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_directory_symlink_loops() {
        use std::os::unix::fs::symlink;

        let site = minimal_site("symlink");
        symlink(site.source(), site.source().join("loop")).unwrap();

        run(&site);

        assert!(site.build_dir().join("index.html").is_file());
    }

    #[test]
    fn points_the_favicon_link_at_the_file_that_exists() {
        let ico = minimal_site("favicon-ico");
        ico.write("images/favicon.ico", "ico");
        run(&ico);

        let index = ico.read_built("index.html");
        assert!(index.contains("href=\"./images/favicon.ico\""));
        assert!(index.contains("type=\"image/x-icon\""));
        assert!(!index.contains("favicon.png"));

        let png = minimal_site("favicon-png");
        png.write("images/favicon.png", "png");
        run(&png);

        let index = png.read_built("index.html");
        assert!(index.contains("href=\"./images/favicon.png\""));
        assert!(index.contains("type=\"image/png\""));
    }

    #[test]
    fn applies_a_custom_stylesheet_and_keeps_page_styles() {
        let site = minimal_site("style");
        site.write(
            "header.md",
            "<style>dark</style>\n\
             <nav id=\"site-nav\"><a href=\"./index.html\">Home</a></nav>\n",
        );
        site.write("style/dark.css", "body { background: black; }\n");
        site.write(
            "posts/03-10-2025-Styled.md",
            "<style>p { color: red; }</style>\n\nBody.\n",
        );

        run(&site);

        let index = site.read_built("index.html");
        assert!(index.contains("href=\"./style/dark.css\""));
        assert!(!index.contains("<style"));

        let post = site.read_built("posts/03-10-2025-Styled.html");
        assert!(post.contains("href=\"../style/dark.css\""));
        assert!(post.contains("p { color: red; }"));
    }

    const PT_BR_LOCALE: &str = r#"{
  "Previous": "« Anterior",
  "Home": "Início",
  "Next": "Próximo »",
  "MorePosts": "» mais publicações",
  "Months": ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"]
}"#;

    #[test]
    fn uses_the_site_supplied_locale_for_generated_text() {
        let site = minimal_site("locale");
        site.write(
            "index.md",
            "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
        );
        site.write("posts/02-10-2025-Older.md", "Old body.\n");
        site.write("posts/03-10-2025-New.md", "New body.\n");
        site.write("lang/pt-BR.json", PT_BR_LOCALE);

        run_in(&site, "pt-BR");

        let index = site.read_built("index.html");
        assert!(index.contains("<html lang=\"pt-BR\">"));
        assert!(index.contains(">» mais publicações</a>"));
        assert!(!index.contains("» more posts"));

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"pt-BR\">"));
        assert!(post.contains("<h4 data-cubata-generated=\"date\">3 outubro 2025</h4>"));
        assert!(post.contains("<a class=\"prev\" href=\"./02-10-2025-Older.html\">« Anterior</a>"));
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">Início</a>"));
        assert!(!post.contains("Next »"));

        let older = site.read_built("posts/02-10-2025-Older.html");
        assert!(older.contains("<a class=\"next\" href=\"./03-10-2025-New.html\">Próximo »</a>"));

        let feed = site.read_built("feed.xml");
        assert!(feed.contains("<language>pt-BR</language>"));
        assert!(feed.contains("<pubDate>Fri, 03 Oct 2025 00:00:00 +0000</pubDate>"));
    }

    #[test]
    fn spanish_is_built_in_without_a_translation_file() {
        let site = minimal_site("locale-es-built-in");
        site.write(
            "index.md",
            "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
        );
        site.write("posts/02-10-2025-Older.md", "Old body.\n");
        site.write("posts/03-10-2025-New.md", "New body.\n");

        run_in(&site, "es");

        let index = site.read_built("index.html");
        assert!(index.contains("<html lang=\"es\">"));
        assert!(index.contains(">» más publicaciones</a>"));

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"es\">"));
        assert!(post.contains("<h4 data-cubata-generated=\"date\">3 octubre 2025</h4>"));
        assert!(post.contains("<a class=\"prev\" href=\"./02-10-2025-Older.html\">« Anterior</a>"));
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">Inicio</a>"));
        assert!(!post.contains("Next »"));

        let older = site.read_built("posts/02-10-2025-Older.html");
        assert!(older.contains("<a class=\"next\" href=\"./03-10-2025-New.html\">Siguiente »</a>"));

        let feed = site.read_built("feed.xml");
        assert!(feed.contains("<language>es</language>"));
    }

    #[test]
    fn spanish_translation_file_overrides_built_in_values() {
        let site = minimal_site("locale-es-override");
        site.write(
            "index.md",
            "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
        );
        site.write("posts/02-10-2025-Older.md", "Old body.\n");
        site.write("posts/03-10-2025-New.md", "New body.\n");
        site.write(
            "lang/es.json",
            r#"{"Home": "Principal", "Months": ["enero"]}"#,
        );

        run_in(&site, "es");

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"es\">"));
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">Principal</a>"));
        assert!(post.contains("<a class=\"prev\" href=\"./02-10-2025-Older.html\">« Anterior</a>"));
        assert!(post.contains("3 octubre 2025"));
        assert!(!post.contains("October"));
        assert!(site
            .read_built("posts/02-10-2025-Older.html")
            .contains(">Siguiente »</a>"));
        assert!(site
            .read_built("index.html")
            .contains(">» más publicaciones</a>"));
        assert!(site
            .read_built("feed.xml")
            .contains("<language>es</language>"));
    }

    #[test]
    fn unusable_spanish_translation_files_keep_built_in_spanish() {
        for (name, contents) in [
            ("syntax", "{"),
            (
                "unknown-key",
                r#"{"Home": "Principal", "Greeting": "Hola"}"#,
            ),
            ("wrong-shape", r#"{"Home": 7}"#),
        ] {
            let site = minimal_site(&format!("locale-es-invalid-{name}"));
            site.write("posts/03-10-2025-New.md", "Body.\n");
            site.write("lang/es.json", contents);

            run_in(&site, "es");

            let post = site.read_built("posts/03-10-2025-New.html");
            assert!(post.contains("<html lang=\"es\">"), "{name}");
            assert!(post.contains("3 octubre 2025"), "{name}");
            assert!(
                post.contains("<a class=\"home\" href=\"../index.html\">Inicio</a>"),
                "{name}"
            );
            assert!(!post.contains("Principal"), "{name}");
            assert!(
                site.read_built("feed.xml")
                    .contains("<language>es</language>"),
                "{name}"
            );
        }
    }

    #[test]
    fn explicit_rss_language_wins_over_the_locale_tag() {
        let site = minimal_site("locale-rss-language");
        site.write(
            "footer.md",
            "<rss-title>Test Site</rss-title>\n\
             <rss-description>Notes</rss-description>\n\
             <rss-link>https://example.com/</rss-link>\n\
             <rss-language>es</rss-language>\n",
        );
        site.write("lang/pt.json", PT_BR_LOCALE);

        run_in(&site, "pt");

        assert!(site.read_built("index.html").contains("<html lang=\"pt\">"));
        assert!(site
            .read_built("feed.xml")
            .contains("<language>es</language>"));
    }

    #[test]
    fn missing_locale_entries_fall_back_to_english() {
        let site = minimal_site("locale-partial");
        site.write(
            "index.md",
            "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
        );
        site.write("posts/02-10-2025-Older.md", "Old body.\n");
        site.write("posts/03-10-2025-New.md", "New body.\n");
        site.write("lang/xx.json", r#"{"Home": "Start", "Months": ["Jänner"]}"#);

        run_in(&site, "xx");

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"xx\">"));
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">Start</a>"));
        assert!(post.contains(">« Previous</a>"));
        assert!(post.contains("3 October 2025"));
        assert!(site
            .read_built("posts/02-10-2025-Older.html")
            .contains(">Next »</a>"));

        let index = site.read_built("index.html");
        assert!(index.contains("<html lang=\"xx\">"));
        assert!(index.contains(">» more posts</a>"));
        assert!(site
            .read_built("feed.xml")
            .contains("<language>xx</language>"));
    }

    #[test]
    fn unusable_translation_files_are_rejected_as_a_whole() {
        for (name, contents) in [
            ("syntax", "{"),
            ("unknown-key", r#"{"Home": "Start", "Greeting": "Hallo"}"#),
            ("wrong-shape", r#"{"Home": 7}"#),
            ("null-label", r#"{"Home": null}"#),
            ("null-months", r#"{"Months": null}"#),
            (
                "too-many-months",
                r#"{"Months": ["1","2","3","4","5","6","7","8","9","10","11","12","13"]}"#,
            ),
        ] {
            let site = minimal_site(&format!("locale-invalid-{name}"));
            site.write("posts/03-10-2025-New.md", "Body.\n");
            site.write("lang/xx.json", contents);

            run_in(&site, "xx");

            let post = site.read_built("posts/03-10-2025-New.html");
            assert!(post.contains("<html lang=\"en\">"), "{name}");
            assert!(post.contains("3 October 2025"), "{name}");
            assert!(
                post.contains("<a class=\"home\" href=\"../index.html\">Home</a>"),
                "{name}"
            );
            assert!(!post.contains("Start"), "{name}");
            assert!(
                site.read_built("feed.xml")
                    .contains("<language>en</language>"),
                "{name}"
            );
        }
    }

    #[test]
    fn missing_or_invalid_locale_choices_build_english() {
        for (name, lang) in [
            ("missing-file", "pt"),
            ("invalid-tag", "../pt"),
            ("empty-tag", ""),
        ] {
            let site = minimal_site(&format!("locale-choice-{name}"));
            site.write("posts/03-10-2025-New.md", "Body.\n");

            run_in(&site, lang);

            let post = site.read_built("posts/03-10-2025-New.html");
            assert!(post.contains("<html lang=\"en\">"), "{name}");
            assert!(post.contains("3 October 2025"), "{name}");
            assert!(post.contains(">Home</a>"), "{name}");
            assert!(
                site.read_built("feed.xml")
                    .contains("<language>en</language>"),
                "{name}"
            );
        }
    }

    #[test]
    fn english_is_built_in_and_ignores_a_lang_en_file() {
        let site = minimal_site("locale-en");
        site.write("posts/03-10-2025-New.md", "Body.\n");
        site.write("lang/en.json", "not json");

        run_in(&site, "en");

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"en\">"));
        assert!(post.contains("3 October 2025"));
        assert!(post.contains(">Home</a>"));
    }

    #[test]
    fn the_lang_folder_is_reserved_and_never_built_or_uploaded() {
        let site = minimal_site("locale-folder");
        site.write("index.md", "Welcome.\n\n<archive>\n");
        site.write("lang/03-10-2025-Post.md", "Body.\n");
        site.write("lang/notes.md", "Not a page.\n");
        site.write("lang/nested/03-10-2025-Nested.md", "Body.\n");
        site.write("lang/pt.json", PT_BR_LOCALE);

        let out = run(&site);

        assert!(site.build_dir().join("index.html").is_file());
        assert!(!site.build_dir().join("lang").exists());
        assert!(!site.build_dir().join("posts/03-10-2025-Post.html").exists());
        assert!(!site
            .build_dir()
            .join("posts/03-10-2025-Nested.html")
            .exists());
        assert!(!site.read_built("index.html").contains("» Post"));
        assert!(!out
            .recent_uploads
            .iter()
            .any(|path| path.starts_with("lang/")));
    }

    #[test]
    fn a_lang_file_is_ignored_without_the_flag() {
        let site = minimal_site("locale-opt-in");
        site.write("posts/03-10-2025-Post.md", "Body.\n");
        site.write("lang/pt.json", PT_BR_LOCALE);

        let _ = run(&site);

        assert!(site.read_built("index.html").contains("<html lang=\"en\">"));
        assert!(site
            .read_built("posts/03-10-2025-Post.html")
            .contains("3 October 2025"));
    }

    #[test]
    fn escaped_localized_text_is_treated_as_plain_text() {
        let site = minimal_site("locale-escaped");
        site.write("posts/03-10-2025-New.md", "Body.\n");
        site.write(
            "lang/xx.json",
            r#"{"Home": "R&D <home>", "Months": ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October & <b>", "November", "December"]}"#,
        );

        run_in(&site, "xx");

        let post = site.read_built("posts/03-10-2025-New.html");
        assert!(post.contains("<a class=\"home\" href=\"../index.html\">R&amp;D &lt;home&gt;</a>"));
        assert!(
            post.contains("<h4 data-cubata-generated=\"date\">3 October &amp; &lt;b&gt; 2025</h4>")
        );
    }
}
