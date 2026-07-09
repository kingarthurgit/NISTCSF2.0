import { useEffect, useRef, useState } from "react";
import {
  executePlan,
  formatBytes,
  onExecuteProgress,
  onScanProgress,
  scanAndPlan,
} from "../lib/ipc";
import type {
  AppSettings,
  ExecuteProgress,
  ExecutionReport,
  MovePlan,
  ScanProgress,
} from "../lib/types";
import { Button } from "../components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "../components/ui/card";
import { Progress } from "../components/ui/progress";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "../components/ui/dialog";
import { ClutterGauge } from "../components/ClutterGauge";
import { PlanReview } from "./PlanReview";
import { CheckCircle2, Copy, FolderSearch, HardDrive, Sparkles } from "lucide-react";

type Phase = "idle" | "scanning" | "review" | "executing" | "done";

function Stat({
  icon: Icon,
  label,
  value,
}: {
  icon: typeof HardDrive;
  label: string;
  value: string;
}) {
  return (
    <Card>
      <CardContent className="flex items-center gap-3 p-4">
        <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-primary/10">
          <Icon className="size-5 text-primary" />
        </div>
        <div className="min-w-0">
          <p className="truncate text-lg font-semibold">{value}</p>
          <p className="truncate text-xs text-muted-foreground">{label}</p>
        </div>
      </CardContent>
    </Card>
  );
}

export function AuditView({ settings }: { settings: AppSettings }) {
  const [phase, setPhase] = useState<Phase>("idle");
  const [plan, setPlan] = useState<MovePlan | null>(null);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const [execProgress, setExecProgress] = useState<ExecuteProgress | null>(null);
  const [report, setReport] = useState<ExecutionReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const unlisteners = useRef<(() => void)[]>([]);

  useEffect(() => {
    return () => unlisteners.current.forEach((u) => u());
  }, []);

  const startAudit = async () => {
    setError(null);
    setPhase("scanning");
    setScanProgress(null);
    const un = await onScanProgress(setScanProgress);
    unlisteners.current.push(un);
    try {
      const result = await scanAndPlan();
      setPlan(result);
      setSelected(new Set(result.moves.map((_, i) => i)));
      setPhase("review");
    } catch (e) {
      setError(String(e));
      setPhase("idle");
    } finally {
      un();
    }
  };

  const startAction = async () => {
    if (!plan) return;
    setConfirmOpen(false);
    setPhase("executing");
    setExecProgress(null);
    const un = await onExecuteProgress(setExecProgress);
    unlisteners.current.push(un);
    try {
      const rep = await executePlan(plan, [...selected]);
      setReport(rep);
      setPhase("done");
    } catch (e) {
      setError(String(e));
      setPhase("review");
    } finally {
      un();
    }
  };

  const selectedBytes = plan
    ? [...selected].reduce((sum, i) => sum + (plan.moves[i]?.size ?? 0), 0)
    : 0;

  if (phase === "idle") {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-6 p-8 text-center">
        <div className="flex size-20 items-center justify-center rounded-3xl bg-primary/10">
          <FolderSearch className="size-10 text-primary" />
        </div>
        <div className="max-w-md space-y-2">
          <h1 className="text-2xl font-semibold">Ready to audit</h1>
          <p className="text-muted-foreground">
            TidyDesk will scan{" "}
            <span className="font-medium text-foreground">
              {settings.roots.length} folder{settings.roots.length === 1 ? "" : "s"}
            </span>{" "}
            and show you what it would organize. The audit is read-only — nothing moves without
            your approval.
          </p>
          <ul className="text-xs text-muted-foreground">
            {settings.roots.map((r) => (
              <li key={r} className="truncate font-mono">{r}</li>
            ))}
          </ul>
        </div>
        {error && <p className="max-w-md text-sm text-destructive">{error}</p>}
        <Button size="lg" onClick={startAudit} disabled={settings.roots.length === 0}>
          Start audit
        </Button>
        {settings.roots.length === 0 && (
          <p className="text-sm text-muted-foreground">Add folders in Settings first.</p>
        )}
      </div>
    );
  }

  if (phase === "scanning") {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 p-8">
        <h1 className="text-xl font-semibold">
          {scanProgress?.phase === "hashing" ? "Checking for duplicates…" : "Scanning your folders…"}
        </h1>
        <Progress className="w-80" value={undefined} />
        <p className="text-sm text-muted-foreground">
          {scanProgress
            ? `${scanProgress.files_seen.toLocaleString()} files · ${formatBytes(scanProgress.bytes_seen)}`
            : "Starting…"}
        </p>
        <p className="max-w-lg truncate font-mono text-xs text-muted-foreground">
          {scanProgress?.current_path ?? ""}
        </p>
      </div>
    );
  }

  if (phase === "executing") {
    const pct =
      execProgress && execProgress.total > 0
        ? (execProgress.done / execProgress.total) * 100
        : 0;
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 p-8">
        <h1 className="text-xl font-semibold">Organizing…</h1>
        <Progress className="w-80" value={pct} />
        <p className="text-sm text-muted-foreground">
          {execProgress ? `${execProgress.done} / ${execProgress.total} files` : "Starting…"}
        </p>
        <p className="max-w-lg truncate font-mono text-xs text-muted-foreground">
          {execProgress?.current_path ?? ""}
        </p>
      </div>
    );
  }

  if (phase === "done" && report) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-5 p-8 text-center">
        <CheckCircle2 className="size-16 text-green-600" />
        <div className="space-y-1">
          <h1 className="text-2xl font-semibold">
            {report.moved_files.toLocaleString()} files organized
          </h1>
          <p className="text-muted-foreground">
            {formatBytes(report.moved_bytes)} tidied into Organized folders.
            {report.skipped.length > 0 && ` ${report.skipped.length} files were skipped.`}
          </p>
        </div>
        {report.skipped.length > 0 && (
          <div className="max-h-40 w-full max-w-xl overflow-auto rounded-md border p-3 text-left text-xs">
            {report.skipped.map((s, i) => (
              <p key={i} className="truncate">
                <span className="font-mono">{s.source}</span> — {s.error}
              </p>
            ))}
          </div>
        )}
        <p className="text-sm text-muted-foreground">
          Changed your mind? You can undo this run from the History tab.
        </p>
        <Button
          onClick={() => {
            setPlan(null);
            setReport(null);
            setPhase("idle");
          }}
        >
          Back to start
        </Button>
      </div>
    );
  }

  if (!plan) return null;
  const s = plan.summary;
  return (
    <div className="space-y-6 p-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold">Audit results</h1>
          <p className="text-sm text-muted-foreground">
            {s.files_scanned.toLocaleString()} files scanned ({formatBytes(s.bytes_scanned)}) —
            review the plan below, then organize.
          </p>
        </div>
        <div className="flex items-center gap-3">
          <Button variant="outline" onClick={startAudit}>
            Re-scan
          </Button>
          <Button size="lg" disabled={selected.size === 0} onClick={() => setConfirmOpen(true)}>
            <Sparkles className="size-4" />
            Organize {selected.size.toLocaleString()} files
          </Button>
        </div>
      </div>

      {error && <p className="text-sm text-destructive">{error}</p>}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-4">
        <Card className="md:row-span-1">
          <CardHeader className="pb-0">
            <CardTitle className="text-sm text-muted-foreground">Clutter score</CardTitle>
          </CardHeader>
          <CardContent className="flex justify-center">
            <ClutterGauge score={s.clutter_score} />
          </CardContent>
        </Card>
        <div className="grid grid-cols-1 content-start gap-4 md:col-span-3 md:grid-cols-3">
          <Stat
            icon={FolderSearch}
            label="Files that need a home"
            value={s.files_to_move.toLocaleString()}
          />
          <Stat
            icon={Copy}
            label={`Duplicates (${formatBytes(s.duplicate_wasted_bytes)} wasted)`}
            value={s.duplicate_files.toLocaleString()}
          />
          <Stat icon={HardDrive} label="Data to organize" value={formatBytes(s.bytes_to_move)} />
        </div>
      </div>

      {s.scan_errors.length > 0 && (
        <details className="rounded-md border p-3 text-xs text-muted-foreground">
          <summary>{s.scan_errors.length} locations couldn't be read</summary>
          <div className="mt-2 max-h-32 space-y-0.5 overflow-auto">
            {s.scan_errors.map((e, i) => (
              <p key={i} className="truncate">{e}</p>
            ))}
          </div>
        </details>
      )}

      {plan.moves.length === 0 ? (
        <Card>
          <CardContent className="p-8 text-center text-muted-foreground">
            Nothing to organize — these folders are already tidy. 🎉
          </CardContent>
        </Card>
      ) : (
        <PlanReview plan={plan} selected={selected} onChange={setSelected} />
      )}

      <Dialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Organize {selected.size.toLocaleString()} files?</DialogTitle>
            <DialogDescription>
              {formatBytes(selectedBytes)} will be moved into “Organized” folders inside the
              folders you scanned. Files are only moved — never deleted or overwritten — and you
              can undo the whole run from History.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setConfirmOpen(false)}>
              Cancel
            </Button>
            <Button onClick={startAction}>Yes, organize</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
