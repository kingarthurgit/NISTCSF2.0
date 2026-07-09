use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::Result;

/// Directory names that are never scanned, regardless of user settings.
/// These hold application/system data where moving files breaks things.
const BUILTIN_DIR_EXCLUDES: &[&str] = &[
    "AppData",
    "Application Data",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "Windows",
    "$RECYCLE.BIN",
    "System Volume Information",
    "node_modules",
    "target",
    "venv",
    ".venv",
    "__pycache__",
    "OneDriveTemp",
];

/// Loose files that are OS noise, not user content.
const BUILTIN_FILE_EXCLUDES: &[&str] = &["thumbs.db", "desktop.ini", ".ds_store", "iconcache.db"];

/// Files under this size never participate in duplicate hashing;
/// tiny identical files (empty markers, configs) are rarely true clutter.
const DUPLICATE_MIN_SIZE: u64 = 4 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    pub roots: Vec<PathBuf>,
    /// Extra directory/file names to skip (case-insensitive exact name match).
    #[serde(default)]
    pub excludes: Vec<String>,
    #[serde(default = "default_true")]
    pub detect_duplicates: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: PathBuf,
    /// Which scan root this file was found under.
    pub root: PathBuf,
    pub file_name: String,
    /// Lowercase extension without the dot, empty if none.
    pub extension: String,
    pub size: u64,
    pub modified: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    /// Paths sorted oldest-modified first; the first one is the "keeper".
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub files_seen: u64,
    pub bytes_seen: u64,
    pub current_path: String,
    /// "walking" or "hashing"
    pub phase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub files: Vec<FileEntry>,
    pub total_bytes: u64,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub errors: Vec<String>,
    pub scanned_at: DateTime<Utc>,
}

/// Walk the requested roots and collect candidate files.
///
/// Never follows symlinks and never descends into excluded or hidden
/// directories. Read-only: the only filesystem access is metadata reads
/// and (for duplicate detection) content reads.
pub fn scan(options: &ScanOptions, mut progress: impl FnMut(ScanProgress)) -> Result<ScanResult> {
    let user_excludes: Vec<String> = options.excludes.iter().map(|e| e.to_lowercase()).collect();

    let mut files: Vec<FileEntry> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut bytes_seen: u64 = 0;

    for root in &options.roots {
        if !root.is_dir() {
            errors.push(format!("{} is not a folder", root.display()));
            continue;
        }
        let walker = WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !is_excluded_dir(e.path(), e.depth(), &user_excludes));

        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    errors.push(err.to_string());
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if is_excluded_file(&name, &user_excludes) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(err) => {
                    errors.push(format!("{}: {err}", entry.path().display()));
                    continue;
                }
            };
            let modified: DateTime<Utc> = meta
                .modified()
                .map(DateTime::<Utc>::from)
                .unwrap_or_else(|_| Utc::now());
            let extension = entry
                .path()
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            bytes_seen += meta.len();
            files.push(FileEntry {
                path: entry.path().to_path_buf(),
                root: root.clone(),
                file_name: name,
                extension,
                size: meta.len(),
                modified,
            });

            if files.len().is_multiple_of(100) {
                progress(ScanProgress {
                    files_seen: files.len() as u64,
                    bytes_seen,
                    current_path: entry.path().display().to_string(),
                    phase: "walking".into(),
                });
            }
        }
    }

    let duplicate_groups = if options.detect_duplicates {
        find_duplicates(&files, &mut errors, &mut progress)
    } else {
        Vec::new()
    };

    Ok(ScanResult {
        total_bytes: bytes_seen,
        files,
        duplicate_groups,
        errors,
        scanned_at: Utc::now(),
    })
}

fn is_excluded_dir(path: &Path, depth: usize, user_excludes: &[String]) -> bool {
    // depth 0 is the scan root itself; never exclude it.
    if depth == 0 {
        return false;
    }
    let Some(name) = path.file_name().map(|n| n.to_string_lossy()) else {
        return false;
    };
    if path.is_dir() {
        if name.starts_with('.') {
            return true;
        }
        let lower = name.to_lowercase();
        if BUILTIN_DIR_EXCLUDES.iter().any(|d| d.to_lowercase() == lower)
            || user_excludes.contains(&lower)
        {
            return true;
        }
    }
    false
}

fn is_excluded_file(name: &str, user_excludes: &[String]) -> bool {
    let lower = name.to_lowercase();
    name.starts_with('.')
        || BUILTIN_FILE_EXCLUDES.contains(&lower.as_str())
        || user_excludes.contains(&lower)
}

/// Group by size first, then hash only files whose size collides —
/// this avoids reading the content of unique-sized files entirely.
fn find_duplicates(
    files: &[FileEntry],
    errors: &mut Vec<String>,
    progress: &mut impl FnMut(ScanProgress),
) -> Vec<DuplicateGroup> {
    let mut by_size: HashMap<u64, Vec<&FileEntry>> = HashMap::new();
    for f in files {
        if f.size >= DUPLICATE_MIN_SIZE {
            by_size.entry(f.size).or_default().push(f);
        }
    }

    let mut groups: Vec<DuplicateGroup> = Vec::new();
    let mut hashed: u64 = 0;
    for (size, candidates) in by_size {
        if candidates.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<String, Vec<&FileEntry>> = HashMap::new();
        for f in candidates {
            hashed += 1;
            progress(ScanProgress {
                files_seen: hashed,
                bytes_seen: 0,
                current_path: f.path.display().to_string(),
                phase: "hashing".into(),
            });
            match hash_file(&f.path) {
                Ok(h) => by_hash.entry(h).or_default().push(f),
                Err(err) => errors.push(format!("hashing {}: {err}", f.path.display())),
            }
        }
        for (hash, group) in by_hash {
            if group.len() < 2 {
                continue;
            }
            let mut sorted = group;
            sorted.sort_by_key(|f| f.modified);
            groups.push(DuplicateGroup {
                hash,
                size,
                paths: sorted.iter().map(|f| f.path.clone()).collect(),
            });
        }
    }
    groups.sort_by(|a, b| (b.size * b.paths.len() as u64).cmp(&(a.size * a.paths.len() as u64)));
    groups
}

fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, rel: &str, contents: &[u8]) -> PathBuf {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, contents).unwrap();
        p
    }

    #[test]
    fn scans_files_and_skips_excluded_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "report.pdf", b"pdf");
        write(tmp.path(), "node_modules/lib.js", b"js");
        write(tmp.path(), ".hidden/secret.txt", b"s");
        write(tmp.path(), "sub/photo.JPG", b"jpg");
        write(tmp.path(), "desktop.ini", b"ini");

        let result = scan(
            &ScanOptions {
                roots: vec![tmp.path().to_path_buf()],
                excludes: vec![],
                detect_duplicates: true,
            },
            |_| {},
        )
        .unwrap();

        let names: Vec<&str> = result.files.iter().map(|f| f.file_name.as_str()).collect();
        assert!(names.contains(&"report.pdf"));
        assert!(names.contains(&"photo.JPG"));
        assert!(!names.contains(&"lib.js"), "node_modules must be skipped");
        assert!(!names.contains(&"secret.txt"), "hidden dirs must be skipped");
        assert!(!names.contains(&"desktop.ini"), "OS noise must be skipped");

        let photo = result.files.iter().find(|f| f.file_name == "photo.JPG").unwrap();
        assert_eq!(photo.extension, "jpg", "extension must be lowercased");
    }

    #[test]
    fn user_excludes_skip_directories() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "Keep/a.txt", b"a");
        write(tmp.path(), "Private/b.txt", b"b");

        let result = scan(
            &ScanOptions {
                roots: vec![tmp.path().to_path_buf()],
                excludes: vec!["private".into()],
                detect_duplicates: false,
            },
            |_| {},
        )
        .unwrap();
        let names: Vec<&str> = result.files.iter().map(|f| f.file_name.as_str()).collect();
        assert_eq!(names, vec!["a.txt"]);
    }

    #[test]
    fn detects_exact_duplicates_only() {
        let tmp = tempfile::tempdir().unwrap();
        let big = vec![7u8; (DUPLICATE_MIN_SIZE + 1) as usize];
        let mut other = big.clone();
        other[0] = 8; // same size, different content
        write(tmp.path(), "a/one.bin", &big);
        write(tmp.path(), "b/two.bin", &big);
        write(tmp.path(), "c/three.bin", &other);
        write(tmp.path(), "small.bin", b"tiny"); // below threshold

        let result = scan(
            &ScanOptions {
                roots: vec![tmp.path().to_path_buf()],
                excludes: vec![],
                detect_duplicates: true,
            },
            |_| {},
        )
        .unwrap();

        assert_eq!(result.duplicate_groups.len(), 1);
        let group = &result.duplicate_groups[0];
        assert_eq!(group.paths.len(), 2);
        assert!(group.paths.iter().all(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n == "one.bin" || n == "two.bin"
        }));
    }
}
