mod build;
mod dates;
mod html;
mod locale;
mod markdown;
mod neocities;
mod paths;
mod rss;

use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};

fn main() {
    if let Err(e) = run() {
        println!("ERROR: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut source_arg = None;
    let mut positional_only = false;
    for arg in &args {
        if !positional_only && arg == "--" {
            positional_only = true;
        } else if !positional_only && arg.starts_with('-') {
            if !matches!(
                arg.as_str(),
                "--upload-config"
                    | "--upload"
                    | "--recent"
                    | "--comments"
                    | "--no-index"
                    | "--no-archive"
                    | "--no-about"
                    | "--no-rss"
            ) && !arg.starts_with("--recent=")
                && !arg.starts_with("--lang=")
            {
                bail!("Unknown option '{arg}'.");
            }
        } else if source_arg.replace(arg).is_some() {
            bail!("Please provide exactly one cubata source path.");
        }
    }
    let flags: Vec<_> = args.iter().take_while(|arg| arg.as_str() != "--").collect();
    let has = |flag: &str| flags.iter().any(|a| a.as_str() == flag);

    if has("--upload-config") {
        if args.len() != 1 {
            bail!("--upload-config must be used on its own.");
        }
        return neocities::setup();
    }

    let upload = has("--upload");

    // --recent or --recent=N
    let recent_only = flags
        .iter()
        .any(|a| a.as_str() == "--recent" || a.starts_with("--recent="));
    // Two posts by default, so the newest post's "Anterior" link resolves inside
    // the upload set.
    let mut recent_count = 2usize;
    if let Some(arg) = flags.iter().find(|a| a.starts_with("--recent=")) {
        let value = &arg["--recent=".len()..];
        match value.parse::<usize>() {
            Ok(n) if n > 0 => recent_count = n,
            _ => println!("WARNING: Invalid --recent value '{value}', defaulting to 2."),
        }
    }

    let lang = flags
        .iter()
        .find_map(|arg| arg.strip_prefix("--lang="))
        .map(str::to_string);

    let Some(source_arg) = source_arg else {
        println!("Oops! Please provide a path to your cubata source.");
        println!("       cubata --upload-config");
        bail!("A cubata source path is required.");
    };

    let source: PathBuf = fs::canonicalize(source_arg)
        .with_context(|| format!("the provided path '{source_arg}' is invalid"))?;
    if !source.is_dir() {
        println!("Oops! The provided path is invalid or not a directory.");
        bail!("The cubata source must be a directory.");
    }

    println!("Going to work on: '{}'!", source.display());

    let opts = build::Options {
        source,
        recent_count,
        include_index: !has("--no-index"),
        include_archive: !has("--no-archive"),
        include_about: !has("--no-about"),
        include_rss: !has("--no-rss"),
        include_comments: has("--comments"),
        lang,
    };

    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(build_once(&opts, upload, recent_only))
}

async fn build_once(opts: &build::Options, upload: bool, recent_only: bool) -> Result<()> {
    if upload && !neocities::has_api_key() {
        println!("WARNING: No Neocities API key configured. Use --upload-config to set it up.");
        bail!("Cannot upload without a Neocities API key.");
    }

    let output = build::process_zone(opts)?;

    if upload {
        neocities::upload_build(&output, recent_only).await?;
    } else {
        println!(
            "\nTo automatically upload to Neocities, use: cubata {} --upload",
            opts.source.display()
        );
        println!(
            "To upload the newest post(s), images used by selected pages, index/archive/about/RSS, and comments.js when --comments is used, add: --recent[=N] (default 2)"
        );
        println!(
            "  (add --no-index, --no-archive, --no-about, and/or --no-rss to leave those out)"
        );
        println!("To configure your API key, use: cubata --upload-config");
    }
    Ok(())
}
