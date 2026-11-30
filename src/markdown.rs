use std::sync::OnceLock;

use regex::Regex;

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

    comrak::markdown_to_html(markdown, &options)
}

/// ProcessMarkdownLinks: "./foo" / "../foo" link targets become "/foo.html"
pub fn rewrite_relative_links(markdown: &str) -> String {
    static LINK_RE: OnceLock<Regex> = OnceLock::new();
    let re = LINK_RE.get_or_init(|| Regex::new(r"(\(\.\/|\(\.\.\/)([^)]*)\)").unwrap());

    let mut out = markdown.to_string();
    for caps in re.captures_iter(markdown) {
        let whole = caps.get(0).unwrap().as_str();
        let target = caps.get(2).unwrap().as_str();

        // Separate an optional link title from the destination.
        let (destination, title) = match target.find(char::is_whitespace) {
            Some(at) => (&target[..at], &target[at..]),
            None => (target, ""),
        };

        // Leave files and directory links alone.
        let path = destination.split(['#', '?']).next().unwrap_or(destination);
        let last = path.rsplit('/').next().unwrap_or(path);
        if path.is_empty() || path.ends_with('/') || last.contains('.') {
            continue;
        }

        let rest = &destination[path.len()..];
        out = out.replace(whole, &format!("(/{path}.html{rest}{title})"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_relative_links_to_root_absolute() {
        assert_eq!(
            rewrite_relative_links("[a](./about) [b](../posts/x)"),
            "[a](/about.html) [b](/posts/x.html)"
        );
    }

    #[test]
    fn keeps_assets_fragments_and_html_links_untouched() {
        let input = "[a](https://example.com) [b](./done.html) [c](#frag) ![d](./images/p.png)";
        assert_eq!(rewrite_relative_links(input), input);
    }

    #[test]
    fn keeps_fragments_after_the_html_suffix() {
        assert_eq!(
            rewrite_relative_links("[a](./about#top)"),
            "[a](/about.html#top)"
        );
    }

    #[test]
    fn keeps_link_titles_after_the_rewritten_target() {
        assert_eq!(
            rewrite_relative_links("[a](./about \"Home\")"),
            "[a](/about.html \"Home\")"
        );
    }

    #[test]
    fn leaves_directory_links_alone() {
        assert_eq!(rewrite_relative_links("[a](./posts/)"), "[a](./posts/)");
    }

    #[test]
    fn renders_tables_and_raw_html() {
        let table = render("| a | b |\n| --- | --- |\n| 1 | 2 |");
        assert!(table.contains("<table>"));

        let raw = render("<archive count=\"3\">");
        assert!(raw.contains("<archive count=\"3\">"));
    }
}
