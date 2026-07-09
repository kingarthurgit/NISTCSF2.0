import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  ExecuteProgress,
  ExecutionReport,
  MovePlan,
  RunSummary,
  ScanProgress,
  UndoReport,
} from "./types";

export const loadSettings = () => invoke<AppSettings>("load_settings");

export const saveSettings = (settings: AppSettings) =>
  invoke<void>("save_settings", { settings });

/** Audit: read-only scan + plan. */
export const scanAndPlan = () => invoke<MovePlan>("scan_and_plan");

/** Action: apply the selected moves (indices into plan.moves). */
export const executePlan = (plan: MovePlan, selected: number[]) =>
  invoke<ExecutionReport>("execute_plan", { plan, selected });

export const listRuns = () => invoke<RunSummary[]>("list_runs");

export const undoRun = (runId: string) =>
  invoke<UndoReport>("undo_run", { runId });

export const onScanProgress = (
  cb: (p: ScanProgress) => void,
): Promise<UnlistenFn> => listen<ScanProgress>("scan_progress", (e) => cb(e.payload));

export const onExecuteProgress = (
  cb: (p: ExecuteProgress) => void,
): Promise<UnlistenFn> =>
  listen<ExecuteProgress>("execute_progress", (e) => cb(e.payload));

export const onUndoProgress = (
  cb: (done: number, total: number) => void,
): Promise<UnlistenFn> =>
  listen<[number, number]>("undo_progress", (e) => cb(e.payload[0], e.payload[1]));

export async function pickFolder(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({ directory: true, multiple: false });
  return typeof result === "string" ? result : null;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  return `${value >= 100 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}
