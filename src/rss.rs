use std::collections::HashMap;

use crate::build::Post;
use crate::dates;
use crate::html;
use crate::paths::POSTS_FOLDER;

pub fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Keep `]]>` inside a post from closing the CDATA block early.
fn cdata(text: &str) -> String {
    text.replace("]]>", "]]]]><![CDATA[>")
}

/// BuildRssItems: appends <item> blocks to the channel head.
pub fn build_feed(
    head: &str,
    posts: &[Post],
    pages: &[(String, String)],
    website_link: &str,
) -> String {
    let mut feed = head.to_string();
    let pages: HashMap<&str, &str> = pages
        .iter()
        .map(|(filename, page)| (filename.as_str(), page.as_str()))
        .collect();

    for post in posts {
        let rel = format!("{POSTS_FOLDER}/{}", post.archive);
        let Some(page) = pages.get(rel.as_str()) else {
            continue;
        };

        let description = html::extract_post_description(page)
            .unwrap_or_else(|| "No description available".to_string());
        let description = cdata(&description);

        feed.push_str("\t<item>\n");
        feed.push_str(&format!("\t\t<title>{}</title>\n", escape_xml(&post.title)));
        feed.push_str(&format!(
            "\t\t<description><![CDATA[{description}]]></description>\n"
        ));
        feed.push_str(&format!(
            "\t\t<link>{}/posts/{}</link>\n",
            escape_xml(website_link.trim_end_matches('/')),
            crate::paths::url_path_segment(&post.archive)
        ));
        feed.push_str(&format!(
            "\t\t<pubDate>{}</pubDate>\n",
            dates::rss_pub(post.date)
        ));
        feed.push_str("\t</item>\n\n");
    }

    feed
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Date;

    #[test]
    fn escapes_xml_specials() {
        assert_eq!(
            escape_xml("a & b < c > \"d\" 'e'"),
            "a &amp; b &lt; c &gt; &quot;d&quot; &apos;e&apos;"
        );
    }

    #[test]
    fn splits_cdata_terminators() {
        assert_eq!(cdata("a ]]> b"), "a ]]]]><![CDATA[> b");
    }

    #[test]
    fn builds_items_with_links_and_descriptions() {
        let posts = vec![Post {
            archive: "03-10-2025.html".to_string(),
            title: "Hello".to_string(),
            date: Date::from_calendar_date(2025, time::Month::October, 3).unwrap(),
        }];
        let pages = vec![(
            "posts/03-10-2025.html".to_string(),
            "<article id=\"content\"><h1 data-cubata-generated=\"title\">Hello</h1><p>Body</p></article>".to_string(),
        )];

        let feed = build_feed("<channel>\n", &posts, &pages, "https://example.com");
        assert!(feed.contains("<title>Hello</title>"));
        assert!(feed.contains("<link>https://example.com/posts/03-10-2025.html</link>"));
        assert!(feed.contains("<description><![CDATA[<p>Body</p>]]></description>"));
        assert!(feed.contains("<pubDate>Fri, 03 Oct 2025 00:00:00 +0000</pubDate>"));
    }
}
