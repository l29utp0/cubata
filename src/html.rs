use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use lol_html::{doc_text, element, end_tag, html_content::ContentType, HtmlRewriter, Settings};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};

use crate::build::Post;
use crate::dates;
use crate::paths::{replace_relative_paths, RSS_FEED_FILE};
use crate::rss::escape_xml;

// ---------------------------------------------------------------- helpers

fn select_first<'a>(doc: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    Selector::parse(selector)
        .ok()
        .and_then(|sel| doc.select(&sel).next())
}

fn text_of(doc: &Html, selector: &str) -> Option<String> {
    select_first(doc, selector).map(|el| el.text().collect::<String>())
}

// ---------------------------------------------------------------- header/footer

pub struct ChromeScan {
    pub rss_title: Option<String>,
    pub rss_description: Option<String>,
    pub rss_link: Option<String>,
    pub rss_language: Option<String>,
    pub rss_ttl: Option<String>,
    pub custom_style: Option<String>,
}

pub struct Chrome {
    pub html: String,
    pub scan: ChromeScan,
}

/// ExtractRssData, removing the custom tags from the markup.
pub fn process_chrome(content: &str) -> Chrome {
    let doc = Html::parse_document(content);
    let stylesheet = doc
        .select(&Selector::parse("style").expect("valid style selector"))
        .enumerate()
        .find_map(|(index, element)| {
            let name = element.text().collect::<String>().trim().to_string();
            is_stylesheet_directive(&name).then_some((index, name))
        });
    let directive_index = stylesheet.as_ref().map(|(index, _)| *index);
    let scan = ChromeScan {
        rss_title: text_of(&doc, "rss-title"),
        rss_description: text_of(&doc, "rss-description"),
        rss_link: text_of(&doc, "rss-link"),
        rss_language: text_of(&doc, "rss-language"),
        rss_ttl: text_of(&doc, "rss-ttl"),
        custom_style: stylesheet.map(|(_, name)| name),
    };

    let strip_meta =
        scan.rss_title.is_some() && scan.rss_description.is_some() && scan.rss_link.is_some();
    let mut style_index = 0;

    let mut output: Vec<u8> = Vec::new();
    let mut ok = true;
    {
        let handlers = vec![
            element!(
                "rss-title, rss-description, rss-link, rss-language, rss-ttl",
                move |el| {
                    if strip_meta {
                        el.remove();
                    }
                    Ok(())
                }
            ),
            element!("style", move |el| {
                if Some(style_index) == directive_index {
                    el.remove();
                }
                style_index += 1;
                Ok(())
            }),
        ];
        let settings = handlers
            .into_iter()
            .fold(Settings::new(), |settings, handler| {
                settings.append_element_content_handler(handler)
            });

        let mut rewriter =
            HtmlRewriter::new(settings, |chunk: &[u8]| output.extend_from_slice(chunk));

        if rewriter.write(content.as_bytes()).is_err() || rewriter.end().is_err() {
            ok = false;
        }
    }

    if !ok {
        return Chrome {
            html: content.to_string(),
            scan,
        };
    }

    let html = String::from_utf8_lossy(&output).into_owned();
    Chrome {
        html: drop_empty_paragraphs(html),
        scan,
    }
}

/// A `<style>` in the header/footer is the stylesheet directive only when it
/// holds a bare filename; anything that looks like CSS is left alone.
fn is_stylesheet_directive(text: &str) -> bool {
    let name = text.trim();
    let name = name.strip_suffix(".css").unwrap_or(name);
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// Markdown wraps inline rss tags in a paragraph; once they are stripped the
/// paragraph can be left empty.
fn drop_empty_paragraphs(html: String) -> String {
    static EMPTY_P: OnceLock<Regex> = OnceLock::new();
    let re = EMPTY_P.get_or_init(|| Regex::new(r"(?i)<p>\s*</p>").unwrap());
    re.replace_all(&html, "").into_owned()
}

// ------------------------------------------------------------------- final page

/// ProcessCustomStylesheet + <rss> removal + ProcessArchiveTags.
pub fn finalize_page(
    page: &str,
    posts: &[Post],
    is_root: bool,
    rss_missing: bool,
    show_years: bool,
    custom_style: Option<&str>,
) -> String {
    let prefix = if is_root { "./" } else { "../" };
    let stylesheet_href = custom_style.map(|name| {
        let name = name.trim();
        let name = name.strip_suffix(".css").unwrap_or(name);
        format!("{prefix}style/{name}.css")
    });

    // Archive lists are blocks: unwrap a bare Markdown paragraph, but retain
    // attributes and surrounding content by changing other wrappers to divs.
    let doc = Html::parse_document(page);
    let archives = Selector::parse("archive").expect("valid archive selector");
    let mut paragraphs = doc
        .select(&Selector::parse("p").expect("valid paragraph selector"))
        .map(|paragraph| {
            paragraph.select(&archives).next().map(|_| {
                paragraph.value().attrs().next().is_none()
                    && paragraph.children().all(|child| {
                        if let Some(element) = ElementRef::wrap(child) {
                            element.value().name() == "archive"
                        } else {
                            child
                                .value()
                                .as_text()
                                .is_some_and(|text| text.trim().is_empty())
                                || child.value().as_comment().is_some()
                        }
                    })
            })
        })
        .collect::<Vec<_>>()
        .into_iter();

    // Archive lists are blocks: unwrap a bare Markdown paragraph, but retain
    // attributes and surrounding content by changing other wrappers to divs.
    let doc = Html::parse_document(page);
    let archives = Selector::parse("archive").expect("valid archive selector");
    let mut paragraphs = doc
        .select(&Selector::parse("p").expect("valid paragraph selector"))
        .map(|paragraph| {
            paragraph.select(&archives).next().map(|_| {
                paragraph.value().attrs().next().is_none()
                    && paragraph.children().all(|child| {
                        if let Some(element) = ElementRef::wrap(child) {
                            element.value().name() == "archive"
                        } else {
                            child
                                .value()
                                .as_text()
                                .is_some_and(|text| text.trim().is_empty())
                                || child.value().as_comment().is_some()
                        }
                    })
            })
        })
        .collect::<Vec<_>>()
        .into_iter();

    let mut output: Vec<u8> = Vec::new();
    let mut ok = true;
    {
        let handlers = vec![
            element!("p", move |el| {
                match paragraphs.next().flatten() {
                    Some(true) => el.remove_and_keep_content(),
                    Some(false) => el.set_tag_name("div")?,
                    None => {}
                }
                Ok(())
            }),
            element!("link[rel=\"stylesheet\"]", {
                let stylesheet_href = Arc::clone(&stylesheet_href);
                move |el| {
                    if let Some(href) = stylesheet_href.as_ref() {
                        let _ = el.set_attribute("href", href);
                    }
                    Ok(())
                }
                Ok(())
            }),
            element!("link[rel=\"stylesheet\"]", move |el| {
                if let Some(href) = stylesheet_href.as_deref() {
                    let _ = el.set_attribute("href", href);
                }
                Ok(())
            }),
            element!("rss", move |el| {
                if rss_missing {
                    el.remove();
                }
                Ok(())
            }),
            element!("archive", move |el| {
                let count_attr = el.get_attribute("count").unwrap_or_default();
                let more = el.get_attribute("more");
                let built = archive_html(posts, &count_attr, more.as_deref(), show_years, is_root);
                el.replace(&built, ContentType::Html);
                Ok(())
            }),
        ];
        let settings = handlers
            .into_iter()
            .fold(Settings::new(), |settings, handler| {
                settings.append_element_content_handler(handler)
            });

        let mut rewriter =
            HtmlRewriter::new(settings, |chunk: &[u8]| output.extend_from_slice(chunk));

        if rewriter.write(page.as_bytes()).is_err() || rewriter.end().is_err() {
            ok = false;
        }
    }

    if !ok {
        return page.to_string();
    }

    String::from_utf8_lossy(&output).into_owned()
}

/// ProcessArchiveTags — builds the list emitted in place of <archive>.
fn archive_html(
    posts: &[Post],
    count_attr: &str,
    more: Option<&str>,
    show_years: bool,
    is_root: bool,
) -> String {
    let mut count = count_attr.parse::<usize>().unwrap_or(0);
    if count == 0 {
        count = posts.len();
    }

    let mut out = String::from("<div id=\"postlistdiv\">\n");
    let mut emitted = 0usize;

    if show_years {
        // posts are already newest-first, so grouping preserves order within a year
        let mut years: Vec<i32> = posts.iter().map(|p| p.date.year()).collect();
        years.sort_by(|a, b| b.cmp(a));
        years.dedup();

        let mut more_link_added = false;

        for year in years {
            if emitted >= count {
                break;
            }

            out.push_str(&format!("<h3>{year}</h3>\n<ul>\n"));

            for post in posts.iter().filter(|p| p.date.year() == year) {
                if emitted >= count {
                    break;
                }
                out.push_str(&format!(
                    "<li>{} <a href=\"./posts/{}\">» {}</a></li>\n",
                    dates::short(post.date),
                    crate::paths::url_path_segment(&post.archive),
                    escape_xml(&post.title)
                ));
                emitted += 1;
            }

            if let Some(more) = more {
                if !more_link_added && emitted >= count && emitted < posts.len() {
                    out.push_str(&format!(
                        "<li class=\"moreposts\"><a href=\"{}.html\">+++</a></li>\n",
                        escape_xml(more)
                    ));
                    more_link_added = true;
                }
            }

            out.push_str("</ul>\n");
        }
    } else {
        out.push_str("<ul>\n");
        for post in posts.iter().take(count) {
            out.push_str(&format!(
                "<li>{} <a href=\"./posts/{}\">» {}</a></li>\n",
                dates::short(post.date),
                crate::paths::url_path_segment(&post.archive),
                escape_xml(&post.title)
            ));
            emitted += 1;
        }
        if let Some(more) = more {
            if emitted < posts.len() {
                out.push_str(&format!(
                    "<li class=\"moreposts\"><a href=\"{}.html\">+++</a></li>\n",
                    escape_xml(more)
                ));
            }
        }
        out.push_str("</ul>\n");
    }

    out.push_str("</div>\n");
    replace_relative_paths(&out, is_root)
}

// ------------------------------------------------------------ post descriptions

/// ExtractPostDescription
pub fn extract_post_description(page_html: &str) -> Option<String> {
    let doc = Html::parse_document(page_html);
    let article = select_first(&doc, "article#content")?;

    let mut out = String::new();
    for child in article.children() {
        if let Some(el) = ElementRef::wrap(child) {
            let name = el.value().name();
            let id = el.value().id();
            let generated = el.value().attr("data-cubata-generated");
            let skip = (name == "h1" && generated == Some("title"))
                || (name == "h4" && generated == Some("date"))
                || (name == "nav" && id == Some("nextprev"));
            if skip {
                continue;
            }
            out.push_str(&el.html());
        } else if let Some(text) = child.value().as_text() {
            out.push_str(&escape_xml(&text.text));
        }
    }

    Some(out.trim().to_string())
}

// ----------------------------------------------------------- html-file ingestion

/// LoadFileContent's html branch: extract #content, or use the input as a fragment.
pub fn strip_content_indent(raw: &str, warn_missing: bool) -> String {
    let doc = Html::parse_document(raw);
    let inner = match select_first(&doc, "#content") {
        Some(el) => el.inner_html(),
        None => {
            if warn_missing {
                println!("WARNING: no '#content' element found; using the whole document.");
            }
            Html::parse_fragment(raw).root_element().inner_html()
        }
    };

    dedent_outside_pre(&inner)
}

/// Remove line indentation from text outside whitespace-sensitive elements.
/// Let the HTML tokenizer distinguish tags from comments, attributes, and raw text.
fn dedent_outside_pre(html: &str) -> String {
    let protected = Rc::new(Cell::new(0usize));
    let element_depth = Rc::clone(&protected);
    let mut line_start = false;
    let settings = Settings::new()
        .append_element_content_handler(element!("pre, textarea, script, style", move |element| {
            element_depth.set(element_depth.get() + 1);
            let depth = Rc::clone(&element_depth);
            element.on_end_tag(end_tag!(move |_| {
                depth.set(depth.get() - 1);
                Ok(())
            }))
        }))
        .append_document_content_handler(doc_text!(move |chunk| {
            if protected.get() == 0 {
                let mut text = String::with_capacity(chunk.as_str().len());
                for character in chunk.as_str().chars() {
                    if line_start && matches!(character, ' ' | '\t') {
                        continue;
                    }
                    text.push(character);
                    line_start = character == '\n';
                }
                chunk.replace(&text, ContentType::Html);
            }
            if chunk.last_in_text_node() {
                line_start = false;
            }
            Ok(())
        }));
    let mut output = Vec::new();
    let mut rewriter = HtmlRewriter::new(settings, |chunk: &[u8]| output.extend_from_slice(chunk));
    if rewriter
        .write(html.trim_start_matches([' ', '\t']).as_bytes())
        .is_err()
        || rewriter.end().is_err()
    {
        return html.to_string();
    }
    String::from_utf8_lossy(&output).into_owned()
}

// ------------------------------------------------------------------ rss head

/// ExtractRssData's channel header, produced from the header/footer scan.
pub fn rss_head(scan: &ChromeScan) -> Option<String> {
    let title = scan.rss_title.as_deref()?;
    let description = scan.rss_description.as_deref()?;
    let link = scan.rss_link.as_deref()?;

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n<channel>\n",
    );
    out.push_str(&format!("\t<title>{}</title>\n", escape_xml(title)));
    out.push_str(&format!(
        "\t<description>{}</description>\n",
        escape_xml(description)
    ));
    out.push_str(&format!("\t<link>{}</link>\n", escape_xml(link)));
    let feed_url = format!("{}/{}", link.trim_end_matches('/'), RSS_FEED_FILE);
    out.push_str(&format!(
        "\t<atom:link href=\"{}\" rel=\"self\"></atom:link>\n",
        escape_xml(&feed_url)
    ));
    out.push_str(&format!(
        "\t<language>{}</language>\n",
        escape_xml(scan.rss_language.as_deref().unwrap_or("en"))
    ));
    out.push_str(&format!(
        "\t<lastBuildDate>{}</lastBuildDate>\n",
        dates::rss_now()
    ));
    out.push_str(&format!(
        "\t<ttl>{}</ttl>\n\n",
        escape_xml(scan.rss_ttl.as_deref().unwrap_or("1440"))
    ));

    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Date;

    fn post(archive: &str, title: &str, y: i32, m: u32, d: u32) -> Post {
        Post {
            archive: archive.to_string(),
            title: title.to_string(),
            date: Date::from_calendar_date(y, time::Month::try_from(m as u8).unwrap(), d as u8)
                .unwrap(),
        }
    }

    fn scan(title: Option<&str>, description: Option<&str>, link: Option<&str>) -> ChromeScan {
        ChromeScan {
            rss_title: title.map(str::to_string),
            rss_description: description.map(str::to_string),
            rss_link: link.map(str::to_string),
            rss_language: None,
            rss_ttl: None,
            custom_style: None,
        }
    }

    #[test]
    fn scans_and_strips_complete_rss_metadata() {
        let chrome = process_chrome(
            "<rss-title>T</rss-title><rss-description>D</rss-description>\
             <rss-link>https://example.com/</rss-link><nav>keep</nav>",
        );

        assert_eq!(chrome.scan.rss_title.as_deref(), Some("T"));
        assert_eq!(chrome.scan.rss_description.as_deref(), Some("D"));
        assert_eq!(
            chrome.scan.rss_link.as_deref(),
            Some("https://example.com/")
        );
        assert!(!chrome.html.contains("rss-title"));
        assert!(chrome.html.contains("keep"));
    }

    #[test]
    fn keeps_rss_tags_when_metadata_is_incomplete() {
        let chrome = process_chrome("<rss-title>T</rss-title><nav>keep</nav>");

        assert!(chrome.scan.rss_title.is_some());
        assert!(chrome.scan.rss_description.is_none());
        assert!(chrome.html.contains("rss-title"));
    }

    #[test]
    fn scans_and_strips_a_custom_stylesheet() {
        let chrome = process_chrome("<style>dark</style><nav>keep</nav>");

        assert_eq!(chrome.scan.custom_style.as_deref(), Some("dark"));
        assert!(!chrome.html.contains("<style"));
        assert!(chrome.html.contains("keep"));
    }

    #[test]
    fn trims_a_formatted_stylesheet_directive() {
        let chrome = process_chrome("<style>\n  dark \n</style><nav>keep</nav>");

        assert_eq!(chrome.scan.custom_style.as_deref(), Some("dark"));
        assert!(!chrome.html.contains("<style"));
        assert!(chrome.html.contains("keep"));
    }

    #[test]
    fn keeps_inline_styles_in_chrome() {
        let chrome = process_chrome("<style>p { color: red; }</style><nav>keep</nav>");

        assert!(chrome.scan.custom_style.is_none());
        assert!(chrome.html.contains("p { color: red; }"));
        assert!(!chrome.html.contains("<html"));
    }

    #[test]
    fn does_not_wrap_fragments_in_an_implied_document() {
        let chrome = process_chrome("<nav>keep</nav>\n");

        assert!(chrome.html.contains("<nav>keep</nav>"));
        assert!(!chrome.html.contains("<html"));
        assert!(!chrome.html.contains("<body"));
    }

    #[test]
    fn leaves_full_documents_alone() {
        let chrome = process_chrome("<html><body><nav>keep</nav></body></html>");
        assert!(chrome.html.starts_with("<html"));
    }

    #[test]
    fn extracts_article_body_without_title_date_or_nav() {
        let page = r#"<article id="content"><h1 data-cubata-generated="title">T</h1><h4 data-cubata-generated="date">d</h4><h1>Own title</h1><h4>Own subtitle</h4>&lt;literal&gt; &amp; text<p>Body</p><nav id="nextprev">n</nav></article>"#;
        assert_eq!(
            extract_post_description(page).as_deref(),
            Some("<h1>Own title</h1><h4>Own subtitle</h4>&lt;literal&gt; &amp; text<p>Body</p>")
        );
    }

    #[test]
    fn strips_indentation_from_html_pages() {
        let raw = "<html><body><div id=\"content\">\n  <p>hi</p>\n</div></body></html>";
        assert_eq!(strip_content_indent(raw, true), "\n<p>hi</p>\n");
    }

    #[test]
    fn keeps_preformatted_indentation_in_html_pages() {
        let raw = "<div id=\"content\">\n  <pre>\n    code\n  </pre>\n</div>";
        let out = strip_content_indent(raw, true);

        assert!(out.starts_with("\n<pre>"));
        assert!(out.contains("    code\n"));
    }

    #[test]
    fn archive_list_respects_count_and_more_link() {
        let posts = vec![
            post("03-10-2025.html", "Newest", 2025, 10, 3),
            post("02-10-2025.html", "Older", 2025, 10, 2),
        ];

        let out = archive_html(&posts, "1", Some("archive"), false, true);
        assert!(out.contains("» Newest"));
        assert!(!out.contains("» Older"));
        assert!(out.contains("href=\"archive.html\""));
        assert!(out.contains("+++"));
    }

    #[test]
    fn archive_groups_by_year_when_requested() {
        let posts = vec![
            post("03-10-2025.html", "A", 2025, 10, 3),
            post("02-01-2024.html", "B", 2024, 1, 2),
        ];

        let out = archive_html(&posts, "", None, true, true);
        assert!(out.contains("<h3>2025</h3>"));
        assert!(out.contains("<h3>2024</h3>"));
    }

    #[test]
    fn archive_links_are_relative_to_nested_pages() {
        let posts = vec![post("03-10-2025.html", "A", 2025, 10, 3)];

        let out = archive_html(&posts, "", None, false, false);
        assert!(out.contains("href=\"../posts/03-10-2025.html\""));
    }

    #[test]
    fn rss_head_needs_title_description_and_link() {
        assert!(rss_head(&scan(Some("T"), None, Some("https://example.com/"))).is_none());
        assert!(rss_head(&scan(None, Some("D"), Some("https://example.com/"))).is_none());
        assert!(rss_head(&scan(Some("T"), Some("D"), None)).is_none());
    }

    #[test]
    fn rss_head_uses_defaults_for_language_and_ttl() {
        let head = rss_head(&scan(Some("T"), Some("D"), Some("https://example.com/"))).unwrap();
        assert!(head.contains("<title>T</title>"));
        assert!(head.contains("<language>en</language>"));
        assert!(head.contains("<ttl>1440</ttl>"));
        assert!(head.contains("<lastBuildDate>"));
        assert!(head.contains("href=\"https://example.com/feed.xml\""));

        let no_slash = rss_head(&scan(Some("T"), Some("D"), Some("https://example.com"))).unwrap();
        assert!(no_slash.contains("href=\"https://example.com/feed.xml\""));
    }

    #[test]
    fn drops_paragraphs_left_empty_by_metadata_removal() {
        let chrome = process_chrome(
            "<p><rss-title>T</rss-title>\n<rss-description>D</rss-description>\n\
             <rss-link>https://example.com/</rss-link></p>",
        );

        assert!(!chrome.html.contains("<p>"));
        assert!(!chrome.html.contains("rss-title"));
    }

    #[test]
    fn removes_the_rss_wrapper_when_the_feed_is_missing() {
        let page = "<html><body><article id=\"content\">\
                    <rss><a href=\"./feed.xml\">RSS</a></rss></article></body></html>";

        let with_feed = finalize_page(page, &[], true, false, false, None);
        assert!(with_feed.contains("<rss>"));

        let no_feed = finalize_page(page, &[], true, true, false, None);
        assert!(!no_feed.contains("<rss>"));
    }

    #[test]
    fn rewrites_the_stylesheet_and_keeps_page_styles() {
        let page = "<html><head>\
                    <link rel=\"icon\" href=\"./images/favicon.png\">\
                    <link href=\"./style/style.css\" rel=\"stylesheet\">\
                    </head><body><article id=\"content\">\
                    <style>p { color: red; }</style><p>Body</p>\
                    </article></body></html>";

        let out = finalize_page(page, &[], true, false, false, Some("dark"));
        assert!(out.contains("href=\"./style/dark.css\""));
        assert!(out.contains("p { color: red; }"));
        assert!(out.contains("href=\"./images/favicon.png\""));
    }

    #[test]
    fn stylesheet_works_without_favicon_and_accepts_css_suffix() {
        let page = "<html><head><link href=\"../style/style.css\" rel=\"stylesheet\"></head>\
                    <body></body></html>";

        let out = finalize_page(page, &[], false, false, false, Some("dark.css"));
        assert!(out.contains("href=\"../style/dark.css\""));
        assert!(!out.contains("dark.css.css"));

        let padded = finalize_page(page, &[], false, false, false, Some(" dark "));
        assert!(padded.contains("href=\"../style/dark.css\""));
    }

    #[test]
    fn leaves_the_stylesheet_alone_without_a_directive() {
        let page = "<html><head><link href=\"./style/style.css\" rel=\"stylesheet\"></head>\
                    <body></body></html>";

        let out = finalize_page(page, &[], true, false, false, None);
        assert!(out.contains("href=\"./style/style.css\""));
    }
}
