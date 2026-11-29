// node --experimental-strip-types --test src/lib/autoclear.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { clearPlan } from "./autoclear.ts";

const now = 1_000_000;
const rule = { doneSec: 15, stuckMin: 15 };

test("Done clears 15 s after it finished", () => {
  assert.deepEqual(clearPlan([{ id: "a", status: "done", updatedAt: now }], rule, now), [{ id: "a", inMs: 15_000 }]);
  assert.deepEqual(clearPlan([{ id: "a", status: "done", updatedAt: now - 10_000 }], rule, now), [{ id: "a", inMs: 5_000 }]);
  // Finished long ago (e.g. the island just started): clears at once.
  assert.deepEqual(clearPlan([{ id: "a", status: "done", updatedAt: now - 60_000 }], rule, now), [{ id: "a", inMs: 0 }]);
});

test("work in progress and idle are never cleared", () => {
  for (const status of ["working", "idle"]) {
    assert.deepEqual(clearPlan([{ id: "a", status, updatedAt: 0 }], rule, now), []);
  }
});

test("errors and needs-you use the minutes setting; a waiting permission keeps its session", () => {
  const list = [
    { id: "e", status: "error", updatedAt: now },
    { id: "n", status: "attention", updatedAt: now },
    { id: "p", status: "attention", updatedAt: now },
  ];
  assert.deepEqual(clearPlan(list, rule, now, new Set(["p"])), [
    { id: "e", inMs: 15 * 60_000 },
    { id: "n", inMs: 15 * 60_000 },
  ]);
});

test("0 means never, for each kind separately", () => {
  const list = [
    { id: "d", status: "done", updatedAt: now },
    { id: "e", status: "error", updatedAt: now },
  ];
  assert.deepEqual(clearPlan(list, { doneSec: 0, stuckMin: 15 }, now), [{ id: "e", inMs: 15 * 60_000 }]);
  assert.deepEqual(clearPlan(list, { doneSec: 5, stuckMin: 0 }, now), [{ id: "d", inMs: 5_000 }]);
});

test("a Done waiting for your answer stays", () => {
  const list = [
    { id: "q", status: "done", updatedAt: now, ask: { question: "Commit?", choices: ["Commit", "Not yet"] } },
    { id: "d", status: "done", updatedAt: now, ask: null },
  ];
  assert.deepEqual(clearPlan(list, rule, now), [{ id: "d", inMs: 15_000 }]);
});
