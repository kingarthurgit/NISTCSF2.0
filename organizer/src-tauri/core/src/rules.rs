use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::scanner::FileEntry;
use crate::{Error, Result};

/// Optional date-based subfolders appended to a rule's destination,
/// e.g. `Documents/2026` or `Documents/2026/03 - March`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DateScheme {
    #[default]
    None,
    Year,
    YearMonth,
}

/// All specified conditions must match (AND semantics).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Matcher {
    /// Lowercase extensions without dots, e.g. ["pdf", "docx"].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Vec<String>>,
    /// Case-insensitive regex tested against the file name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_regex: Option<String>,
    /// Only match files not modified in the last N days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_than_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Lower number wins when several rules match.
    pub priority: i32,
    pub matcher: Matcher,
    /// Destination folder relative to `<scan root>/Organized`,
    /// e.g. "Documents/Finance".
    pub destination: String,
    /// Whether the global date scheme appends subfolders for this rule.
    #[serde(default)]
    pub date_subfolders: bool,
    /// Human-readable explanation shown in the plan review table.
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub date_scheme: DateScheme,
}

/// A rule with its regex pre-compiled, ready for matching.
pub(crate) struct CompiledRule<'a> {
    pub rule: &'a Rule,
    regex: Option<Regex>,
}

impl RuleSet {
    /// Compile enabled rules, sorted by priority (lower first).
    pub(crate) fn compile(&self) -> Result<Vec<CompiledRule<'_>>> {
        let mut compiled: Vec<CompiledRule> = self
            .rules
            .iter()
            .filter(|r| r.enabled)
            .map(|rule| {
                let regex = match &rule.matcher.name_regex {
                    Some(pattern) => Some(
                        Regex::new(&format!("(?i){pattern}")).map_err(|source| Error::Regex {
                            pattern: pattern.clone(),
                            source,
                        })?,
                    ),
                    None => None,
                };
                Ok(CompiledRule { rule, regex })
            })
            .collect::<Result<_>>()?;
        compiled.sort_by_key(|c| c.rule.priority);
        Ok(compiled)
    }
}

impl CompiledRule<'_> {
    pub(crate) fn matches(&self, file: &FileEntry, now: DateTime<Utc>) -> bool {
        let m = &self.rule.matcher;
        if m.extensions.is_none() && m.name_regex.is_none() && m.older_than_days.is_none() {
            return false; // an empty matcher would swallow everything
        }
        if let Some(exts) = &m.extensions {
            if !exts.iter().any(|e| e == &file.extension) {
                return false;
            }
        }
        if let Some(re) = &self.regex {
            if !re.is_match(&file.file_name) {
                return false;
            }
        }
        if let Some(days) = m.older_than_days {
            let age = now.signed_duration_since(file.modified);
            if age.num_days() < days as i64 {
                return false;
            }
        }
        true
    }
}

fn rule(
    id: &str,
    name: &str,
    priority: i32,
    matcher: Matcher,
    destination: &str,
    date_subfolders: bool,
    reason: &str,
) -> Rule {
    Rule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        priority,
        matcher,
        destination: destination.into(),
        date_subfolders,
        reason: reason.into(),
    }
}

fn exts(list: &[&str]) -> Option<Vec<String>> {
    Some(list.iter().map(|s| s.to_string()).collect())
}

/// The built-in ruleset. Rules are data: users can toggle, reprioritize,
/// or edit them in Settings without code changes.
pub fn default_ruleset() -> RuleSet {
    let rules = vec![
        rule(
            "screenshots",
            "Screenshots",
            10,
            Matcher {
                extensions: exts(&["png", "jpg", "jpeg", "bmp", "webp"]),
                name_regex: Some(r"screen\s?(shot|cap|clip)|capture d.écran".into()),
                older_than_days: None,
            },
            "Pictures/Screenshots",
            false,
            "Screenshot image",
        ),
        rule(
            "finance",
            "Finance documents",
            11,
            Matcher {
                extensions: exts(&["pdf", "doc", "docx", "xls", "xlsx", "csv", "txt"]),
                name_regex: Some(r"invoice|receipt|statement|facture|quittung".into()),
                older_than_days: None,
            },
            "Documents/Finance",
            true,
            "Invoice / receipt / statement",
        ),
        rule(
            "cv",
            "CVs & resumes",
            12,
            Matcher {
                extensions: exts(&["pdf", "doc", "docx", "rtf", "odt"]),
                // \b won't do: "_" counts as a word character, and file
                // names like John_Resume.docx are the common case.
                name_regex: Some(r"(?:^|[^a-zA-Z])(cv|resume|résumé|lebenslauf)(?:[^a-zA-Z]|$)".into()),
                older_than_days: None,
            },
            "Documents/Personal",
            false,
            "CV / resume",
        ),
        rule(
            "old-installers",
            "Old installers & archives",
            20,
            Matcher {
                extensions: exts(&["exe", "msi", "msix", "appx", "zip", "rar", "7z", "iso"]),
                name_regex: None,
                older_than_days: Some(180),
            },
            "_Archive/Old Downloads",
            false,
            "Installer/archive untouched for 6+ months",
        ),
        rule(
            "installers",
            "Installers",
            30,
            Matcher {
                extensions: exts(&["exe", "msi", "msix", "appx", "apk"]),
                name_regex: None,
                older_than_days: None,
            },
            "Installers",
            false,
            "Program installer",
        ),
        rule(
            "archives",
            "Archives",
            31,
            Matcher {
                extensions: exts(&["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso"]),
                name_regex: None,
                older_than_days: None,
            },
            "Archives",
            false,
            "Compressed archive",
        ),
        rule(
            "documents",
            "Documents",
            40,
            Matcher {
                extensions: exts(&[
                    "pdf", "doc", "docx", "txt", "rtf", "odt", "xls", "xlsx", "ods", "csv",
                    "ppt", "pptx", "odp", "md", "epub",
                ]),
                name_regex: None,
                older_than_days: None,
            },
            "Documents",
            true,
            "Document",
        ),
        rule(
            "pictures",
            "Pictures",
            41,
            Matcher {
                extensions: exts(&[
                    "jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff",
                    "svg", "raw", "cr2", "nef", "arw",
                ]),
                name_regex: None,
                older_than_days: None,
            },
            "Pictures",
            true,
            "Image",
        ),
        rule(
            "videos",
            "Videos",
            42,
            Matcher {
                extensions: exts(&["mp4", "mov", "avi", "mkv", "wmv", "webm", "m4v", "mpg", "mpeg"]),
                name_regex: None,
                older_than_days: None,
            },
            "Videos",
            true,
            "Video",
        ),
        rule(
            "music",
            "Music & audio",
            43,
            Matcher {
                extensions: exts(&["mp3", "wav", "flac", "m4a", "aac", "ogg", "wma", "opus"]),
                name_regex: None,
                older_than_days: None,
            },
            "Music",
            false,
            "Audio file",
        ),
        rule(
            "fonts",
            "Fonts",
            44,
            Matcher {
                extensions: exts(&["ttf", "otf", "woff", "woff2"]),
                name_regex: None,
                older_than_days: None,
            },
            "Fonts",
            false,
            "Font file",
        ),
    ];
    RuleSet {
        rules,
        date_scheme: DateScheme::Year,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use std::path::PathBuf;

    fn entry(name: &str, days_old: i64) -> FileEntry {
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        FileEntry {
            path: PathBuf::from(name),
            root: PathBuf::from("."),
            file_name: name.into(),
            extension: if name.contains('.') { ext } else { String::new() },
            size: 100,
            modified: Utc::now() - Duration::days(days_old),
        }
    }

    fn first_match<'a>(rs: &'a RuleSet, file: &FileEntry) -> Option<&'a Rule> {
        let compiled = rs.compile().unwrap();
        let now = Utc::now();
        compiled.iter().find(|c| c.matches(file, now)).map(|c| c.rule)
    }

    #[test]
    fn extension_maps_to_category() {
        let rs = default_ruleset();
        assert_eq!(first_match(&rs, &entry("report.PDF", 1)).unwrap().id, "documents");
        assert_eq!(first_match(&rs, &entry("song.mp3", 1)).unwrap().id, "music");
        assert_eq!(first_match(&rs, &entry("holiday.jpg", 1)).unwrap().id, "pictures");
        assert!(first_match(&rs, &entry("mystery.xyz", 1)).is_none());
        assert!(first_match(&rs, &entry("no_extension", 1)).is_none());
    }

    #[test]
    fn name_patterns_beat_generic_categories() {
        let rs = default_ruleset();
        assert_eq!(
            first_match(&rs, &entry("Screenshot 2026-01-03.png", 1)).unwrap().id,
            "screenshots"
        );
        assert_eq!(
            first_match(&rs, &entry("Invoice-0042.pdf", 1)).unwrap().id,
            "finance"
        );
        assert_eq!(
            first_match(&rs, &entry("John_Resume.docx", 1)).unwrap().id,
            "cv"
        );
        // "cvs_pharmacy.pdf" must not hit the cv rule (word boundary)
        assert_eq!(
            first_match(&rs, &entry("cvs_pharmacy_receipt.pdf", 1)).unwrap().id,
            "finance"
        );
    }

    #[test]
    fn old_installers_outrank_fresh_category() {
        let rs = default_ruleset();
        assert_eq!(first_match(&rs, &entry("setup.exe", 10)).unwrap().id, "installers");
        assert_eq!(
            first_match(&rs, &entry("setup.exe", 200)).unwrap().id,
            "old-installers"
        );
    }

    #[test]
    fn disabled_rules_do_not_match() {
        let mut rs = default_ruleset();
        for r in &mut rs.rules {
            if r.id == "documents" {
                r.enabled = false;
            }
        }
        assert!(first_match(&rs, &entry("report.pdf", 1)).is_none());
    }

    #[test]
    fn empty_matcher_matches_nothing() {
        let rs = RuleSet {
            rules: vec![rule(
                "catchall",
                "Bad rule",
                1,
                Matcher::default(),
                "Junk",
                false,
                "",
            )],
            date_scheme: DateScheme::None,
        };
        assert!(first_match(&rs, &entry("anything.txt", 1)).is_none());
    }
}
