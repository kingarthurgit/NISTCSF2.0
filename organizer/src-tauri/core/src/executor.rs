use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::journal::{JournalEntry, JournalWriter};
use crate::planner::{suffixed_name, MovePlan};
use crate::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteProgress {
    pub done: u64,
    pub total: u64,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveError {
    pub source: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionReport {
    pub run_id: String,
    pub moved_files: u64,
    pub moved_bytes: u64,
    pub skipped: Vec<MoveError>,
    pub journal_path: PathBuf,
}

/// Apply the selected subset of a plan.
///
/// Safety invariants:
/// - files are only ever MOVED, never deleted or overwritten;
/// - a file that changed size since the scan is skipped (it's not the
///   file the user reviewed);
/// - every completed move is journaled before the next one starts, so
///   any interruption leaves a fully undoable record.
///
/// `selected`: indices into `plan.moves`; `None` means the whole plan.
pub fn execute_plan(
    plan: &MovePlan,
    selected: Option<&HashSet<usize>>,
    journal_dir: &Path,
    mut progress: impl FnMut(ExecuteProgress),
) -> Result<ExecutionReport> {
    let picked: Vec<(usize, &crate::planner::PlannedMove)> = plan
        .moves
        .iter()
        .enumerate()
        .filter(|(i, _)| selected.is_none_or(|s| s.contains(i)))
        .collect();

    let mut journal = JournalWriter::create(journal_dir, &plan.id)?;
    let total = picked.len() as u64;
    let mut moved_files: u64 = 0;
    let mut moved_bytes: u64 = 0;
    let mut skipped: Vec<MoveError> = Vec::new();

    for (done, (_, mv)) in picked.iter().enumerate() {
        progress(ExecuteProgress {
            done: done as u64 + 1,
            total,
            current_path: mv.source.display().to_string(),
        });

        let meta = match fs::metadata(&mv.source) {
            Ok(m) if m.is_file() => m,
            Ok(_) => {
                skipped.push(MoveError {
                    source: mv.source.display().to_string(),
                    error: "no longer a regular file".into(),
                });
                continue;
            }
            Err(e) => {
                skipped.push(MoveError {
                    source: mv.source.display().to_string(),
                    error: format!("missing since scan: {e}"),
                });
                continue;
            }
        };
        if meta.len() != mv.size {
            skipped.push(MoveError {
                source: mv.source.display().to_string(),
                error: "changed since scan; re-run audit".into(),
            });
            continue;
        }

        let destination = free_destination(&mv.destination);
        if let Some(parent) = destination.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                skipped.push(MoveError {
                    source: mv.source.display().to_string(),
                    error: format!("cannot create {}: {e}", parent.display()),
                });
                continue;
            }
        }
        match move_file(&mv.source, &destination) {
            Ok(()) => {
                journal.record(&JournalEntry {
                    source: mv.source.clone(),
                    destination: destination.clone(),
                    size: mv.size,
                })?;
                moved_files += 1;
                moved_bytes += mv.size;
            }
            Err(e) => skipped.push(MoveError {
                source: mv.source.display().to_string(),
                error: e.to_string(),
            }),
        }
    }

    Ok(ExecutionReport {
        run_id: plan.id.clone(),
        moved_files,
        moved_bytes,
        skipped,
        journal_path: journal.path.clone(),
    })
}

/// The plan already de-duplicated destinations among its own moves, but
/// the disk may have changed since planning — never overwrite.
fn free_destination(wanted: &Path) -> PathBuf {
    if !wanted.exists() {
        return wanted.to_path_buf();
    }
    let dir = wanted.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = wanted
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 2;
    loop {
        let candidate = dir.join(suffixed_name(&name, n));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Rename, falling back to copy-verify-delete when the destination is on
/// a different volume (rename can't cross devices).
pub(crate) fn move_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(_) => {
            let copied = fs::copy(source, destination)?;
            let original = fs::metadata(source)?.len();
            if copied != original {
                let _ = fs::remove_file(destination);
                return Err(std::io::Error::other(format!(
                    "copy size mismatch for {}",
                    source.display()
                )));
            }
            fs::remove_file(source)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::build_plan;
    use crate::rules::default_ruleset;
    use crate::scanner::{scan, ScanOptions};
    use crate::journal::{list_runs, undo_run};

    fn write(dir: &Path, rel: &str, contents: &[u8]) -> PathBuf {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, contents).unwrap();
        p
    }

    fn tree_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(root)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| {
                (
                    e.path().strip_prefix(root).unwrap().display().to_string(),
                    fs::read(e.path()).unwrap(),
                )
            })
            .collect();
        files.sort();
        files
    }

    fn plan_for(root: &Path) -> MovePlan {
        let scan_result = scan(
            &ScanOptions {
                roots: vec![root.to_path_buf()],
                excludes: vec![],
                detect_duplicates: true,
            },
            |_| {},
        )
        .unwrap();
        build_plan(&scan_result, &default_ruleset()).unwrap()
    }

    #[test]
    fn execute_moves_files_and_journal_undo_restores_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let journals = tempfile::tempdir().unwrap();
        write(tmp.path(), "Invoice-42.pdf", b"invoice");
        write(tmp.path(), "song.mp3", b"music");
        write(tmp.path(), "clip.mp4", b"video");
        write(tmp.path(), "keep.xyz", b"untouched");
        let before = tree_snapshot(tmp.path());

        let plan = plan_for(tmp.path());
        assert_eq!(plan.moves.len(), 3);

        let report = execute_plan(&plan, None, journals.path(), |_| {}).unwrap();
        assert_eq!(report.moved_files, 3);
        assert!(report.skipped.is_empty());
        assert!(tmp.path().join("Organized").is_dir());
        assert!(!tmp.path().join("song.mp3").exists());
        assert_eq!(fs::read(tmp.path().join("keep.xyz")).unwrap(), b"untouched");

        // journal listed
        let runs = list_runs(journals.path()).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].moves, 3);
        assert!(!runs[0].undone);

        // undo restores the exact original tree (Organized dirs may remain, but empty of files)
        let undo = undo_run(journals.path(), &plan.id, |_, _| {}).unwrap();
        assert_eq!(undo.restored_files, 3);
        assert!(undo.errors.is_empty());
        let after: Vec<_> = tree_snapshot(tmp.path())
            .into_iter()
            .filter(|(p, _)| !p.starts_with("Organized"))
            .collect();
        assert_eq!(before, after, "undo must restore the original tree");

        let runs = list_runs(journals.path()).unwrap();
        assert!(runs[0].undone);
        assert!(
            undo_run(journals.path(), &plan.id, |_, _| {}).is_err(),
            "a run must not be undoable twice"
        );
    }

    #[test]
    fn executes_only_selected_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let journals = tempfile::tempdir().unwrap();
        write(tmp.path(), "a.pdf", b"a");
        write(tmp.path(), "b.mp3", b"b");

        let plan = plan_for(tmp.path());
        let idx_pdf = plan
            .moves
            .iter()
            .position(|m| m.source.ends_with("a.pdf"))
            .unwrap();
        let selected: HashSet<usize> = [idx_pdf].into();

        let report = execute_plan(&plan, Some(&selected), journals.path(), |_| {}).unwrap();
        assert_eq!(report.moved_files, 1);
        assert!(!tmp.path().join("a.pdf").exists());
        assert!(tmp.path().join("b.mp3").exists(), "unselected file must stay");
    }

    #[test]
    fn skips_files_changed_since_scan_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let journals = tempfile::tempdir().unwrap();
        write(tmp.path(), "report.pdf", b"v1");

        let plan = plan_for(tmp.path());
        // file grows after the scan
        write(tmp.path(), "report.pdf", b"version two, bigger");

        let report = execute_plan(&plan, None, journals.path(), |_| {}).unwrap();
        assert_eq!(report.moved_files, 0);
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].error.contains("changed since scan"));
        assert!(tmp.path().join("report.pdf").exists());

        // pre-existing file at the destination is never clobbered
        let plan2 = plan_for(tmp.path());
        let dest = &plan2.moves[0].destination;
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(dest, b"precious existing file").unwrap();
        let report2 = execute_plan(&plan2, None, journals.path(), |_| {}).unwrap();
        assert_eq!(report2.moved_files, 1);
        assert_eq!(fs::read(dest).unwrap(), b"precious existing file");
        let sibling = dest.parent().unwrap().join("report (2).pdf");
        assert_eq!(fs::read(sibling).unwrap(), b"version two, bigger");
    }

    #[test]
    fn missing_source_is_reported_not_fatal() {
        let tmp = tempfile::tempdir().unwrap();
        let journals = tempfile::tempdir().unwrap();
        write(tmp.path(), "a.pdf", b"a");
        write(tmp.path(), "b.pdf", b"b");

        let plan = plan_for(tmp.path());
        fs::remove_file(tmp.path().join("a.pdf")).unwrap();

        let report = execute_plan(&plan, None, journals.path(), |_| {}).unwrap();
        assert_eq!(report.moved_files, 1);
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].source.ends_with("a.pdf"));
    }
}
