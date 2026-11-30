// node --experimental-strip-types --test src/lib/outline.test.ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { outlineCss, outlineVars } from "./outline.ts";
import type { Outline, Outlines } from "./settings.ts";

const base: Outline = {
  on: true,
  source: "custom",
  color: "#ff00aa",
  width: 2,
  transparency: 25,
  style: "dashed",
  placement: "inside",
  gap: 3,
  glow: 0,
};
const all = (pill: Partial<Outline> = {}, orb: Partial<Outline> = {}, more: Partial<Outlines> = {}): Outlines => ({
  pill: { ...base, ...pill },
  orb: { ...base, ...orb },
  orbSame: false,
  keepOpen: true,
  ...more,
});

test("inside: the line sits on the edge, drawn inwards", () => {
  const v = outlineVars(base, "pill");
  assert.equal(v["--ol-pill-w"], "2px");
  assert.equal(v["--ol-pill-in"], "2px");
  assert.equal(v["--ol-pill-out"], "0px");
  assert.equal(v["--ol-pill-offset"], "-2px");
  assert.equal(v["--ol-pill-style"], "dashed");
  assert.equal(v["--ol-pill-c"], "#ff00aa");
  assert.equal(v["--ol-pill-a"], "75%");
});

test("outside: the line sits the gap away, and the glow starts at the line", () => {
  const v = outlineVars({ ...base, placement: "outside", glow: 50 }, "orb");
  assert.equal(v["--ol-orb-in"], "0px");
  assert.equal(v["--ol-orb-out"], "2px");
  assert.equal(v["--ol-orb-offset"], "3px");
  assert.equal(v["--ol-orb-glow"], "0 0 13px 5px");
  assert.equal(v["--ol-orb-glow-a"], "37.5%");
});

test("off draws nothing, whatever the other values", () => {
  const v = outlineVars({ ...base, on: false, glow: 100, placement: "outside" }, "pill");
  assert.equal(v["--ol-pill-w"], "0px");
  assert.equal(v["--ol-pill-out"], "0px");
  assert.equal(v["--ol-pill-a"], "0%");
  assert.equal(v["--ol-pill-glow"], "0 0 0 0");
  assert.equal(v["--ol-pill-glow-a"], "0%");
});

test("accent and status use the accent as their base colour", () => {
  assert.equal(outlineVars({ ...base, source: "accent" }, "pill")["--ol-pill-c"], "var(--c-accent)");
  assert.equal(outlineVars({ ...base, source: "status" }, "pill")["--ol-pill-c"], "var(--c-accent)");
});

test("the side button copies the pill when orbSame is on", () => {
  const own = outlineCss(all({ color: "#111111" }, { color: "#222222", width: 4 }));
  assert.equal(own.vars["--ol-orb-c"], "#222222");
  assert.equal(own.vars["--ol-orb-w"], "4px");
  const same = outlineCss(all({ color: "#111111" }, { color: "#222222", width: 4, on: false }, { orbSame: true }));
  assert.equal(same.vars["--ol-orb-c"], "#111111");
  assert.equal(same.vars["--ol-orb-w"], "2px");
  assert.equal(same.data.olOrb, "custom");
});

test("root attributes: source per target, off when off, keep-open switch", () => {
  const d = outlineCss(all({ source: "status" }, { on: false }, { keepOpen: false })).data;
  assert.deepEqual(d, { olPill: "status", olOrb: "off", olOpen: "off" });
});
