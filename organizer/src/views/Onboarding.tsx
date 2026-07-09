import { useState } from "react";
import { Button } from "../components/ui/button";
import { Card, CardContent } from "../components/ui/card";
import { FolderSearch, ShieldCheck, Undo2 } from "lucide-react";

const steps = [
  {
    icon: FolderSearch,
    title: "Audit first, always",
    body: "TidyDesk scans the folders you pick — Desktop, Downloads, Documents — and shows you exactly how messy they are and what it would do about it. The audit never touches a single file.",
  },
  {
    icon: ShieldCheck,
    title: "You approve every move",
    body: "Nothing happens until you review the plan and press the button. Files are only ever moved into an “Organized” folder inside the folders you chose — never deleted, never overwritten.",
  },
  {
    icon: Undo2,
    title: "Everything is undoable",
    body: "Every organizing run is journaled. One click in History puts every file back exactly where it came from.",
  },
];

export function Onboarding({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState(0);
  const { icon: Icon, title, body } = steps[step];
  const last = step === steps.length - 1;
  return (
    <div className="flex h-full items-center justify-center bg-background p-8">
      <Card className="w-full max-w-lg">
        <CardContent className="flex flex-col items-center gap-6 p-10 text-center">
          <div className="flex size-16 items-center justify-center rounded-2xl bg-primary/10">
            <Icon className="size-8 text-primary" />
          </div>
          <div className="space-y-2">
            <h1 className="text-2xl font-semibold">{title}</h1>
            <p className="text-muted-foreground">{body}</p>
          </div>
          <div className="flex gap-1.5">
            {steps.map((_, i) => (
              <span
                key={i}
                className={`size-2 rounded-full ${i === step ? "bg-primary" : "bg-muted"}`}
              />
            ))}
          </div>
          <div className="flex w-full justify-between">
            <Button variant="ghost" onClick={onDone}>
              Skip
            </Button>
            <Button onClick={() => (last ? onDone() : setStep(step + 1))}>
              {last ? "Get started" : "Next"}
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
