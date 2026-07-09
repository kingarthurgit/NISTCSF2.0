import { useEffect, useState } from "react";
import { loadSettings, saveSettings } from "./lib/ipc";
import type { AppSettings } from "./lib/types";
import { Onboarding } from "./views/Onboarding";
import { AuditView } from "./views/AuditView";
import { HistoryView } from "./views/HistoryView";
import { SettingsView } from "./views/SettingsView";
import { FolderSearch, History, Settings, Sparkles } from "lucide-react";
import { cn } from "./components/ui/utils";

type Tab = "audit" | "history" | "settings";

const tabs: { id: Tab; label: string; icon: typeof FolderSearch }[] = [
  { id: "audit", label: "Audit & Organize", icon: FolderSearch },
  { id: "history", label: "History", icon: History },
  { id: "settings", label: "Settings", icon: Settings },
];

export default function App() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [tab, setTab] = useState<Tab>("audit");
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    loadSettings().then(setSettings).catch((e) => setLoadError(String(e)));
  }, []);

  if (loadError) {
    return (
      <div className="flex h-full items-center justify-center p-8 text-sm text-destructive">
        Failed to start: {loadError}
      </div>
    );
  }
  if (!settings) {
    return <div className="flex h-full items-center justify-center text-muted-foreground">Loading…</div>;
  }

  if (!settings.onboarding_done) {
    return (
      <Onboarding
        onDone={() => {
          const next = { ...settings, onboarding_done: true };
          setSettings(next);
          void saveSettings(next);
        }}
      />
    );
  }

  return (
    <div className="flex h-full">
      <aside className="flex w-56 shrink-0 flex-col border-r bg-sidebar">
        <div className="flex items-center gap-2 px-4 py-5">
          <div className="flex size-8 items-center justify-center rounded-lg bg-primary">
            <Sparkles className="size-4 text-primary-foreground" />
          </div>
          <span className="font-semibold">TidyDesk</span>
        </div>
        <nav className="flex flex-col gap-1 px-2">
          {tabs.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              onClick={() => setTab(id)}
              className={cn(
                "flex items-center gap-2 rounded-md px-3 py-2 text-sm transition-colors",
                tab === id
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:bg-accent hover:text-accent-foreground",
              )}
            >
              <Icon className="size-4" />
              {label}
            </button>
          ))}
        </nav>
        <div className="mt-auto px-4 py-4 text-xs text-muted-foreground">
          Audit is always free.
          <br />
          Files are moved, never deleted.
        </div>
      </aside>
      <main className="min-w-0 flex-1 overflow-auto">
        {tab === "audit" && <AuditView settings={settings} />}
        {tab === "history" && <HistoryView />}
        {tab === "settings" && (
          <SettingsView key={JSON.stringify(settings)} settings={settings} onSaved={setSettings} />
        )}
      </main>
    </div>
  );
}
