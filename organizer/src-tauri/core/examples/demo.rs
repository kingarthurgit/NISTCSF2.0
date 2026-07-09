//! End-to-end demo of the TidyDesk engine on a synthetic messy folder:
//! audit (scan + plan) -> action (execute) -> undo.
//!
//! Run with: cargo run --example demo

use std::fs;
use std::path::Path;

use tidydesk_core::{build_plan, default_ruleset, execute_plan, list_runs, scan, undo_run, ScanOptions};

fn write(dir: &Path, rel: &str, contents: &[u8]) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, contents).unwrap();
}

fn tree(root: &Path, prefix: &str) {
    let mut entries: Vec<_> = fs::read_dir(root).unwrap().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        println!("{prefix}{name}");
        if e.path().is_dir() {
            tree(&e.path(), &format!("{prefix}  "));
        }
    }
}

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let journals = tempfile::tempdir().unwrap();
    let desk = tmp.path();

    // A typical messy Desktop/Downloads mix.
    write(desk, "Invoice-March-2026.pdf", b"invoice pdf");
    write(desk, "Screenshot 2026-05-01 101533.png", b"screenshot bytes");
    write(desk, "John_Smith_Resume.docx", b"resume");
    write(desk, "holiday-video.mp4", b"video bytes");
    write(desk, "setup-installer.exe", b"installer");
    write(desk, "project-notes.txt", b"notes");
    write(desk, "random.xyz", b"unknown type, left alone");
    let dup = vec![42u8; 8192];
    write(desk, "photo.jpg", &dup);
    write(desk, "photo - Copy.jpg", &dup);

    println!("BEFORE:");
    tree(desk, "  ");

    // ---- Audit (read-only) ----
    let scan_result = scan(
        &ScanOptions {
            roots: vec![desk.to_path_buf()],
            excludes: vec![],
            detect_duplicates: true,
        },
        |_| {},
    )
    .unwrap();
    let plan = build_plan(&scan_result, &default_ruleset()).unwrap();
    println!(
        "\nAUDIT: {} files scanned, clutter score {}/100, {} moves proposed, {} duplicate(s)",
        plan.summary.files_scanned,
        plan.summary.clutter_score,
        plan.summary.files_to_move,
        plan.summary.duplicate_files
    );
    for m in &plan.moves {
        println!(
            "  {} -> {}   [{}]",
            m.source.strip_prefix(desk).unwrap().display(),
            m.destination.strip_prefix(desk).unwrap().display(),
            m.reason
        );
    }

    // ---- Action ----
    let report = execute_plan(&plan, None, journals.path(), |_| {}).unwrap();
    println!(
        "\nACTION: moved {} files ({} bytes), {} skipped",
        report.moved_files,
        report.moved_bytes,
        report.skipped.len()
    );
    println!("\nAFTER:");
    tree(desk, "  ");

    // ---- Undo ----
    let runs = list_runs(journals.path()).unwrap();
    let undo = undo_run(journals.path(), &runs[0].id, |_, _| {}).unwrap();
    println!(
        "\nUNDO: restored {} files, {} errors",
        undo.restored_files,
        undo.errors.len()
    );
    println!("\nRESTORED:");
    tree(desk, "  ");
}
