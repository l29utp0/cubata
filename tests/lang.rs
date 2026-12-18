use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
fn cli_lang_selects_built_in_spanish() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(
        &source,
        "index.md",
        "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
    );
    write(&source, "posts/02-10-2025-Older.md", "Old body.\n");
    write(&source, "posts/03-10-2025-New.md", "New body.\n");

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
fn cli_lang_selects_built_in_portuguese() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(
        &source,
        "index.md",
        "Welcome.\n\n<archive count=\"1\" more=\"archive\">\n",
    );
    write(&source, "posts/02-10-2025-Older.md", "Old body.\n");
    write(&source, "posts/03-10-2025-New.md", "New body.\n");

    let result = run(&source, &["--lang=pt"]);
    let output = output_of(&result);
    assert!(result.status.success(), "{output}");
    assert!(!output.contains("WARNING"), "{output}");

    let post = built(&source, "posts/03-10-2025-New.html");
    assert!(post.contains("<html lang=\"pt\">"));
    assert!(post.contains("<h4 data-cubata-generated=\"date\">3 outubro 2025</h4>"));
    assert!(post.contains(">« Anterior</a>"));
    assert!(post.contains(">Início</a>"));
    assert!(built(&source, "posts/02-10-2025-Older.html").contains(">Próximo »</a>"));

    let index = built(&source, "index.html");
    assert!(index.contains("<html lang=\"pt\">"));
    assert!(index.contains(">» mais publicações</a>"));
    assert!(built(&source, "feed.xml").contains("<language>pt</language>"));
}

#[test]
fn cli_defaults_to_english_and_accepts_en() {
    let temporary = tempfile::tempdir().unwrap();
    let source = site(temporary.path());
    write(&source, "posts/03-10-2025-New.md", "Body.\n");

    for args in [Vec::<&str>::new(), vec!["--lang=en"]] {
        let result = run(&source, &args);
        let output = output_of(&result);
        assert!(result.status.success(), "{output}");
        assert!(!output.contains("WARNING"), "{output}");

        let post = built(&source, "posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"en\">"));
        assert!(post.contains("3 October 2025"));
        assert!(post.contains(">Home</a>"));
        assert!(built(&source, "feed.xml").contains("<language>en</language>"));
    }
}

#[test]
fn cli_unknown_or_invalid_lang_warns_and_builds_english() {
    for (name, arg) in [
        ("unknown", "--lang=de"),
        ("variant", "--lang=es-MX"),
        ("invalid", "--lang=../es"),
        ("empty", "--lang="),
    ] {
        let temporary = tempfile::tempdir().unwrap();
        let source = site(temporary.path());
        write(&source, "posts/03-10-2025-New.md", "Body.\n");

        let result = run(&source, &[arg]);
        let output = output_of(&result);
        assert!(result.status.success(), "{name}: {output}");
        assert!(
            output.contains("WARNING: Unknown --lang value"),
            "{name}: {output}"
        );
        assert!(output.contains("building in English"), "{name}: {output}");

        let post = built(&source, "posts/03-10-2025-New.html");
        assert!(post.contains("<html lang=\"en\">"), "{name}");
        assert!(post.contains("3 October 2025"), "{name}");
        assert!(post.contains(">Home</a>"), "{name}");
        assert!(
            built(&source, "feed.xml").contains("<language>en</language>"),
            "{name}"
        );
    }
}
