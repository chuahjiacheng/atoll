// Settings → Appearance → Outline, turned into CSS variables and root data
// attributes. The island (Shell.svelte, Orb.svelte) and the Settings preview
// read them, so all three always draw the same line.
//
// Per target ("pill" or "orb"), on the root element:
//   --ol-<t>-w       line thickness (0px when off)
//   --ol-<t>-in      thickness when drawn inside the edge, else 0px
//   --ol-<t>-out     thickness when drawn outside the edge, else 0px
//   --ol-<t>-offset  outline-offset: -thickness inside, the gap outside
//   --ol-<t>-style   solid | dashed | dotted | double
//   --ol-<t>-c       the colour (custom hex or the accent; "status" is
//                    resolved per element from data-ol-<t>="status")
//   --ol-<t>-a       how much of the colour shows (100 - transparency) %
//   --ol-<t>-glow    "0 0 <blur> <spread>" for a box-shadow
//   --ol-<t>-glow-a  the glow's strength in %
import type { Outline, Outlines } from "./settings";

export type OutlineTarget = "pill" | "orb";

/** The glow reaches at most this far (px) at 100 %. */
const GLOW_REACH = 24;
/** ...and is at most this strong (% of the colour). */
const GLOW_MAX = 75;

const round = (n: number) => Math.round(n * 100) / 100;

/** CSS variables for one outline. */
export function outlineVars(o: Outline, target: OutlineTarget): Record<string, string> {
  const p = `--ol-${target}`;
  const w = o.on ? o.width : 0;
  const inside = o.placement === "inside";
  const glow = o.on ? o.glow : 0;
  // Inside, the light starts at the edge; outside, at the line.
  const spread = inside ? 0 : o.gap + w;
  return {
    [`${p}-w`]: `${w}px`,
    [`${p}-in`]: `${inside ? w : 0}px`,
    [`${p}-out`]: `${inside ? 0 : w}px`,
    [`${p}-offset`]: `${inside ? -w : o.gap}px`,
    [`${p}-style`]: o.style,
    [`${p}-c`]: o.source === "custom" ? o.color : "var(--c-accent)",
    [`${p}-a`]: `${o.on ? 100 - o.transparency : 0}%`,
    [`${p}-glow`]: glow ? `0 0 ${round(2 + (glow / 100) * (GLOW_REACH - 2))}px ${round(spread)}px` : "0 0 0 0",
    [`${p}-glow-a`]: `${round((glow / 100) * GLOW_MAX)}%`,
  };
}

/** The outline the side button actually uses. */
export function orbOutline(all: Outlines): Outline {
  return all.orbSame ? all.pill : all.orb;
}

/** Every outline variable, plus the root data attributes the CSS keys on. */
export function outlineCss(all: Outlines): { vars: Record<string, string>; data: Record<string, string> } {
  const orb = orbOutline(all);
  return {
    vars: { ...outlineVars(all.pill, "pill"), ...outlineVars(orb, "orb") },
    data: {
      olPill: all.pill.on ? all.pill.source : "off",
      olOrb: orb.on ? orb.source : "off",
      olOpen: all.keepOpen ? "on" : "off",
    },
  };
}
