use std::fs;
use std::path::Path;

use serde::{Deserialize, Deserializer};

use crate::paths::{self, LANG_FOLDER};

#[derive(Debug)]
pub struct Locale {
    pub tag: String,
    pub previous: String,
    pub home: String,
    pub next: String,
    pub more_posts: String,
    pub months: [String; 12],
}

impl Locale {
    pub fn english() -> Self {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        Self {
            tag: "en".to_string(),
            previous: "« Previous".to_string(),
            home: "Home".to_string(),
            next: "Next »".to_string(),
            more_posts: "» more posts".to_string(),
            months: MONTHS.map(str::to_string),
        }
    }

    pub fn spanish() -> Self {
        const MONTHS: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        Self {
            tag: "es".to_string(),
            previous: "« Anterior".to_string(),
            home: "Inicio".to_string(),
            next: "Siguiente »".to_string(),
            more_posts: "» más publicaciones".to_string(),
            months: MONTHS.map(str::to_string),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct TranslationFile {
    #[serde(default, deserialize_with = "deserialize_present_string")]
    previous: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_string")]
    home: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_string")]
    next: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_string")]
    more_posts: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_months")]
    months: Option<Vec<Option<String>>>,
}

fn deserialize_present_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(Some)
}

fn deserialize_present_months<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<Option<String>>>, D::Error>
where
    D: Deserializer<'de>,
{
    Vec::<Option<String>>::deserialize(deserializer).map(Some)
}

/// Load the locale for `--lang=<tag>`. Spanish and English are built in;
/// Spanish can be customized by `lang/es.json`. Any problem with a file rejects
/// the file as a whole and falls back to the built-in locale for the tag.
pub fn load(root: &Path, requested: Option<&str>) -> Locale {
    let Some(tag) = requested else {
        return Locale::english();
    };
    if tag == "en" {
        return Locale::english();
    }
    if !is_valid_tag(tag) {
        println!("WARNING: Invalid --lang value '{tag}'; building in English.");
        return Locale::english();
    }

    let built_in_spanish = tag == "es";
    let mut locale = if built_in_spanish {
        Locale::spanish()
    } else {
        Locale::english()
    };
    let fallback = if built_in_spanish {
        "using built-in Spanish"
    } else {
        "building in English"
    };
    let missing_fallback = if built_in_spanish {
        "built-in Spanish"
    } else {
        "English"
    };

    let path = root.join(LANG_FOLDER).join(format!("{tag}.json"));
    if let Err(error) = paths::check_site_path(root, &path) {
        println!(
            "WARNING: Could not use translation file '{}': {error:#}; {fallback}.",
            path.display(),
        );
        return locale;
    }
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if built_in_spanish && error.kind() == std::io::ErrorKind::NotFound => {
            return locale;
        }
        Err(error) => {
            println!(
                "WARNING: Could not read translation file '{}': {error}; {fallback}.",
                path.display(),
            );
            return locale;
        }
    };
    let file: TranslationFile = match serde_json::from_str(&raw) {
        Ok(file) => file,
        Err(error) => {
            println!(
                "WARNING: Could not use translation file '{}': {error}; {fallback}.",
                path.display(),
            );
            return locale;
        }
    };
    let supplied_months = file.months.as_ref().map_or(0, Vec::len);
    if supplied_months > 12 {
        println!(
            "WARNING: Could not use translation file '{}': 'Months' must have at most 12 entries; {fallback}.",
            path.display(),
        );
        return locale;
    }

    let mut missing: Vec<String> = Vec::new();
    if let Some(value) = file.previous {
        locale.previous = value;
    } else {
        missing.push("Previous".to_string());
    }
    if let Some(value) = file.home {
        locale.home = value;
    } else {
        missing.push("Home".to_string());
    }
    if let Some(value) = file.next {
        locale.next = value;
    } else {
        missing.push("Next".to_string());
    }
    if let Some(value) = file.more_posts {
        locale.more_posts = value;
    } else {
        missing.push("MorePosts".to_string());
    }
    if let Some(months) = file.months {
        for (index, month) in months.into_iter().enumerate() {
            if let Some(month) = month {
                locale.months[index] = month;
            } else {
                missing.push(format!("Months[{index}]"));
            }
        }
        for index in supplied_months..12 {
            missing.push(format!("Months[{index}]"));
        }
    } else {
        missing.push("Months".to_string());
    }

    if !missing.is_empty() {
        println!(
            "WARNING: '{}' is missing translations for {}; using {missing_fallback} for those.",
            path.display(),
            missing.join(", ")
        );
    }
    locale.tag = tag.to_string();
    locale
}

fn is_valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
