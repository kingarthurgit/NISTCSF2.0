use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::rules::{default_ruleset, RuleSet};
use crate::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Folders the user chose to organize.
    pub roots: Vec<PathBuf>,
    /// Extra directory/file names to skip.
    #[serde(default)]
    pub excludes: Vec<String>,
    #[serde(default = "default_true")]
    pub detect_duplicates: bool,
    pub rules: RuleSet,
    #[serde(default)]
    pub onboarding_done: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            excludes: Vec::new(),
            detect_duplicates: true,
            rules: default_ruleset(),
            onboarding_done: false,
        }
    }
}

impl AppSettings {
    /// Load settings, falling back to defaults when the file doesn't
    /// exist yet or can't be parsed (a broken settings file must never
    /// brick the app).
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_corrupt_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("conf/settings.json");

        let mut s = AppSettings::default();
        s.roots.push(PathBuf::from("/home/user/Downloads"));
        s.onboarding_done = true;
        s.save(&path).unwrap();

        let loaded = AppSettings::load(&path);
        assert_eq!(loaded.roots, s.roots);
        assert!(loaded.onboarding_done);
        assert_eq!(loaded.rules.rules.len(), s.rules.rules.len());

        fs::write(&path, b"{not json").unwrap();
        let fallback = AppSettings::load(&path);
        assert!(fallback.roots.is_empty());
        assert!(!fallback.onboarding_done);
    }
}
