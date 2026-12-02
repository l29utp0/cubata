use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};

use crate::build::BuildOutput;
use crate::paths;

const API_BASE: &str = "https://neocities.org/api";

// ---------------------------------------------------------------- config

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct NeocitiesConfig {
    // PascalCase keeps compatibility with configs written by the .NET version.
    #[serde(rename = "ApiKey", alias = "api_key", default)]
    pub api_key: String,
}

/// Replace the config atomically without exposing a partial or public API key.
fn save_config(path: &Path, config: &NeocitiesConfig) -> Result<()> {
    let dir = path.parent().context("config has no parent directory")?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;

    // NamedTempFile creates owner-only files on Unix and removes failed writes.
    let mut temporary = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(temporary.as_file_mut(), config)?;
    temporary.as_file_mut().flush()?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).context("replacing config file")?;
    Ok(())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn config_path() -> Option<PathBuf> {
    home_dir().map(|home| home.join(".config").join("cubata").join("neocities.json"))
}

pub fn load() -> NeocitiesConfig {
    let Some(path) = config_path() else {
        return NeocitiesConfig::default();
    };
    if !path.is_file() {
        return NeocitiesConfig::default();
    }

    let json = match fs::read_to_string(&path) {
        Ok(json) => json,
        Err(e) => {
            println!("ERROR reading config: {e}");
            return NeocitiesConfig::default();
        }
    };

    match serde_json::from_str(&json) {
        Ok(config) => config,
        Err(e) => {
            println!("ERROR reading config: {e}");
            NeocitiesConfig::default()
        }
    }
}

pub fn has_api_key() -> bool {
    !load().api_key.is_empty()
}

pub fn setup() -> Result<()> {
    println!("\n=== Neocities Configuration ===");
    println!("Get your API key from: https://neocities.org/settings#api");
    println!("\nEnter your Neocities API key:");

    let input = if std::io::stdin().is_terminal() {
        rpassword::read_password()?
    } else {
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        input
    };
    let api_key = input.trim().to_string();

    if api_key.is_empty() {
        println!("Configuration cancelled.");
        return Ok(());
    }

    let config = NeocitiesConfig { api_key };

    let path = config_path().context("could not determine home directory")?;
    save_config(&path, &config)?;
    println!("Configuration saved to: {}", path.display());
    Ok(())
}

// ---------------------------------------------------------------- upload glue

pub async fn upload_build(output: &BuildOutput, recent_only: bool) -> Result<()> {
    let config = load();
    if config.api_key.is_empty() {
        println!("WARNING: No Neocities API key configured. Use --upload-config to set it up.");
        bail!("Cannot upload without a Neocities API key.");
    }

    let uploader = NeocitiesUploader::new(config.api_key)?;
    let result = if recent_only {
        uploader
            .upload(&output.build_dir, Some(&output.recent_uploads))
            .await
    } else {
        uploader.upload(&output.build_dir, None).await
    };

    result.context("Failed to upload to Neocities")
}

// ---------------------------------------------------------------- client

pub struct NeocitiesUploader {
    http: reqwest::Client,
    api_key: String,
}

impl NeocitiesUploader {
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .context("creating Neocities HTTP client")?,
            api_key: api_key.into(),
        })
    }

    /// Upload files to the live site.
    ///
    /// `relative_paths = None` walks the whole build directory. `Some(paths)` uploads only
    /// the listed site-relative paths (the `--recent` set), skipping any that are missing.
    pub async fn upload(&self, build_dir: &Path, relative_paths: Option<&[String]>) -> Result<()> {
        paths::check_site_path(build_dir, build_dir)?;
        let files: Vec<(String, PathBuf)> = match relative_paths {
            Some(paths) => {
                // Distinct asset names may differ only by case on the live site.
                let mut requested: Vec<String> = Vec::new();
                for path in paths {
                    if !requested.contains(path) {
                        requested.push(path.clone());
                    }
                }

                let mut files = Vec::new();
                for rel in requested {
                    let full = build_dir.join(&rel);
                    paths::check_site_path(build_dir, &full)?;
                    if full.is_file() {
                        files.push((rel, full));
                    } else {
                        println!("WARNING: Skipping '{rel}', not found in build output.");
                    }
                }
                files
            }
            None => {
                let mut found = Vec::new();
                collect_files(build_dir, &mut found)?;
                found
                    .into_iter()
                    .map(|path| {
                        let rel = path
                            .strip_prefix(build_dir)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        (rel, path)
                    })
                    .collect()
            }
        };

        println!(
            "Starting upload to Neocities... ({} file{})",
            files.len(),
            if files.len() == 1 { "" } else { "s" }
        );

        let mut failed = 0usize;
        for (rel, full) in files {
            match self.upload_one(build_dir, &full).await {
                Ok(()) => println!("Uploaded: {rel}"),
                Err(e) => {
                    failed += 1;
                    println!("WARNING: Failed to upload {rel}: {e:#}");
                }
            }
            // Neocities rate-limits; keep the original pacing.
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        if failed > 0 {
            println!("WARNING: {failed} file(s) failed to upload.");
            bail!("{failed} file(s) failed to upload.");
        } else {
            println!("SUCCESS: All files uploaded to Neocities!");
        }
        Ok(())
    }

    async fn upload_one(&self, build_dir: &Path, file: &Path) -> Result<()> {
        paths::check_site_path(build_dir, file)?;
        if !fs::symlink_metadata(file)?.is_file() {
            bail!("'{}' is not a regular file", file.display());
        }
        let rel = file
            .strip_prefix(build_dir)
            .with_context(|| format!("'{}' is not inside the build directory", file.display()))?
            .to_string_lossy()
            .replace('\\', "/");

        // Field names are sent without encoding to preserve Neocities paths.
        if rel.contains('"') || rel.chars().any(char::is_control) {
            bail!("unsafe upload filename");
        }

        let bytes = tokio::fs::read(file)
            .await
            .with_context(|| format!("reading {}", file.display()))?;

        // Match curl's `-F 'path=@file'`: name carries the site path,
        // filename carries only the basename.
        let basename = Path::new(&rel)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| rel.clone());

        let part = Part::bytes(bytes).file_name(basename);

        // reqwest percent-encodes multipart field names by default, which turns
        // `posts/x.html` into `name*=utf-8''posts%2Fx.html`. Neocities doesn't
        // parse that form, so it falls back to the `filename` (the basename) and
        // uploads everything to the site root. Send the raw path instead.
        let response = self
            .http
            .post(format!("{API_BASE}/upload"))
            .bearer_auth(&self.api_key)
            .multipart(Form::new().percent_encode_noop().part(rel, part))
            .send()
            .await
            .context("POST /api/upload")?;

        ensure_success(response, "upload").await
    }
}

/// Neocities signals failure in the body (`{"result":"error","errors":[...]}`), not
/// only via HTTP status — sometimes alongside a 4xx. Check both.
async fn ensure_success(response: reqwest::Response, action: &str) -> Result<()> {
    let status = response.status();
    let body: serde_json::Value = response.json().await.unwrap_or(serde_json::Value::Null);

    if status.is_success() && body.get("result").and_then(|v| v.as_str()) == Some("success") {
        return Ok(());
    }

    let errors = body
        .get("errors")
        .map(|e| e.to_string())
        .unwrap_or_else(|| body.to_string());

    bail!("{action} failed (HTTP {status}): {errors}")
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    paths::check_site_path(dir, dir)?;
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        let hidden = path
            .file_name()
            .map(|name| name.to_string_lossy().starts_with('.'))
            .unwrap_or(false);
        if hidden {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            println!("WARNING: Skipping symbolic link '{}'.", path.display());
        } else if kind.is_dir() {
            collect_files(&path, out)?;
        } else if kind.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_replaces_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config/neocities.json");
        for key in ["first", "replacement"] {
            save_config(
                &path,
                &NeocitiesConfig {
                    api_key: key.into(),
                },
            )
            .unwrap();
            let saved: NeocitiesConfig = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(saved.api_key, key);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                    0o600
                );
                assert_eq!(
                    fs::metadata(path.parent().unwrap())
                        .unwrap()
                        .permissions()
                        .mode()
                        & 0o777,
                    0o700
                );
            }
        }
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn replacement_does_not_follow_config_symlink() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("other-file");
        let path = dir.path().join("neocities.json");
        fs::write(&target, "keep this").unwrap();
        symlink(&target, &path).unwrap();
        save_config(
            &path,
            &NeocitiesConfig {
                api_key: "dummy".into(),
            },
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep this");
        assert!(!fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn failed_replacement_preserves_target_and_removes_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("neocities.json");
        fs::create_dir(&path).unwrap();
        assert!(save_config(
            &path,
            &NeocitiesConfig {
                api_key: "dummy".into()
            }
        )
        .is_err());
        assert!(path.is_dir());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
