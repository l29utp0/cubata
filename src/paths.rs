use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};

/// Check the root and every existing component beneath it without following links.
/// Missing components are allowed so callers can validate output paths before creation.
pub fn check_site_path(root: &Path, path: &Path) -> Result<()> {
    let relative = path
        .strip_prefix(root)
        .context("path is outside the site directory")?;
    let mut current = root.to_path_buf();
    check_not_symlink(&current)?;
    for component in relative.components() {
        let Component::Normal(name) = component else {
            bail!("unsafe site path '{}'", path.display());
        };
        current.push(name);
        check_not_symlink(&current)?;
    }
    Ok(())
}

fn check_not_symlink(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            bail!(
                "symbolic links are not allowed in site paths: '{}'",
                path.display()
            );
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("checking {}", path.display())),
    }
}

pub const HEADER_FILENAME: &str = "header";
pub const FOOTER_FILENAME: &str = "footer";
pub const INDEX_FILENAME: &str = "index";
pub const POSTS_FOLDER: &str = "posts";
pub const IMAGES_FOLDER: &str = "images";
pub const STYLE_FOLDER: &str = "style";
pub const LANG_FOLDER: &str = "lang";
pub const STYLE_FILENAME: &str = "style.css";
pub const FAVICON_ICO: &str = "favicon.ico";
pub const FAVICON_PNG: &str = "favicon.png";
pub const RSS_FEED_FILE: &str = "feed.xml";
pub const COMMENTS_FILENAME: &str = "comments.js";

pub fn extract_post_filename(name_no_ext: &str) -> String {
    match name_no_ext.split_once('_') {
        Some((head, _)) => format!("{head}.html"),
        None => format!("{name_no_ext}.html"),
    }
}

pub fn root_page_filename(stem: &str) -> String {
    let base = stem.split('_').next().unwrap_or(stem);
    if [INDEX_FILENAME, "archive", "about"]
        .iter()
        .any(|name| base.eq_ignore_ascii_case(name))
    {
        format!("{}.html", base.to_ascii_lowercase())
    } else {
        extract_post_filename(stem)
    }
}

/// Encode one filename as a URL path segment, preserving only unreserved bytes.
pub fn url_path_segment(filename: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::new();
    for byte in filename.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
    encoded
}

pub fn extract_title(name_no_date: &str) -> String {
    if name_no_date.contains('_') {
        let parts: Vec<&str> = name_no_date.split('_').collect();
        if parts.len() > 1 && parts[1] != "None" {
            return parts[1].to_string();
        }
        title_case(&parts[0].replace('-', " "))
    } else {
        title_case(&name_no_date.replace('-', " "))
    }
}

/// Approximation of CultureInfo.TextInfo.ToTitleCase: capitalise the first letter of
/// each space-delimited word, leave the rest untouched (so ALLCAPS words survive).
pub fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_word_start = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            at_word_start = true;
            out.push(ch);
        } else if at_word_start {
            out.extend(ch.to_uppercase());
            at_word_start = false;
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn replace_relative_paths(content: &str, is_root: bool) -> String {
    if is_root {
        content.replace("\"../", "\"./")
    } else {
        content.replace("\"./", "\"../")
    }
}

pub fn extension_of(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .unwrap_or_default()
}

pub fn is_valid_file_type(path: &std::path::Path) -> bool {
    matches!(
        extension_of(path).as_str(),
        ".htm" | ".html" | ".htmls" | ".md" | ".txt"
    )
}

pub fn file_exists(files: &[PathBuf], name: &str) -> bool {
    files.iter().any(|file| {
        if !is_valid_file_type(file) {
            return false;
        }
        let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
            return false;
        };
        let stem = stem.to_ascii_lowercase();
        stem == name || stem.split('_').next() == Some(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn output_names_truncate_at_underscore() {
        assert_eq!(
            extract_post_filename("03-10-2025-Hello-World"),
            "03-10-2025-Hello-World.html"
        );
        assert_eq!(
            extract_post_filename("03-10-2025_hello-world"),
            "03-10-2025.html"
        );
        assert_eq!(extract_post_filename("archive"), "archive.html");
    }

    #[test]
    fn titles_come_from_filenames() {
        assert_eq!(extract_title("about-me"), "About Me");
        assert_eq!(extract_title("ALLCAPS words"), "ALLCAPS Words");
        assert_eq!(extract_title("hello_My Exact Title"), "My Exact Title");
        assert_eq!(extract_title("hello_None"), "Hello");
    }

    #[test]
    fn relative_paths_flip_by_depth() {
        assert_eq!(
            replace_relative_paths(r#"<a href="../x">"#, true),
            r#"<a href="./x">"#
        );
        assert_eq!(
            replace_relative_paths(r#"<a href="./x">"#, false),
            r#"<a href="../x">"#
        );
    }

    #[test]
    fn recognises_supported_files_and_index_names() {
        assert!(is_valid_file_type(Path::new("page.HTML")));
        assert!(is_valid_file_type(Path::new("post.md")));
        assert!(!is_valid_file_type(Path::new("photo.png")));

        let files = vec![PathBuf::from("index_2025.md")];
        assert!(file_exists(&files, "index"));
    }
}
