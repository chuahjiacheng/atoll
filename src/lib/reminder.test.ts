// Run: node --experimental-strip-types --test src/lib/reminder.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { nextReminderAt, REMIND_AFTER_START_MS, reminderKey, screenOnFor, soonEvent, updateDone, type ScreenSpans } from "./reminder.ts";
import type { Timed } from "./calendar.ts";

const MIN = 60_000;
const S = 100 * MIN; // the event starts here

function ev(id: string, startMs: number, mins = 60, extra: Partial<Timed> = {}): Timed {
  return {
    id, calendarId: "c", title: id, start: "", end: "", allDay: false, location: null, meet: null, link: null, color: "", declined: false,
    startMs, endMs: startMs + mins * MIN, ...extra,
  };
}

const always: ScreenSpans = [[0, null]];
const title = (e: Timed | null) => e?.title ?? null;

test("screen time between two moments", () => {
  const spans: ScreenSpans = [[0, 100], [200, 300], [400, null]];
  // [from, now, on for]
  const rows: [number, number, number][] = [
    [0, 500, 100 + 100 + 100],
    [50, 250, 50 + 50],
    [150, 199, 0],
    [350, 450, 50],
    [600, 500, 0], // from after now
  ];
  for (const [from, now, want] of rows) assert.equal(screenOnFor(spans, from, now), want, `${from}..${now}`);
  // Outside the app nothing is known: counted as on.
  assert.equal(screenOnFor(null, 100, 400), 300);
});

test("with the screen on, the reminder runs from `minutes` before until 3 minutes after the start", () => {
  const events = [ev("standup", S)];
  // [now, shown]
  const rows: [number, string | null][] = [
    [S - 10 * MIN - 1, null],
    [S - 10 * MIN, "standup"],
    [S - 1, "standup"],
    [S, "standup"],
    [S + 3 * MIN - 1, "standup"],
    [S + 3 * MIN, null],
    [S + 4 * MIN, null], // the old rule kept it 5 minutes
  ];
  for (const [now, want] of rows) assert.equal(title(soonEvent(events, now, 10, always)), want, `at ${(now - S) / MIN} min`);
  assert.equal(REMIND_AFTER_START_MS, 3 * MIN);
});

test("a reminder that comes due while the screen is off waits for you", () => {
  const events = [ev("review", S, 120)];
  // Screen off from a minute before the start, back on 30 minutes after it.
  const spans: ScreenSpans = [[0, S - MIN], [S + 30 * MIN, null]];
  const rows: [number, string | null][] = [
    [S + 10 * MIN, "review"], // nobody has seen it yet
    [S + 30 * MIN, "review"], // back at the PC
    [S + 32 * MIN + 59_999, "review"],
    [S + 33 * MIN, null], // three minutes of screen time
  ];
  for (const [now, want] of rows) assert.equal(title(soonEvent(events, now, 10, spans)), want, `at ${(now - S) / MIN} min`);
});

test("screen time adds up across a lock or a sleep", () => {
  const events = [ev("call", S)];
  // On for one minute after the start, then locked 9 minutes, then on again.
  const spans: ScreenSpans = [[0, S + MIN], [S + 10 * MIN, null]];
  assert.equal(title(soonEvent(events, S + 10 * MIN + 2 * MIN - 1, 10, spans)), "call");
  assert.equal(title(soonEvent(events, S + 10 * MIN + 2 * MIN, 10, spans)), null);
});

test("a reminder ends with its event, seen or not", () => {
  const events = [ev("short", S, 20)];
  const spans: ScreenSpans = [[0, S - MIN], [S + 30 * MIN, null]];
  assert.equal(title(soonEvent(events, S + 19 * MIN, 10, spans)), "short");
  assert.equal(title(soonEvent(events, S + 20 * MIN, 10, spans)), null);
});

test("which event, and which never", () => {
  const first = ev("first", S);
  const second = ev("second", S + 5 * MIN);
  // The earlier one first; once it is over, the next.
  assert.equal(title(soonEvent([second, first], S + MIN, 10, always)), "first");
  assert.equal(title(soonEvent([second, first], S + 3 * MIN, 10, always)), "second");
  // All-day and declined events never show; nor anything when the pill option is off.
  assert.equal(soonEvent([ev("holiday", S, 24 * 60, { allDay: true })], S, 10, always), null);
  assert.equal(soonEvent([ev("nope", S, 60, { declined: true })], S, 10, always), null);
  assert.equal(soonEvent([first], S, 0, always), null);
  // A reminder already over (before a restart) stays gone.
  assert.equal(soonEvent([first], S + MIN, 10, always, { [reminderKey(first)]: first.endMs }), null);
  // Outside the app the screen counts as on.
  assert.equal(title(soonEvent([first], S + 2 * MIN, 10, null)), "first");
  assert.equal(soonEvent([first], S + 3 * MIN, 10, null), null);
});

test("the island wakes for the next reminder", () => {
  const events = [ev("b", S + 60 * MIN), ev("a", S), ev("x", S - 5 * MIN, 60, { declined: true }), ev("d", S, 1440, { allDay: true })];
  assert.equal(nextReminderAt(events, 0, 10), S - 10 * MIN);
  assert.equal(nextReminderAt(events, S - 10 * MIN, 10), S + 50 * MIN, "the one coming up now is not a wake-up");
  assert.equal(nextReminderAt(events, S + 50 * MIN, 10), null);
  assert.equal(nextReminderAt(events, 0, 0), null);
});

test("reminders that are over are remembered until their event ends", () => {
  const a = ev("a", S, 30);
  const b = ev("b", S + 10 * MIN, 30);
  // Not started, or started and not yet seen long enough: nothing to keep.
  assert.equal(updateDone({}, [a, b], S + 2 * MIN, always), null);
  // a is over.
  const kept = updateDone({}, [a, b], S + 3 * MIN, always);
  assert.deepEqual(kept, { [reminderKey(a)]: a.endMs });
  // Nothing new: no change.
  assert.equal(updateDone(kept!, [a, b], S + 4 * MIN, always), null);
  // b is over too; then a ends and is dropped.
  const both = updateDone(kept!, [a, b], S + 13 * MIN, always);
  assert.deepEqual(both, { [reminderKey(a)]: a.endMs, [reminderKey(b)]: b.endMs });
  assert.deepEqual(updateDone(both!, [b], S + 30 * MIN, always), { [reminderKey(b)]: b.endMs });
  // A moved event is a new reminder.
  assert.notEqual(reminderKey(a), reminderKey({ ...a, startMs: a.startMs + MIN }));
  // Declined and all-day events are never kept.
  assert.equal(updateDone({}, [ev("x", S, 60, { declined: true }), ev("y", S, 1440, { allDay: true })], S + 10 * MIN, always), null);
});
