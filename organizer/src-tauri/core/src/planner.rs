use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};

use crate::rules::{DateScheme, RuleSet};
use crate::scanner::ScanResult;
use crate::Result;

/// Everything the app organizes lands under this folder inside each
/// scanned root, so nothing ever leaves a folder the user picked.
pub const ORGANIZED_DIR: &str = "Organized";
pub const DUPLICATES_DIR: &str = "_Duplicates";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Category,
    Duplicate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedMove {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub rule_id: String,
    pub rule_name: String,
    pub reason: String,
    pub size: u64,
    pub kind: MoveKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryCount {
    pub rule_id: String,
    pub rule_name: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanSummary {
    pub files_scanned: u64,
    pub bytes_scanned: u64,
    pub files_to_move: u64,
    pub bytes_to_move: u64,
    pub duplicate_files: u64,
    pub duplicate_wasted_bytes: u64,
    /// 0 (tidy) .. 100 (chaos): share of scanned files that are loose
    /// plus the share of bytes wasted on duplicates.
    pub clutter_score: u8,
    pub by_category: Vec<CategoryCount>,
    pub scan_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovePlan {
    pub id: String,
    pub created_at: DateTime<Utc>,
    pub moves: Vec<PlannedMove>,
    pub summary: PlanSummary,
}

/// Turn a scan into a concrete, reviewable move plan. Pure function:
/// touches nothing on disk.
pub fn build_plan(scan: &ScanResult, rules: &RuleSet) -> Result<MovePlan> {
    let compiled = rules.compile()?;
    let now = Utc::now();

    let mut moves: Vec<PlannedMove> = Vec::new();
    let mut consumed: HashSet<&Path> = HashSet::new();
    // Destinations already promised in this plan, for collision suffixes.
    let mut taken: HashSet<PathBuf> = HashSet::new();
    let mut duplicate_wasted_bytes: u64 = 0;

    let entry_by_path: HashMap<&Path, &crate::scanner::FileEntry> =
        scan.files.iter().map(|f| (f.path.as_path(), f)).collect();

    // Duplicates first: keep the oldest copy where it is, move the rest.
    for group in &scan.duplicate_groups {
        for path in group.paths.iter().skip(1) {
            let Some(entry) = entry_by_path.get(path.as_path()) else {
                continue;
            };
            if already_organized(&entry.root, path) {
                continue;
            }
            let dest_dir = entry.root.join(ORGANIZED_DIR).join(DUPLICATES_DIR);
            let destination = unique_destination(&dest_dir, &entry.file_name, &mut taken);
            duplicate_wasted_bytes += entry.size;
            consumed.insert(path.as_path());
            moves.push(PlannedMove {
                source: path.clone(),
                destination,
                rule_id: "duplicates".into(),
                rule_name: "Duplicates".into(),
                reason: format!(
                    "Exact copy of {}",
                    group.paths[0].file_name().unwrap_or_default().to_string_lossy()
                ),
                size: entry.size,
                kind: MoveKind::Duplicate,
            });
        }
    }

    // Then category rules for everything not consumed by duplicate handling.
    for entry in &scan.files {
        if consumed.contains(entry.path.as_path()) || already_organized(&entry.root, &entry.path) {
            continue;
        }
        let Some(matched) = compiled.iter().find(|c| c.matches(entry, now)) else {
            continue;
        };
        let rule = matched.rule;
        let mut dest_dir = entry.root.join(ORGANIZED_DIR).join(&rule.destination);
        if rule.date_subfolders {
            match rules.date_scheme {
                DateScheme::None => {}
                DateScheme::Year => dest_dir = dest_dir.join(entry.modified.year().to_string()),
                DateScheme::YearMonth => {
                    dest_dir = dest_dir
                        .join(entry.modified.year().to_string())
                        .join(format!("{:02}", entry.modified.month()));
                }
            }
        }
        let destination = unique_destination(&dest_dir, &entry.file_name, &mut taken);
        if destination == entry.path {
            continue;
        }
        moves.push(PlannedMove {
            source: entry.path.clone(),
            destination,
            rule_id: rule.id.clone(),
            rule_name: rule.name.clone(),
            reason: rule.reason.clone(),
            size: entry.size,
            kind: MoveKind::Category,
        });
    }

    let mut by_category: HashMap<String, CategoryCount> = HashMap::new();
    for m in &moves {
        let c = by_category
            .entry(m.rule_id.clone())
            .or_insert_with(|| CategoryCount {
                rule_id: m.rule_id.clone(),
                rule_name: m.rule_name.clone(),
                files: 0,
                bytes: 0,
            });
        c.files += 1;
        c.bytes += m.size;
    }
    let mut by_category: Vec<CategoryCount> = by_category.into_values().collect();
    by_category.sort_by(|a, b| b.files.cmp(&a.files));

    let files_scanned = scan.files.len() as u64;
    let files_to_move = moves.len() as u64;
    let bytes_to_move: u64 = moves.iter().map(|m| m.size).sum();

    let loose_ratio = if files_scanned == 0 {
        0.0
    } else {
        files_to_move as f64 / files_scanned as f64
    };
    let waste_ratio = if scan.total_bytes == 0 {
        0.0
    } else {
        duplicate_wasted_bytes as f64 / scan.total_bytes as f64
    };
    let clutter_score = ((loose_ratio * 70.0 + waste_ratio * 30.0).round() as u8).min(100);

    Ok(MovePlan {
        id: format!("run-{}", Utc::now().format("%Y%m%d-%H%M%S")),
        created_at: Utc::now(),
        moves,
        summary: PlanSummary {
            files_scanned,
            bytes_scanned: scan.total_bytes,
            files_to_move,
            bytes_to_move,
            duplicate_files: scan
                .duplicate_groups
                .iter()
                .map(|g| (g.paths.len() - 1) as u64)
                .sum(),
            duplicate_wasted_bytes,
            clutter_score,
            by_category,
            scan_errors: scan.errors.clone(),
        },
    })
}

fn already_organized(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root.join(ORGANIZED_DIR)).is_ok()
}

/// Pick `dir/name`, appending " (2)", " (3)", … before the extension while
/// the name is already promised to another move in this plan.
fn unique_destination(dir: &Path, file_name: &str, taken: &mut HashSet<PathBuf>) -> PathBuf {
    let mut candidate = dir.join(file_name);
    let mut n = 2u32;
    while taken.contains(&candidate) {
        candidate = dir.join(suffixed_name(file_name, n));
        n += 1;
    }
    taken.insert(candidate.clone());
    candidate
}

pub(crate) fn suffixed_name(file_name: &str, n: u32) -> String {
    match file_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
        _ => format!("{file_name} ({n})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::default_ruleset;
    use crate::scanner::{scan, ScanOptions};
    use std::fs;

    fn write(dir: &Path, rel: &str, contents: &[u8]) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, contents).unwrap();
    }

    fn scan_dir(root: &Path) -> ScanResult {
        scan(
            &ScanOptions {
                roots: vec![root.to_path_buf()],
                excludes: vec![],
                detect_duplicates: true,
            },
            |_| {},
        )
        .unwrap()
    }

    #[test]
    fn plans_moves_into_organized_tree() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "invoice-march.pdf", b"pdf");
        write(tmp.path(), "song.mp3", b"mp3");
        write(tmp.path(), "unknown.xyz", b"???");

        let plan = build_plan(&scan_dir(tmp.path()), &default_ruleset()).unwrap();

        assert_eq!(plan.moves.len(), 2, "unknown.xyz must be left alone");
        let invoice = plan.moves.iter().find(|m| m.source.ends_with("invoice-march.pdf")).unwrap();
        assert!(invoice
            .destination
            .starts_with(tmp.path().join("Organized/Documents/Finance")));
        let song = plan.moves.iter().find(|m| m.source.ends_with("song.mp3")).unwrap();
        assert_eq!(song.destination, tmp.path().join("Organized/Music/song.mp3"));
    }

    #[test]
    fn plan_is_idempotent_over_organized_dir() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "Organized/Music/song.mp3", b"mp3");

        let plan = build_plan(&scan_dir(tmp.path()), &default_ruleset()).unwrap();
        assert!(
            plan.moves.is_empty(),
            "files already under Organized/ must not be re-planned"
        );
    }

    #[test]
    fn in_plan_name_collisions_get_suffixes() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "a/notes.txt", b"one");
        write(tmp.path(), "b/notes.txt", b"two!!");

        let mut rules = default_ruleset();
        rules.date_scheme = DateScheme::None;
        let plan = build_plan(&scan_dir(tmp.path()), &rules).unwrap();

        let dests: HashSet<&PathBuf> = plan.moves.iter().map(|m| &m.destination).collect();
        assert_eq!(dests.len(), 2, "destinations must be unique");
        let names: Vec<String> = plan
            .moves
            .iter()
            .map(|m| m.destination.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"notes.txt".to_string()));
        assert!(names.contains(&"notes (2).txt".to_string()));
    }

    #[test]
    fn duplicates_keep_oldest_and_move_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = vec![9u8; 8192];
        write(tmp.path(), "old/holiday.jpg", &payload);
        write(tmp.path(), "new/holiday-copy.jpg", &payload);
        // make "old" actually older
        let old = tmp.path().join("old/holiday.jpg");
        filetime::set_file_mtime(&old, filetime::FileTime::from_unix_time(1_500_000_000, 0)).unwrap();

        let plan = build_plan(&scan_dir(tmp.path()), &default_ruleset()).unwrap();

        let dup_moves: Vec<_> = plan.moves.iter().filter(|m| m.kind == MoveKind::Duplicate).collect();
        assert_eq!(dup_moves.len(), 1);
        assert!(dup_moves[0].source.ends_with("holiday-copy.jpg"));
        assert!(dup_moves[0]
            .destination
            .starts_with(tmp.path().join("Organized/_Duplicates")));
        // the keeper is still planned as a normal picture move, not a duplicate
        let keeper = plan.moves.iter().find(|m| m.source.ends_with("old/holiday.jpg")).unwrap();
        assert_eq!(keeper.kind, MoveKind::Category);
        assert_eq!(plan.summary.duplicate_files, 1);
        assert_eq!(plan.summary.duplicate_wasted_bytes, 8192);
    }

    #[test]
    fn clutter_score_bounds() {
        let tmp = tempfile::tempdir().unwrap();
        // empty dir -> score 0
        let plan = build_plan(&scan_dir(tmp.path()), &default_ruleset()).unwrap();
        assert_eq!(plan.summary.clutter_score, 0);

        // everything loose -> high score
        write(tmp.path(), "a.pdf", b"a");
        write(tmp.path(), "b.jpg", b"b");
        let plan = build_plan(&scan_dir(tmp.path()), &default_ruleset()).unwrap();
        assert!(plan.summary.clutter_score >= 70);
        assert!(plan.summary.clutter_score <= 100);
    }

    #[test]
    fn suffixed_name_handles_extensions() {
        assert_eq!(suffixed_name("notes.txt", 2), "notes (2).txt");
        assert_eq!(suffixed_name("archive.tar.gz", 3), "archive.tar (3).gz");
        assert_eq!(suffixed_name("README", 2), "README (2)");
        assert_eq!(suffixed_name(".env", 2), ".env (2)");
    }
}
