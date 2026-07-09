import { useMemo } from "react";
import type { MovePlan } from "../lib/types";
import { formatBytes } from "../lib/ipc";
import { Checkbox } from "../components/ui/checkbox";
import { Badge } from "../components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "../components/ui/card";

const MAX_ROWS_PER_GROUP = 200;

interface Props {
  plan: MovePlan;
  selected: Set<number>;
  onChange: (next: Set<number>) => void;
}

interface Group {
  ruleName: string;
  reason: string;
  indices: number[];
  bytes: number;
}

export function PlanReview({ plan, selected, onChange }: Props) {
  const groups = useMemo<Group[]>(() => {
    const map = new Map<string, Group>();
    plan.moves.forEach((m, i) => {
      const g = map.get(m.rule_name) ?? {
        ruleName: m.rule_name,
        reason: m.reason,
        indices: [],
        bytes: 0,
      };
      g.indices.push(i);
      g.bytes += m.size;
      map.set(m.rule_name, g);
    });
    return [...map.values()].sort((a, b) => b.indices.length - a.indices.length);
  }, [plan]);

  const toggle = (index: number, on: boolean) => {
    const next = new Set(selected);
    if (on) next.add(index);
    else next.delete(index);
    onChange(next);
  };

  const toggleGroup = (g: Group, on: boolean) => {
    const next = new Set(selected);
    for (const i of g.indices) {
      if (on) next.add(i);
      else next.delete(i);
    }
    onChange(next);
  };

  return (
    <div className="space-y-4">
      {groups.map((g) => {
        const checkedCount = g.indices.filter((i) => selected.has(i)).length;
        const allChecked = checkedCount === g.indices.length;
        const overflow = g.indices.length - MAX_ROWS_PER_GROUP;
        return (
          <Card key={g.ruleName}>
            <CardHeader className="pb-2">
              <CardTitle className="flex items-center gap-3 text-base">
                <Checkbox
                  checked={allChecked}
                  onCheckedChange={(v) => toggleGroup(g, v === true)}
                  aria-label={`Select all ${g.ruleName}`}
                />
                {g.ruleName}
                <Badge variant="secondary">
                  {checkedCount}/{g.indices.length} files · {formatBytes(g.bytes)}
                </Badge>
              </CardTitle>
            </CardHeader>
            <CardContent className="pt-0">
              <div className="max-h-72 overflow-auto rounded-md border">
                <table className="w-full text-sm">
                  <tbody>
                    {g.indices.slice(0, MAX_ROWS_PER_GROUP).map((i) => {
                      const m = plan.moves[i];
                      return (
                        <tr key={i} className="border-b last:border-0 hover:bg-muted/40">
                          <td className="w-8 py-1.5 pl-3">
                            <Checkbox
                              checked={selected.has(i)}
                              onCheckedChange={(v) => toggle(i, v === true)}
                              aria-label={`Select ${m.source}`}
                            />
                          </td>
                          <td className="max-w-0 truncate py-1.5 pr-2 font-mono text-xs" title={m.source}>
                            {m.source}
                          </td>
                          <td className="w-6 text-center text-muted-foreground">→</td>
                          <td
                            className="max-w-0 truncate py-1.5 pr-2 font-mono text-xs text-muted-foreground"
                            title={m.destination}
                          >
                            {m.destination}
                          </td>
                          <td className="w-20 whitespace-nowrap pr-3 text-right text-xs text-muted-foreground">
                            {formatBytes(m.size)}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
                {overflow > 0 && (
                  <p className="px-3 py-2 text-xs text-muted-foreground">
                    …and {overflow} more files in this group (use the group checkbox to include or exclude them all).
                  </p>
                )}
              </div>
            </CardContent>
          </Card>
        );
      })}
    </div>
  );
}
