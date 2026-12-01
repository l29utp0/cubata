use comrak::nodes::{AstNode, NodeValue};

/// Equivalent of MarkdownPipelineBuilder().UseAdvancedExtensions().Build()
pub fn render(markdown: &str) -> String {
    let mut options = comrak::Options::default();

    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.superscript = true;
    options.extension.footnotes = true;
    options.extension.description_lists = true;
    options.extension.multiline_block_quotes = true;
    options.extension.math_dollars = true;
    options.extension.header_ids = Some(String::new());

    // Markdig passes raw HTML through; comrak escapes it unless this is set.
    // Required for <archive> tags and for the archive list built in html.rs.
    options.render.unsafe_ = true;
    options.render.github_pre_lang = true;

    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, markdown, &options);
    rewrite_relative_links(root);
    let mut html = Vec::new();
    comrak::format_html(root, &options, &mut html).expect("writing HTML to a Vec cannot fail");
    String::from_utf8(html).expect("comrak emits UTF-8")
}

/// ProcessMarkdownLinks: "./foo" / "../foo" link targets become "/foo.html".
fn rewrite_relative_links<'a>(root: &'a AstNode<'a>) {
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        let NodeValue::Link(link) = &mut data.value else {
            continue;
        };
        let Some(destination) = link
            .url
            .strip_prefix("./")
            .or_else(|| link.url.strip_prefix("../"))
        else {
            continue;
        };
        let path = destination.split(['#', '?']).next().unwrap_or(destination);
        let last = path.rsplit('/').next().unwrap_or(path);
        if path.is_empty() || path.ends_with('/') || last.contains('.') {
            continue;
        }
        let rest = &destination[path.len()..];
        link.url = format!("/{path}.html{rest}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_relative_links_to_root_absolute() {
        let html =
            render("[a](./about) [b](../posts/x) [c][page]\n\n[page]: ./contact \"Contact\"");
        assert_eq!(html, "<p><a href=\"/about.html\">a</a> <a href=\"/posts/x.html\">b</a> <a href=\"/contact.html\" title=\"Contact\">c</a></p>\n");
    }

    #[test]
    fn keeps_assets_fragments_and_html_links_untouched() {
        let input = r#"[a](https://example.com) [b](./done.html) [c](#frag) ![d](./images/p.png) ![e](./image)

`[code](./example)`

```text
[fenced](./example)
```

<a href="./raw">Raw</a>
"#;
        let html = render(input);
        assert!(html.contains("href=\"https://example.com\""));
        assert!(html.contains("href=\"./done.html\""));
        assert!(html.contains("href=\"#frag\""));
        assert!(html.contains("src=\"./images/p.png\""));
        assert!(html.contains("src=\"./image\""));
        assert!(html.contains("<code>[code](./example)</code>"));
        assert!(html.contains("[fenced](./example)"));
        assert!(html.contains("<a href=\"./raw\">Raw</a>"));
    }

    #[test]
    fn keeps_fragments_after_the_html_suffix() {
        assert_eq!(
            render("[a](./about?mode=all#top)"),
            "<p><a href=\"/about.html?mode=all#top\">a</a></p>\n"
        );
    }

    #[test]
    fn keeps_link_titles_after_the_rewritten_target() {
        assert_eq!(
            render("[a](./about \"Home\")"),
            "<p><a href=\"/about.html\" title=\"Home\">a</a></p>\n"
        );
    }

    #[test]
    fn leaves_directory_links_alone() {
        assert_eq!(
            render("[a](./posts/)"),
            "<p><a href=\"./posts/\">a</a></p>\n"
        );
    }

    #[test]
    fn renders_tables_and_raw_html() {
        let table = render("| a | b |\n| --- | --- |\n| 1 | 2 |");
        assert!(table.contains("<table>"));
        let raw = render("<archive count=\"3\">");
        assert!(raw.contains("<archive count=\"3\">"));
    }
}
