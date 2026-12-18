use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PT_LOCALE: &str = r#"{
  "Previous": "« Anterior",
  "Home": "Início",
  "Next": "Próximo »",
  "MorePosts": "» mais publicações",
  "Months": ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"]
}"#;

const ES_LOCALE: &str = r#"{
  "Previous": "« Anterior",
  "Home": "Inicio",
  "Next": "Siguiente »",
  "MorePosts": "» más publicaciones",
  "Months": ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"]
}"#;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn site(root: &Path) -> PathBuf {
    let source = root.join("site");
    write(&source, "index.md", "Welcome.\n");
    write(
        &source,
        "header.md",
        "<nav id=\"site-nav\"><a href=\"./index.html\">Home</a></nav>\n",
    );
    write(
        &source,
        "footer.md",
        "<rss-title>Test Site</rss-title>\n\
         <rss-description>Notes</rss-description>\n\
         <rss-link>https://example.com/</rss-link>\n",
    );
    write(&source, "style/style.css", "body { margin: 0; }\n");
    write(&source, "images/favicon.ico", "icon");
    source
}

fn run(source: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cubata"))
        .arg(source)
        .args(args)
        .output()
        .unwrap()
}

fn built(source: &Path, rel: &str) -> String {
    fs::read_to_string(source.parent().unwrap().join("site-built").join(rel)).unwrap()
}

fn output_of(result: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    )
}

#[test]
fn cli_lang_selects_a_site_supplied_translation() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(
        &source,
        "index.md",
        "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
    );
    write(&source, "posts/02-10-2025-Older.md", "Old body.\n");
    write(&source, "posts/03-10-2025-New.md", "New body.\n");
    write(&source, "lang/pt.json", PT_LOCALE);

    let result = run(&source, &["--lang=pt"]);
    assert!(result.status.success(), "{}", output_of(&result));

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"pt\">"));
    assert!(post.contains("<h4 data-cubata-generated=\"date\">3 outubro 2025</h4>"));
    assert!(post.contains(">« Anterior</a>"));
    assert!(post.contains(">Início</a>"));
    assert!(!post.contains("« Previous"));

    let index = built(&source, "index.html");
    assert!(index.contains("<html lang=\"pt\">"));
    assert!(index.contains(">» mais publicações</a>"));
    assert!(built(&source, "feed.xml").contains("<language>pt</language>"));
}

#[test]
fn cli_lang_en_is_built_in_and_never_consults_a_file() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(&source, "posts/03-10-2025-New.md", "Body.\n");
    write(&source, "lang/en.json", r#"{"Home": "Lar"}"#);

    let result = run(&source, &["--lang=en"]);
    assert!(result.status.success(), "{}", output_of(&result));

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"en\">"));
    assert!(post.contains("3 October 2025"));
    assert!(post.contains(">Home</a>"));
    assert!(!post.contains("Lar"));
    assert!(!output_of(&result).contains("WARNING"));
}

#[test]
fn cli_spanish_translation_file_supplies_generated_text() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(
        &source,
        "index.md",
        "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
    );
    write(&source, "posts/02-10-2025-Older.md", "Old body.\n");
    write(&source, "posts/03-10-2025-New.md", "New body.\n");
    write(&source, "lang/es.json", ES_LOCALE);

    let result = run(&source, &["--lang=es"]);
    let output = output_of(&result);
    assert!(result.status.success(), "{output}");
    assert!(!output.contains("WARNING"), "{output}");

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"es\">"));
    assert!(post.contains("<h4 data-cubata-generated=\"date\">3 octubre 2025</h4>"));
    assert!(post.contains(">« Anterior</a>"));
    assert!(post.contains(">Inicio</a>"));
    assert!(built(&source, "posts/02-10-2025-Older.html").contains(">Siguiente »</a>"));

    let index = built(&source, "index.html");
    assert!(index.contains("<html lang=\"es\">"));
    assert!(index.contains(">» más publicaciones</a>"));
    assert!(built(&source, "feed.xml").contains("<language>es</language>"));
}

#[test]
fn cli_missing_spanish_entries_use_english_and_keep_the_tag() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(
        &source,
        "index.md",
        "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
    );
    write(&source, "posts/02-10-2025-Older.md", "Old body.\n");
    write(&source, "posts/03-10-2025-New.md", "New body.\n");
    write(
        &source,
        "lang/es.json",
        r#"{"Home": "Principal", "Months": ["enero"]}"#,
    );

    let result = run(&source, &["--lang=es"]);
    let output = output_of(&result);
    assert!(result.status.success(), "{output}");
    assert!(output.contains("WARNING"), "{output}");
    assert!(output.contains("using English for those"), "{output}");

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"es\">"));
    assert!(post.contains(">Principal</a>"));
    assert!(post.contains(">« Previous</a>"));
    assert!(post.contains("3 October 2025"));
    assert!(!post.contains("octubre"));

    let index = built(&source, "index.html");
    assert!(index.contains(">» more posts</a>"));
    assert!(built(&source, "feed.xml").contains("<language>es</language>"));
}

#[test]
fn cli_invalid_spanish_translation_file_falls_back_to_english() {
    for (name, contents) in [
        ("syntax", Some("{")),
        (
            "unknown-key",
            Some(r#"{"Home": "Principal", "Greeting": "Hola"}"#),
        ),
        ("wrong-shape", Some(r#"{"Home": 7}"#)),
        ("missing-file", None),
    ] {
        let temporary = tempfile::tempdir().unwrap();
        let source = site(temporary.path());
        write(&source, "posts/03-10-2025-New.md", "Body.\n");
        if let Some(contents) = contents {
            write(&source, "lang/es.json", contents);
        }

        let result = run(&source, &["--lang=es"]);
        let output = output_of(&result);
        assert!(result.status.success(), "{name}: {output}");
        assert!(output.contains("WARNING"), "{name}: {output}");
        assert!(output.contains("building in English"), "{name}: {output}");

        let post = built(&source, "posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"en\">"), "{name}");
        assert!(post.contains("3 October 2025"), "{name}");
        assert!(post.contains(">Home</a>"), "{name}");
        assert!(!post.contains("Principal"), "{name}");
        assert!(
            built(&source, "feed.xml").contains("<language>en</language>"),
            "{name}"
        );
    }
}

#[test]
fn cli_invalid_translation_file_warns_and_falls_back_to_english() {
    for (name, contents, lang) in [
        (
            "unknown-key",
            Some(r#"{"Home": "Lar", "Greeting": "Olá"}"#),
            "xx",
        ),
        ("syntax", Some("{"), "xx"),
        ("missing-file", None, "xx"),
        ("invalid-tag", None, "../xx"),
    ] {
        let temporary = tempfile::tempdir().unwrap();
        let source = site(temporary.path());
        write(&source, "posts/03-10-2025-New.md", "Body.\n");
        if let Some(contents) = contents {
            write(&source, "lang/xx.json", contents);
        }

        let result = run(&source, &[&format!("--lang={lang}")]);
        let output = output_of(&result);
        assert!(result.status.success(), "{name}: {output}");
        assert!(output.contains("WARNING"), "{name}: {output}");
        assert!(output.contains("building in English"), "{name}: {output}");

        let post = built(&source, "posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"en\">"), "{name}");
        assert!(post.contains("3 October 2025"), "{name}");
        assert!(
            post.contains("<a class=\"home\" href=\"../index.html\">Home</a>"),
            "{name}"
        );
        assert!(!post.contains("Lar"), "{name}");
        assert!(
            built(&source, "feed.xml").contains("<language>en</language>"),
            "{name}"
        );
    }
}

#[test]
fn cli_missing_locale_entries_warn_and_keep_the_tag() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(&source, "posts/03-10-2025-New.md", "Body.\n");
    write(&source, "lang/xx.json", r#"{"Home": "Lar"}"#);

    let result = run(&source, &["--lang=xx"]);
    let output = output_of(&result);
    assert!(result.status.success(), "{output}");
    assert!(output.contains("WARNING"), "{output}");
    assert!(output.contains("Previous"), "{output}");
    assert!(output.contains("Months"), "{output}");

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"xx\">"));
    assert!(post.contains(">Lar</a>"));
    assert!(post.contains("3 October 2025"));
    assert!(built(&source, "feed.xml").contains("<language>xx</language>"));
}
