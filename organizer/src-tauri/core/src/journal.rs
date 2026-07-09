use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::executor::move_file;
use crate::planner::suffixed_name;
use crate::{Error, Result};

/// Journals are JSON-lines files: one header line, then one line per
/// completed move. Appending a line per move keeps the journal
/// crash-safe — whatever was moved before an interruption is recorded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalHeader {
    pub id: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSummary {
    pub id: String,
    pub started_at: DateTime<Utc>,
    pub moves: u64,
    pub bytes: u64,
    pub undone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoError {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoReport {
    pub run_id: String,
    pub restored_files: u64,
    pub errors: Vec<UndoError>,
}

pub struct JournalWriter {
    file: fs::File,
    pub path: PathBuf,
}

impl JournalWriter {
    pub fn create(journal_dir: &Path, id: &str) -> Result<Self> {
        fs::create_dir_all(journal_dir)?;
        let path = journal_dir.join(format!("journal-{id}.jsonl"));
        let mut file = fs::File::create(&path)?;
        let header = JournalHeader {
            id: id.to_string(),
            started_at: Utc::now(),
        };
        writeln!(file, "{}", serde_json::to_string(&header)?)?;
        file.sync_data()?;
        Ok(Self { file, path })
    }

    /// Record one completed move. Called after the move succeeded.
    pub fn record(&mut self, entry: &JournalEntry) -> Result<()> {
        writeln!(self.file, "{}", serde_json::to_string(entry)?)?;
        self.file.sync_data()?;
        Ok(())
    }
}

fn read_journal(path: &Path) -> Result<(JournalHeader, Vec<JournalEntry>)> {
    let file = fs::File::open(path)?;
    let mut lines = BufReader::new(file).lines();
    let header_line = lines
        .next()
        .ok_or_else(|| Error::Other(format!("{}: empty journal", path.display())))??;
    let header: JournalHeader = serde_json::from_str(&header_line)?;
    let mut entries = Vec::new();
    for line in lines {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        entries.push(serde_json::from_str(&line)?);
    }
    Ok((header, entries))
}

fn is_undone(path: &Path) -> bool {
    path.to_string_lossy().ends_with(".undone.jsonl")
}

/// List past runs, newest first.
pub fn list_runs(journal_dir: &Path) -> Result<Vec<RunSummary>> {
    let mut runs = Vec::new();
    let Ok(dir) = fs::read_dir(journal_dir) else {
        return Ok(runs); // no runs yet
    };
    for entry in dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("journal-") || !name.ends_with(".jsonl") {
            continue;
        }
        match read_journal(&path) {
            Ok((header, entries)) => runs.push(RunSummary {
                id: header.id,
                started_at: header.started_at,
                moves: entries.len() as u64,
                bytes: entries.iter().map(|e| e.size).sum(),
                undone: is_undone(&path),
            }),
            Err(_) => continue, // unreadable journal: skip rather than fail the list
        }
    }
    runs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    Ok(runs)
}

fn journal_path_for(journal_dir: &Path, run_id: &str) -> Result<PathBuf> {
    let active = journal_dir.join(format!("journal-{run_id}.jsonl"));
    if active.exists() {
        return Ok(active);
    }
    Err(Error::Other(format!("no active journal for run {run_id}")))
}

/// Reverse a run: move every recorded file back, newest move first.
/// Best-effort — files that vanished or whose original spot is now
/// occupied by a *different* file are reported, not silently clobbered.
pub fn undo_run(
    journal_dir: &Path,
    run_id: &str,
    mut progress: impl FnMut(u64, u64),
) -> Result<UndoReport> {
    let path = journal_path_for(journal_dir, run_id)?;
    let (header, entries) = read_journal(&path)?;

    let total = entries.len() as u64;
    let mut restored: u64 = 0;
    let mut errors: Vec<UndoError> = Vec::new();

    for (i, entry) in entries.iter().rev().enumerate() {
        progress(i as u64 + 1, total);
        if !entry.destination.exists() {
            errors.push(UndoError {
                path: entry.destination.display().to_string(),
                error: "file no longer at organized location".into(),
            });
            continue;
        }
        let mut target = entry.source.clone();
        if target.exists() {
            // Something new occupies the original spot; restore alongside it.
            let name = target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let dir = target.parent().map(Path::to_path_buf).unwrap_or_default();
            let mut n = 2;
            loop {
                let candidate = dir.join(suffixed_name(&name, n));
                if !candidate.exists() {
                    target = candidate;
                    break;
                }
                n += 1;
            }
        }
        if let Some(parent) = target.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                errors.push(UndoError {
                    path: target.display().to_string(),
                    error: e.to_string(),
                });
                continue;
            }
        }
        match move_file(&entry.destination, &target) {
            Ok(()) => restored += 1,
            Err(e) => errors.push(UndoError {
                path: entry.destination.display().to_string(),
                error: e.to_string(),
            }),
        }
    }

    // Mark the journal consumed so the run can't be undone twice.
    let final_path = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("journal-{}.undone.jsonl", header.id));
    fs::rename(&path, &final_path)?;

    Ok(UndoReport {
        run_id: header.id,
        restored_files: restored,
        errors,
    })
}
