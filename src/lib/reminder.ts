// When an event reminder is in the pill. Pure: tested in reminder.test.ts.
//
// The pill names an event from `minutes` before it starts. Once it has
// started, the reminder stays until the screen has been on for
// REMIND_AFTER_START_MS since the start (src-tauri/src/screen.rs says when it
// was on), and never after the event ends. So a reminder that comes due while
// you are away (screen off, locked, asleep) is still there when you come back,
// and goes three minutes later.
import type { Timed } from "./calendar";

/** When the screen was on: `[from, to]` as local ms, `to` null while it still is. */
export type ScreenSpans = [number, number | null][];

/** After an event starts, its reminder stays until the screen has been on this long. */
export const REMIND_AFTER_START_MS = 3 * 60_000;

/** How long the screen was on between `from` and `now`. Without spans
 *  (outside the app) the screen counts as on the whole time. */
export function screenOnFor(spans: ScreenSpans | null, from: number, now: number): number {
  if (!spans) return Math.max(0, now - from);
  let total = 0;
  for (const [a, b] of spans) {
    const start = Math.max(a, from);
    const end = Math.min(b ?? now, now);
    if (end > start) total += end - start;
  }
  return total;
}

/** One occurrence of an event (a moved event is a new one). */
export const reminderKey = (e: Pick<Timed, "id" | "startMs">) => `${e.id}@${e.startMs}`;

/** The event has started and the screen has been on long enough since. */
export function reminderOver(e: Timed, now: number, spans: ScreenSpans | null): boolean {
  return e.startMs <= now && screenOnFor(spans, e.startMs, now) >= REMIND_AFTER_START_MS;
}

const remindable = (e: Timed) => !e.allDay && !e.declined;

/** The timed (not all-day, not declined) event to mention in the pill:
 *  starting within `minutes`, or started and still to be seen (see above).
 *  `done` holds reminders already over (kept across restarts). */
export function soonEvent(
  events: Timed[],
  now: number,
  minutes: number,
  spans: ScreenSpans | null = null,
  done: Readonly<Record<string, number>> = {},
): Timed | null {
  if (minutes <= 0) return null;
  return (
    events
      .filter(
        (e) =>
          remindable(e) &&
          e.startMs - now <= minutes * 60_000 &&
          e.endMs > now &&
          !(reminderKey(e) in done) &&
          !reminderOver(e, now, spans),
      )
      .sort((a, b) => a.startMs - b.startMs)[0] ?? null
  );
}

/** When the next reminder comes up, so the island can wake for it while
 *  nothing else keeps its clock going. */
export function nextReminderAt(events: Timed[], now: number, minutes: number): number | null {
  if (minutes <= 0) return null;
  let next: number | null = null;
  for (const e of events) {
    const at = e.startMs - minutes * 60_000;
    if (remindable(e) && at > now && (next === null || at < next)) next = at;
  }
  return next;
}

/** Reminders that are over, kept (key → event end) so a restart does not
 *  bring one back; ended events are dropped. Null when nothing changed. */
export function updateDone(
  done: Readonly<Record<string, number>>,
  events: Timed[],
  now: number,
  spans: ScreenSpans | null,
): Record<string, number> | null {
  const next: Record<string, number> = {};
  let changed = false;
  for (const [key, end] of Object.entries(done)) {
    if (end > now) next[key] = end;
    else changed = true;
  }
  for (const e of events) {
    const key = reminderKey(e);
    if (remindable(e) && e.endMs > now && !(key in next) && reminderOver(e, now, spans)) {
      next[key] = e.endMs;
      changed = true;
    }
  }
  return changed ? next : null;
}
