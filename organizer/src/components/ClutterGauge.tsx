interface Props {
  score: number; // 0 (tidy) .. 100 (chaos)
  size?: number;
}

function tone(score: number) {
  if (score < 30) return { stroke: "#16a34a", label: "Pretty tidy" };
  if (score < 60) return { stroke: "#d97706", label: "Getting messy" };
  return { stroke: "#dc2626", label: "Cluttered" };
}

export function ClutterGauge({ score, size = 160 }: Props) {
  const r = 62;
  const c = 2 * Math.PI * r;
  const filled = (Math.min(score, 100) / 100) * c;
  const { stroke, label } = tone(score);
  return (
    <div className="flex flex-col items-center gap-1">
      <svg width={size} height={size} viewBox="0 0 160 160" role="img" aria-label={`Clutter score ${score} out of 100`}>
        <circle cx="80" cy="80" r={r} fill="none" strokeWidth="14" className="stroke-muted" />
        <circle
          cx="80"
          cy="80"
          r={r}
          fill="none"
          strokeWidth="14"
          stroke={stroke}
          strokeLinecap="round"
          strokeDasharray={`${filled} ${c - filled}`}
          transform="rotate(-90 80 80)"
        />
        <text x="80" y="76" textAnchor="middle" className="fill-foreground" fontSize="34" fontWeight="600">
          {score}
        </text>
        <text x="80" y="100" textAnchor="middle" className="fill-muted-foreground" fontSize="12">
          / 100
        </text>
      </svg>
      <span className="text-sm text-muted-foreground">{label}</span>
    </div>
  );
}
