# TidyDesk

A Windows desktop app that audits and organizes the files scattered across
your computer — Desktop, Downloads, Documents — with two modes:

- **Audit mode** (read-only): scans your folders, computes a clutter score,
  finds duplicates, and shows exactly what it *would* do. Never touches a file.
- **Action mode**: applies the moves you approved. Files are only ever moved
  into an `Organized/` folder inside the folders you picked — never deleted,
  never overwritten — and every run can be undone with one click from History.

Built with [Tauri 2](https://tauri.app) (Rust engine) + React + Tailwind.

## Layout

```
organizer/
  src/                 React frontend (views, shadcn-style UI kit, IPC wrappers)
  src-tauri/           Tauri shell: IPC commands + events, window config
    core/              tidydesk-core — pure Rust engine, no GUI dependencies
      src/scanner.rs     filesystem walk, exclusions, duplicate detection (blake3)
      src/rules.rs       data-driven categorization rules
      src/planner.rs     scan + rules -> reviewable MovePlan (pure function)
      src/executor.rs    applies a plan; move-only, collision-safe, journaled
      src/journal.rs     crash-safe JSONL undo journal, run history, undo
      src/settings.rs    app settings persistence
```

## Development

```sh
cd organizer
npm install
npm run tauri dev      # run the desktop app (needs a desktop session)
npm run build          # typecheck + build frontend only

cd src-tauri/core
cargo test             # engine unit + integration tests
```

The Windows installer is produced by CI (`.github/workflows/build-organizer.yml`)
via `npm run tauri build` on a Windows runner, or locally on Windows the same way.

## Safety model

1. Audit never mutates the filesystem — the executor is a separate code path
   that only runs on explicit user confirmation.
2. The executor re-checks each file before moving it and skips anything that
   changed since the scan.
3. Destinations are never overwritten; name collisions get ` (2)` suffixes.
4. Every completed move is appended to a JSONL journal *before* the next move
   starts, so even an interrupted run is fully undoable.
5. Duplicates are quarantined to `Organized/_Duplicates/`, never deleted.

## Roadmap (v2)

- Stripe monthly subscription: audit free forever, action mode for subscribers.
- Outlook inbox organizing via Microsoft Graph, same audit/action pattern.
- macOS build.
- Optional AI categorization as a premium tier.
