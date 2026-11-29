// When a finished or stuck message leaves the island by itself.
// Settings → AI agents: "Done" clears after `doneSec` seconds (default 15),
// an error or "needs you" after `stuckMin` minutes; 0 = never. A session that
// is waiting on a permission prompt is never cleared (the prompt keeps it),
// and neither is a Done that ends with a question for you to answer.

export interface ClearableSession {
  id: string;
  status: string;
  /** ms since epoch of the last change. */
  updatedAt: number;
  /** A question Claude ended its turn with, waiting for your answer. */
  ask?: unknown;
}

export interface ClearRule {
  doneSec: number;
  stuckMin: number;
}

/** Sessions to clear, and in how many ms from `now` (0 = at once). */
export function clearPlan(
  sessions: ClearableSession[],
  rule: ClearRule,
  now: number,
  asking: ReadonlySet<string> = new Set(),
): { id: string; inMs: number }[] {
  const out: { id: string; inMs: number }[] = [];
  for (const s of sessions) {
    if (asking.has(s.id)) continue;
    let after = 0;
    if (s.status === "done") after = s.ask ? 0 : rule.doneSec * 1000;
    else if (s.status === "error" || s.status === "attention") after = rule.stuckMin * 60_000;
    if (!after) continue;
    out.push({ id: s.id, inMs: Math.max(0, s.updatedAt + after - now) });
  }
  return out;
}
