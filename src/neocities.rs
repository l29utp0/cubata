use std::fs;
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

/// Keep the stored API key private to the current user.
#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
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

    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let api_key = input.trim().to_string();

    if api_key.is_empty() {
        println!("Configuration cancelled.");
        return Ok(());
    }

    let config = NeocitiesConfig { api_key };

    let path = config_path().context("could not determine home directory")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&path, serde_json::to_string_pretty(&config)?)?;
    #[cfg(unix)]
    restrict_permissions(&path)?;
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn restricts_config_permissions() {
        let path = std::env::temp_dir().join(format!("cubata-config-test-{}", std::process::id()));
        fs::write(&path, "{}").unwrap();

        restrict_permissions(&path).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        let _ = fs::remove_file(&path);

        assert_eq!(mode, 0o600);
    }
}
