import { useCallback, useEffect, useState } from "react";
import { formatBytes, listRuns, undoRun } from "../lib/ipc";
import type { RunSummary, UndoReport } from "../lib/types";
import { Button } from "../components/ui/button";
import { Badge } from "../components/ui/badge";
import { Card, CardContent } from "../components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "../components/ui/dialog";
import { History, Undo2 } from "lucide-react";

export function HistoryView() {
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<RunSummary | null>(null);
  const [busy, setBusy] = useState(false);
  const [lastUndo, setLastUndo] = useState<UndoReport | null>(null);

  const refresh = useCallback(() => {
    listRuns().then(setRuns).catch((e) => setError(String(e)));
  }, []);

  useEffect(refresh, [refresh]);

  const doUndo = async () => {
    if (!confirm) return;
    setBusy(true);
    setError(null);
    try {
      const report = await undoRun(confirm.id);
      setLastUndo(report);
      refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setConfirm(null);
    }
  };

  return (
    <div className="space-y-4 p-6">
      <div>
        <h1 className="text-2xl font-semibold">History</h1>
        <p className="text-sm text-muted-foreground">
          Every organizing run is recorded and can be reversed.
        </p>
      </div>

      {error && <p className="text-sm text-destructive">{error}</p>}
      {lastUndo && (
        <Card>
          <CardContent className="space-y-1 p-4 text-sm">
            <p>
              Undo complete: {lastUndo.restored_files.toLocaleString()} files put back in place.
            </p>
            {lastUndo.errors.length > 0 && (
              <div className="max-h-32 overflow-auto text-xs text-muted-foreground">
                {lastUndo.errors.map((e, i) => (
                  <p key={i} className="truncate">
                    <span className="font-mono">{e.path}</span> — {e.error}
                  </p>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      {runs.length === 0 ? (
        <div className="flex flex-col items-center gap-3 py-16 text-muted-foreground">
          <History className="size-10" />
          <p>No organizing runs yet. Run an audit and organize to see history here.</p>
        </div>
      ) : (
        <div className="space-y-3">
          {runs.map((run) => (
            <Card key={run.id}>
              <CardContent className="flex items-center justify-between gap-4 p-4">
                <div className="min-w-0">
                  <p className="font-medium">
                    {new Date(run.started_at).toLocaleString()}{" "}
                    {run.undone && <Badge variant="secondary">undone</Badge>}
                  </p>
                  <p className="text-sm text-muted-foreground">
                    {run.moves.toLocaleString()} files · {formatBytes(run.bytes)}
                  </p>
                </div>
                <Button
                  variant="outline"
                  disabled={run.undone || busy}
                  onClick={() => setConfirm(run)}
                >
                  <Undo2 className="size-4" />
                  Undo
                </Button>
              </CardContent>
            </Card>
          ))}
        </div>
      )}

      <Dialog open={confirm !== null} onOpenChange={(o) => !o && setConfirm(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Undo this run?</DialogTitle>
            <DialogDescription>
              {confirm &&
                `${confirm.moves.toLocaleString()} files will be moved back to where they were before the run on ${new Date(confirm.started_at).toLocaleString()}.`}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setConfirm(null)}>
              Cancel
            </Button>
            <Button onClick={doUndo} disabled={busy}>
              {busy ? "Undoing…" : "Undo run"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
