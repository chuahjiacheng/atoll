<!--
  The island's glass body. Its outline morphs between a floating pill, a peek
  and the expanded panel, with the status glow around it. The pill is as wide
  as its content (docs/contracts/width-contract.md).

  Smoothness: the pill, peek and panel are three layers stacked in the shell,
  each laid out at its final size and centred. Morphing only resizes the
  (otherwise empty) shell on a spring and cross-fades the layers, so nothing
  inside is laid out again on any frame, text never reflows mid-move, and the
  panel stays mounted between opens. The shell grows and shrinks evenly
  around its centre, revealing or covering the content from both sides.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { onMount, tick } from "svelte";
  import { Glass } from "glisse";
  import { dur, ease, gsap, reduced } from "../motion";
  import { px } from "../theme";
  import { react } from "../glass/bridge";
  import { ShapeSpring, type Shape, type ShapeSegment, type SpringFrame } from "./spring";
  import { metrics } from "./metrics";
  import { sendMotion, startClock } from "./native";

  export type ShellMode = "pill" | "peek" | "panel" | "mini";
  export type Signal = "busy" | "done" | "error" | "accent" | null;

  let {
    mode,
    pillW,
    miniW = 420,
    quiet = false,
    signal = null,
    progress = null,
    sizeKey = "",
    pill,
    peek,
    panel,
    mini,
    el = $bindable(),
  }: {
    mode: ShellMode;
    /** How wide the collapsed pill should be (px), resolved from its width contract. */
    pillW: number;
    /** Width of the compact Ask window (px). */
    miniW?: number;
    /** The pill shows no text (idle): it may be more see-through. */
    quiet?: boolean;
    signal?: Signal;
    /** Changes whenever the island's size settings do, so the outline re-fits
     *  to the new size tokens without waiting for the next open or close. */
    sizeKey?: string;
    /** 0..1: thin progress line along the pill's bottom edge (music). */
    progress?: number | null;
    pill: Snippet;
    peek?: Snippet;
    /** Rendered once, then kept (hidden) so reopening costs nothing. */
    panel?: Snippet;
    /** The compact Ask window opened from the side button. */
    mini?: Snippet;
    el?: HTMLDivElement;
  } = $props();

  let glassBox = $state<HTMLSpanElement>();
  let layers: Record<ShellMode, HTMLDivElement | undefined> = $state({ pill: undefined, peek: undefined, panel: undefined, mini: undefined });
  let lastSignal = $state<Exclude<Signal, null>>("busy");

  function target(m: ShellMode): Shape {
    const roundness = px("--roundness");
    if (m === "panel") return { w: px("--panel-w"), h: px("--panel-h"), r: px("--r-panel") * roundness };
    if (m === "mini") return { w: miniW, h: px("--ask-mini-h"), r: px("--r-peek") * roundness };
    if (m === "peek") return { w: px("--size-peek-w"), h: layers.peek?.offsetHeight ?? 0, r: px("--r-peek") * roundness };
    const h = px("--pill-h");
    return { w: pillW, h, r: (h / 2) * roundness };
  }

  /** Spring stiffness (1/s) for a move, scaled by the user's animation speed. */
  function stiffness(name: "expand" | "collapse" | "grow" | "shrink") {
    return px(`--spring-${name}`) * (px("--speed") || 1);
  }

  /** The glass only re-fits at the start and end of a move: it takes the larger size meanwhile. */
  let glassSize = { w: 0, h: 0 };
  function fitGlass(width: number, height: number, radius: number) {
    if (!glassBox) return;
    gsap.set(glassBox, { width, height, borderRadius: radius });
    glassSize = { w: width, h: height };
  }

  // ---------- the shape ----------
  // Width, height and corner radius ride one spring (spring.ts). A frame loop
  // exists only while the shape is moving; at rest nothing is scheduled.
  let spring: ShapeSpring | null = null;
  function paint(f: SpringFrame) {
    if (!el) return;
    // Corners never exceed half the height, so a pill stays a pill all the way.
    const r = Math.max(0, Math.min(f.pos.r, f.pos.h / 2));
    el.style.width = `${f.pos.w}px`;
    el.style.height = `${f.pos.h}px`;
    el.style.borderRadius = `${r}px`;
    if (f.rest) fitGlass(f.pos.w, f.pos.h, r);
    metrics.onFrame(f, spring?.retargets ?? 0);
  }
  onMount(() => {
    startClock();
    // The island's place in its window can change without its size changing
    // (the window is resized or zoomed): tell the native side where it is now.
    const moved = () => spring && !spring.running && publish(spring.segment);
    window.addEventListener("resize", moved);
    return () => {
      window.removeEventListener("resize", moved);
      spring?.stop();
    };
  });

  /**
   * Every move, and every rest position, goes to the native side once
   * (native.ts). The glass under the island and the hover test then follow
   * the shape from the same formula and clock, with no per-frame messages.
   * The island's centre line and top are read here, once per move: it grows
   * and shrinks evenly around that line.
   */
  function publish(segment: ShapeSegment) {
    if (!el) return;
    const r = el.getBoundingClientRect();
    sendMotion(segment, r.left + r.width / 2, r.top, px("--size-hover-min"));
  }

  /**
   * Move the shape. `large` = a peek or the panel. The move starts at once:
   * the glass layer no longer draws a lit rim, so growing it costs a plain
   * repaint (it used to be a rim redraw of up to 69 ms, and the spring waited
   * 3-5 frames for that, which showed as the island freezing before opening).
   */
  function moveTo(to: Shape, omega: number, large = false) {
    if (!spring) return;
    if (reduced()) {
      // Reduce motion: the shape is simply there; the content cross-fades.
      spring.jump(to);
      return;
    }
    const at = spring.now().pos;
    // Pill-to-pill moves borrow one size the glass has already drawn (the
    // widest pill, warmed at start-up) instead of a new in-between size, so no
    // rim is redrawn mid-move; the exact fit happens once the shape is at rest.
    const w = Math.max(at.w, to.w, large ? 0 : px("--status-w"));
    const h = Math.max(at.h, to.h);
    fitGlass(w, h, to.r);
    spring.to(to, omega);
  }

  /** The dev overlay sits under the island. Set on the overlay itself, never
   *  on :root, where a changed custom property restyles the whole page
   *  (measured 5-8 ms at the start of every move). */
  function showHeight(h: number) {
    document.querySelector<HTMLElement>(".dev")?.style.setProperty("--island-h", `${h}px`);
  }

  let shown: ShellMode = "pill";
  $effect(() => {
    const m = mode;
    void pillW;
    void miniW;
    void sizeKey;
    if (!el) return;
    tick().then(() => {
      if (!el) return;
      const to = target(m);
      const prev = shown;
      shown = m;
      showHeight(to.h);
      if (!spring) {
        spring = new ShapeSpring(to, paint, publish);
        spring.jump(to);
        for (const k of ["pill", "peek", "panel", "mini"] as ShellMode[]) if (layers[k]) gsap.set(layers[k]!, { autoAlpha: k === m ? 1 : 0 });
        return;
      }
      // Any layer that is neither leaving nor arriving stays hidden. Its
      // pending fades are cancelled too: a quick open-then-close must not let
      // a delayed fade-in bring the panel back over the pill.
      for (const k of ["pill", "peek", "panel", "mini"] as ShellMode[]) {
        if (layers[k] && k !== prev && k !== m) gsap.set(layers[k]!, { autoAlpha: 0, y: 0, overwrite: true });
      }
      const name = m === "panel" || m === "mini" ? "expand" : m === "peek" ? "peek" : prev === "pill" ? "slow" : "collapse";
      const d = dur(name);
      const move = m !== "pill" ? "expand" : prev !== "pill" ? "collapse" : to.w >= spring.target.w ? "grow" : "shrink";
      moveTo(to, stiffness(move), m !== "pill");
      if (prev !== m) {
        const out = layers[prev];
        const inn = layers[m];
        // overwrite: true kills every tween on the layer, including one still waiting on its delay.
        if (out) gsap.to(out, { autoAlpha: 0, y: 0, duration: dur("fast") * 0.75, ease: "power1.out", overwrite: true });
        if (inn) {
          gsap.fromTo(
            inn,
            { autoAlpha: 0, y: reduced() || m === "pill" ? 0 : -6 },
            // Moves now start at speed, so the new content can follow sooner.
            { autoAlpha: 1, y: 0, duration: dur("slow"), delay: m === "pill" ? d * 0.3 : d * 0.15, ease: ease(), overwrite: true },
          );
        }
      }
    });
  });

  // Once the panel exists, let the glass fit the panel size once in the background
  // (and back), so the first real open doesn't pay for it.
  let warmed = false;
  $effect(() => {
    if (warmed || !layers.panel || !glassBox || !el) return;
    warmed = true;
    const quiet = () => shown === "pill" && !spring?.running;
    requestAnimationFrame(() => {
      fitGlass(px("--panel-w"), px("--panel-h"), px("--r-panel") * px("--roundness"));
      setTimeout(() => {
        if (!quiet()) return;
        // The widest pill too: every pill-to-pill move borrows this size.
        const t = target("pill");
        fitGlass(Math.max(t.w, px("--status-w")), t.h, t.r);
        setTimeout(() => quiet() && fitGlass(t.w, t.h, t.r), 250);
        // The pill is often moving (Claude's status text changes): wait for a still moment.
        let tries = 0;
        const warmWhenQuiet = () => (quiet() ? warmPanel() : ++tries < 60 && setTimeout(warmWhenQuiet, 500));
        setTimeout(warmWhenQuiet, 500);
      }, 250);
    });
  });

  /**
   * Draw the panel once, invisibly, so the first real open doesn't pay for it.
   * Hidden and clipped inside the pill, its tab (content-visibility: auto) is
   * never styled, laid out, painted or rastered, so all of that used to land
   * on the first open: about 45 ms on the page and a 54 ms compositor frame
   * (measured 2026-11-30). For three frames the clip is lifted and the panel
   * shows at 0.4 % opacity (invisible, and inert, so nothing can be clicked).
   */
  function warmPanel() {
    const layer = layers.panel;
    if (!layer || !el || reduced()) return;
    const shell = el;
    shell.classList.add("warming");
    gsap.set(layer, { autoAlpha: 0.004 });
    let frames = 0;
    const next = () => {
      if (++frames < 3 && shown === "pill") return void requestAnimationFrame(next);
      shell.classList.remove("warming");
      // An open that began meanwhile owns the layer's fade: leave it alone.
      if (shown !== "panel") gsap.set(layer, { autoAlpha: 0, overwrite: true });
    };
    requestAnimationFrame(next);
  }

  // Peeks grow with their content (e.g. the typed-reply field opening).
  $effect(() => {
    const layer = layers.peek;
    if (mode !== "peek" || !layer || !el) return;
    const observer = new ResizeObserver(() => {
      if (mode !== "peek" || !el || !layer || shown !== "peek") return;
      const to = target("peek");
      if (spring && Math.abs(to.h - spring.target.h) < 0.5) return;
      showHeight(to.h);
      moveTo(to, stiffness("grow"), true);
    });
    observer.observe(layer);
    return () => observer.disconnect();
  });

  // Corners can change without the size changing (Corner roundness), and the
  // island can move in its window (Y position): the main effect above runs on
  // `sizeKey` and ends in a rest position, which `publish` sends on.

  // Status glow fades in and out (DESIGN.md: a glow is news).
  $effect(() => {
    if (signal) lastSignal = signal;
    if (!el) return;
    gsap.to(el, { "--glow": signal ? 1 : 0, duration: dur("slow"), ease: ease(), overwrite: "auto" });
  });

  /** Outline colour when it follows the status (Settings → Outline → Status
   *  colour): the status showing now, else the accent. Set on the shell and
   *  its rim only (the property doesn't inherit, so nothing inside restyles). */
  const outlineSig = $derived(signal ? `var(--c-${signal})` : "var(--c-accent)");
</script>

<div class="shell {mode}" class:text={mode !== "pill" || !quiet} data-signal={signal ?? lastSignal} style:--ol-sig={outlineSig} bind:this={el}>
  <!-- glisse Liquid Glass body (rim light), tinted with the hull. -->
  <span class="glass-box" bind:this={glassBox}>
    <span class="glass-host" use:react={{ component: Glass, props: { className: "shell-glass" } }}></span>
  </span>

  <div class="layer pill-layer" style:--w="{pillW}px" bind:this={layers.pill} inert={mode !== "pill"}>
    {@render pill()}
  </div>
  {#if peek}
    <div class="layer peek-layer" bind:this={layers.peek} inert={mode !== "peek"}>
      {@render peek()}
    </div>
  {/if}
  {#if panel}
    <div class="layer panel-layer" bind:this={layers.panel} inert={mode !== "panel"}>
      {@render panel()}
    </div>
  {/if}

  {#if mini}
    <div class="layer mini-layer" style:--w="{miniW}px" bind:this={layers.mini} inert={mode !== "mini"}>
      {@render mini()}
    </div>
  {/if}

  {#if progress !== null && mode === "pill"}
    <span class="progress" aria-hidden="true"><span style="transform: scaleX({Math.min(1, Math.max(0, progress))})"></span></span>
  {/if}

  <!-- An outline drawn inside the edge, over the glass and the content. -->
  <span class="rim" aria-hidden="true" style:--ol-sig={outlineSig}></span>
</div>

<style>
  @property --glow {
    syntax: "<number>";
    inherits: false;
    initial-value: 0;
  }
  @property --sig {
    syntax: "<color>";
    inherits: false;
    initial-value: transparent;
  }
  /* Outline colour (Settings → Appearance → Outline), on the shell and its rim. */
  @property --ol-c {
    syntax: "<color>";
    inherits: false;
    initial-value: transparent;
  }
  @property --ol-sig {
    syntax: "<color>";
    inherits: false;
    initial-value: transparent;
  }
  .shell {
    --glow: 0;
    --ol-c: var(--ol-pill-c, transparent);
    position: relative;
    overflow: hidden;
    box-sizing: border-box;
    color: var(--c-ink);
    box-shadow:
      0 0 0 calc(var(--glow-spread) * var(--glow)) var(--sig),
      0 0 0 calc(var(--glow-gap) * var(--glow)) rgba(var(--c-hull-rgb), var(--glow)),
      0 0 calc(var(--glow-blur) * var(--glow)) calc(var(--glow-size) * var(--glow))
        color-mix(in srgb, var(--sig) calc(var(--glow-strength) * var(--glow)), transparent),
      /* the outline's glow (0 0 0 0 when it has none) */
      var(--ol-pill-glow, 0 0 0 0) color-mix(in srgb, var(--ol-c) var(--ol-pill-glow-a, 0%), transparent),
      /* drop shadow only: no inset highlight or hairline on the edge */
      0 16px 40px var(--c-drop);
    /* An outline outside the edge (its own outline is never clipped by overflow). */
    outline: var(--ol-pill-out, 0px) var(--ol-pill-style, solid) color-mix(in srgb, var(--ol-c) var(--ol-pill-a, 0%), transparent);
    outline-offset: var(--ol-pill-offset, 0px);
    transition:
      --sig calc(var(--dur-slow) / var(--speed)) var(--ease-settle),
      --ol-c calc(var(--dur-slow) / var(--speed)) var(--ease-settle);
  }
  /* An outline inside the edge: a layer over everything in the shell, since
     the shell's own outline would be painted under its glass and content. */
  .rim {
    --ol-c: var(--ol-pill-c, transparent);
    position: absolute;
    inset: 0;
    z-index: 3;
    box-sizing: border-box;
    border-radius: inherit;
    border: var(--ol-pill-in, 0px) var(--ol-pill-style, solid) color-mix(in srgb, var(--ol-c) var(--ol-pill-a, 0%), transparent);
    pointer-events: none;
    transition: --ol-c calc(var(--dur-slow) / var(--speed)) var(--ease-settle);
  }
  :global(:root[data-ol-pill="status"]) .shell,
  :global(:root[data-ol-pill="status"]) .rim {
    --ol-c: var(--ol-sig);
  }
  /* "Keep it while open" off: the line fades out whenever the island isn't the pill. */
  :global(:root[data-ol-open="off"]) .shell:not(.pill),
  :global(:root[data-ol-open="off"]) .shell:not(.pill) > .rim {
    --ol-c: transparent;
  }
  /* Warm-up only (warmPanel): let the invisible panel draw outside the pill. */
  .shell.warming { overflow: visible; }
  /* The hull's opacity per mode, set on the glass element itself: as a custom
     property on .shell it was inherited by every element inside, so each mode
     change restyled the whole panel (~10 ms per open, measured 2026-11-30). */
  .shell :global(.shell-glass.lg-glass) { --shell-alpha: var(--hull-alpha); }
  .shell.text :global(.shell-glass.lg-glass) { --shell-alpha: var(--pill-alpha); }
  .shell.panel :global(.shell-glass.lg-glass),
  .shell.mini :global(.shell-glass.lg-glass) { --shell-alpha: var(--panel-alpha); }
  .shell.peek :global(.shell-glass.lg-glass) { --shell-alpha: 1; }
  .shell[data-signal="busy"] { --sig: var(--c-busy); }
  .shell[data-signal="done"] { --sig: var(--c-done); }
  .shell[data-signal="error"] { --sig: var(--c-error); }
  .shell[data-signal="accent"] { --sig: var(--c-accent); }

  .glass-box {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    overflow: hidden;
    pointer-events: none;
  }
  .glass-host { display: contents; }

  /* Layers at their final size, centred at the top: the shell clips them
     evenly on both sides while it morphs. (Centred with a margin, not a
     transform: GSAP owns the layers' transforms.) */
  .layer {
    position: absolute;
    top: 0;
    left: 50%;
    width: var(--w);
    margin-left: calc(var(--w) / -2);
    box-sizing: border-box;
    z-index: 1;
  }
  /* The pill's content is anchored to the island's left edge, not centred: its
     leading mark (Pip, album art, timer ring) rides that edge as the island
     grows, and the text is uncovered by the right edge. Centred, the leading
     mark hopped sideways and was clipped whenever the content got wider.
     The leaving and arriving contents share one cell while they cross-fade. */
  .pill-layer {
    left: 0;
    margin-left: 0;
    height: var(--pill-h);
    display: grid;
    justify-items: start;
  }
  .pill-layer > :global(*) { grid-area: 1 / 1; }
  .peek-layer { --w: var(--size-peek-w); }
  .panel-layer { --w: var(--panel-w); height: var(--panel-h); }
  .mini-layer { height: var(--ask-mini-h); }
  /* The panel is built in the background after start-up (and peeks appear
     later too): they start hidden, and only GSAP's fade shows them. */
  .peek-layer,
  .panel-layer,
  .mini-layer {
    visibility: hidden;
    opacity: 0;
  }

  .progress {
    position: absolute;
    left: var(--sp-16);
    right: var(--sp-16);
    bottom: var(--sp-4);
    height: var(--sp-2);
    border-radius: var(--r-pill);
    background: var(--c-track);
    overflow: hidden;
    z-index: 2;
  }
  .progress span {
    display: block;
    height: 100%;
    background: var(--c-accent);
    transform-origin: left;
  }
</style>
