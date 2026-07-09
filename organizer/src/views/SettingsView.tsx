import { useState } from "react";
import { pickFolder, saveSettings } from "../lib/ipc";
import type { AppSettings, DateScheme } from "../lib/types";
import { Button } from "../components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "../components/ui/card";
import { Input } from "../components/ui/input";
import { Label } from "../components/ui/label";
import { Switch } from "../components/ui/switch";
import { Separator } from "../components/ui/separator";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import { FolderPlus, X } from "lucide-react";

interface Props {
  settings: AppSettings;
  onSaved: (next: AppSettings) => void;
}

export function SettingsView({ settings, onSaved }: Props) {
  const [draft, setDraft] = useState<AppSettings>(structuredClone(settings));
  const [newExclude, setNewExclude] = useState("");
  const [status, setStatus] = useState<string | null>(null);

  const save = async () => {
    try {
      await saveSettings(draft);
      onSaved(draft);
      setStatus("Saved.");
      setTimeout(() => setStatus(null), 2000);
    } catch (e) {
      setStatus(String(e));
    }
  };

  const addFolder = async () => {
    const folder = await pickFolder();
    if (folder && !draft.roots.includes(folder)) {
      setDraft({ ...draft, roots: [...draft.roots, folder] });
    }
  };

  return (
    <div className="space-y-6 p-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-semibold">Settings</h1>
          <p className="text-sm text-muted-foreground">
            What gets scanned and how files are organized.
          </p>
        </div>
        <div className="flex items-center gap-3">
          {status && <span className="text-sm text-muted-foreground">{status}</span>}
          <Button onClick={save}>Save changes</Button>
        </div>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Folders to organize</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {draft.roots.map((root) => (
            <div key={root} className="flex items-center justify-between rounded-md border px-3 py-2">
              <span className="truncate font-mono text-sm">{root}</span>
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Remove ${root}`}
                onClick={() => setDraft({ ...draft, roots: draft.roots.filter((r) => r !== root) })}
              >
                <X className="size-4" />
              </Button>
            </div>
          ))}
          <Button variant="outline" onClick={addFolder}>
            <FolderPlus className="size-4" />
            Add folder
          </Button>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Organizing behavior</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <Label htmlFor="dup">Detect duplicate files</Label>
              <p className="text-xs text-muted-foreground">
                Exact copies are proposed for a _Duplicates folder — never deleted.
              </p>
            </div>
            <Switch
              id="dup"
              checked={draft.detect_duplicates}
              onCheckedChange={(v) => setDraft({ ...draft, detect_duplicates: v })}
            />
          </div>
          <Separator />
          <div className="flex items-center justify-between">
            <div>
              <Label>Date subfolders</Label>
              <p className="text-xs text-muted-foreground">
                e.g. Documents/2026 keeps large categories browsable.
              </p>
            </div>
            <Select
              value={draft.rules.date_scheme}
              onValueChange={(v) =>
                setDraft({ ...draft, rules: { ...draft.rules, date_scheme: v as DateScheme } })
              }
            >
              <SelectTrigger className="w-44">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="none">No date folders</SelectItem>
                <SelectItem value="year">By year</SelectItem>
                <SelectItem value="year_month">By year and month</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Rules</CardTitle>
        </CardHeader>
        <CardContent className="space-y-1">
          {draft.rules.rules.map((rule, i) => (
            <div key={rule.id} className="flex items-center justify-between rounded-md px-2 py-2 hover:bg-muted/40">
              <div>
                <p className="text-sm font-medium">{rule.name}</p>
                <p className="text-xs text-muted-foreground">→ Organized/{rule.destination}</p>
              </div>
              <Switch
                checked={rule.enabled}
                aria-label={`Enable rule ${rule.name}`}
                onCheckedChange={(v) => {
                  const rules = [...draft.rules.rules];
                  rules[i] = { ...rule, enabled: v };
                  setDraft({ ...draft, rules: { ...draft.rules, rules } });
                }}
              />
            </div>
          ))}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Excluded names</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <p className="text-xs text-muted-foreground">
            Folder or file names to skip during scans (system folders like AppData and node_modules
            are always skipped).
          </p>
          <div className="flex flex-wrap gap-2">
            {draft.excludes.map((ex) => (
              <span key={ex} className="flex items-center gap-1 rounded-full border px-3 py-1 text-sm">
                {ex}
                <button
                  aria-label={`Remove exclusion ${ex}`}
                  onClick={() =>
                    setDraft({ ...draft, excludes: draft.excludes.filter((e) => e !== ex) })
                  }
                >
                  <X className="size-3.5" />
                </button>
              </span>
            ))}
          </div>
          <form
            className="flex gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              const v = newExclude.trim();
              if (v && !draft.excludes.includes(v)) {
                setDraft({ ...draft, excludes: [...draft.excludes, v] });
              }
              setNewExclude("");
            }}
          >
            <Input
              value={newExclude}
              onChange={(e) => setNewExclude(e.target.value)}
              placeholder="e.g. Projects"
              className="w-56"
            />
            <Button type="submit" variant="outline">
              Add
            </Button>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}
