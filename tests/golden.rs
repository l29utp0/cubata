use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use lol_html::{element, rewrite_str, RewriteStrSettings};
use regex::{Captures, Regex};
use time::{format_description::well_known::Rfc2822, OffsetDateTime};

fn copy_fixture(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_fixture(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn read_output(root: &Path, dir: &Path, files: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            read_output(root, &path, files);
        } else {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            let contents = fs::read(&path).unwrap();
            files.insert(relative.clone(), snapshot_contents(&relative, &contents));
        }
    }
}

fn snapshot_contents(path: &str, contents: &[u8]) -> String {
    match std::str::from_utf8(contents) {
        Ok(text) => normalize(path, &text.replace("\r\n", "\n")),
        Err(_) => {
            let hex: String = contents.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("<binary: {} bytes>\n{hex}\n", contents.len())
        }
    }
}

// Attribute order is unspecified by scraper. Leave text, comments, element
// order, and whitespace (including pre/textarea contents) intact.
fn normalize_html(html: &str) -> String {
    let settings = RewriteStrSettings::new().append_element_content_handler(element!("*", |el| {
        let mut attributes: Vec<_> = el
            .attributes()
            .iter()
            .map(|attribute| (attribute.name(), attribute.value()))
            .collect();
        attributes.sort();
        for (name, _) in &attributes {
            el.remove_attribute(name);
        }
        for (name, value) in attributes {
            el.set_attribute(&name, &value)?;
        }
        Ok(())
    }));
    rewrite_str(html, settings).expect("fixture HTML can be normalized")
}

fn normalize(path: &str, contents: &str) -> String {
    if path.ends_with(".html") {
        return normalize_html(contents);
    }
    if path == "feed.xml" {
        // Validate first: canonicalization must not repair broken CDATA/XML.
        roxmltree::Document::parse(contents).expect("feed must be well-formed XML");
        static BUILD_DATE: OnceLock<Regex> = OnceLock::new();
        static CDATA_DESCRIPTION: OnceLock<Regex> = OnceLock::new();
        let build_date = BUILD_DATE
            .get_or_init(|| Regex::new(r"<lastBuildDate>([^<]+)</lastBuildDate>").unwrap());
        let captures = build_date
            .captures(contents)
            .expect("feed has a build date");
        OffsetDateTime::parse(&captures[1], &Rfc2822).expect("feed build date is RFC 2822");
        let contents = build_date.replace(contents, "<lastBuildDate>BUILD_TIME</lastBuildDate>");
        let cdata = CDATA_DESCRIPTION.get_or_init(|| {
            Regex::new(r"(?s)<description><!\[CDATA\[(.*?)\]\]></description>").unwrap()
        });
        return cdata
            .replace_all(&contents, |captures: &Captures<'_>| {
                // Join adjacent CDATA sections before normalizing HTML: a
                // literal ]]> can split an element or attribute across sections.
                let html = captures[1].replace("]]><![CDATA[", "");
                let html = normalize_html(&html).replace("]]>", "]]]]><![CDATA[>");
                format!("<description><![CDATA[{html}]]></description>")
            })
            .into_owned();
    }
    contents.to_string()
}

fn fixture_output(name: &str) -> String {
    let temporary = tempfile::tempdir().unwrap();
    let source = temporary.path().join("site");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy_fixture(&fixture, &source);

    let result = Command::new(env!("CARGO_BIN_EXE_cubata"))
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "build failed:\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );

    let built = temporary.path().join("site-built");
    let mut files = BTreeMap::new();
    read_output(&built, &built, &mut files);
    let mut output = String::new();
    for (path, contents) in files {
        output.push_str(&format!("=== {path} ===\n{contents}"));
        if !output.ends_with('\n') {
            output.push('\n');
        }
    }
    output
}

#[test]
fn builds_the_expected_site() {
    insta::assert_snapshot!("basic_site", fixture_output("site"));
}

#[test]
fn builds_without_optional_files() {
    insta::assert_snapshot!("minimal_site", fixture_output("minimal"));
}

#[test]
fn handles_awkward_post_inputs() {
    insta::assert_snapshot!("edge_cases", fixture_output("edge-cases"));
}

#[test]
fn normalization_keeps_meaningful_html_differences() {
    assert_eq!(
        normalize_html("<a href=\"/about\" class=\"nav\">About</a>"),
        normalize_html("<a class=\"nav\" href=\"/about\">About</a>")
    );
    assert_ne!(
        normalize_html("<a href=\"/about\">About</a>"),
        normalize_html("<a href=\"/wrong\">About</a>")
    );
    assert_ne!(
        normalize_html("<pre>  code\n</pre>"),
        normalize_html("<pre>code\n</pre>")
    );
    assert_ne!(
        normalize_html("<p>First</p><p>Second</p>"),
        normalize_html("<p>Second</p><p>First</p>")
    );
}

#[test]
fn normalizes_html_across_split_cdata_sections() {
    let date = "<lastBuildDate>Thu, 02 Jan 2025 00:00:00 +0000</lastBuildDate>";
    let a = format!(
        "<rss>{date}{}</rss>",
        r#"<description><![CDATA[<p title="]]]]><![CDATA[>" class="edge">Value</p>]]></description>"#
    );
    let b = format!(
        "<rss>{date}{}</rss>",
        r#"<description><![CDATA[<p class="edge" title="]]]]><![CDATA[>">Value</p>]]></description>"#
    );
    let normalized = normalize("feed.xml", &a);
    assert_eq!(normalized, normalize("feed.xml", &b));
    assert!(normalized.contains("]]]]><![CDATA[>"));
    assert!(normalized.contains("Value</p>"));
}

#[test]
#[should_panic(expected = "feed must be well-formed XML")]
fn rejects_unescaped_cdata_terminators() {
    let feed = concat!(
        "<rss><lastBuildDate>Thu, 02 Jan 2025 00:00:00 +0000</lastBuildDate>",
        r#"<description><![CDATA[<p title="]]>">Value</p>]]></description></rss>"#,
    );
    normalize("feed.xml", feed);
}
