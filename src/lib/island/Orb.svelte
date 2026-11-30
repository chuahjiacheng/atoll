<!--
  The side button: a small round island beside the pill. One click opens Ask,
  ready to type (the same as its hotkey; a second click closes it again).

  It sits outside the island's own outline, so the native click-through test
  needs to know where it is (shape.rs, `set_island_orb`). Rust works its place
  out from the pill's current move, so the button and its click area ride the
  pill's edge together while the pill grows and shrinks. Pointing at it never
  counts as pointing at the island, so it does not open the panel on hover.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { px } from "../theme";

  let {
    side,
    visible,
    busy = false,
    sizeKey = "",
    signal = null,
  }: {
    side: "left" | "right";
    /** Shown only beside the collapsed pill. */
    visible: boolean;
    /** Ask is writing an answer: the star turns slowly. */
    busy?: boolean;
    /** Changes with the island's size settings, so the click area re-fits. */
    sizeKey?: string;
    /** The pill's status, for an outline that follows the status colour. */
    signal?: "busy" | "done" | "error" | "accent" | null;
  } = $props();

  let hovered = $state(false);
  let pressed = $state(false);

  // Tell the native side where the button is (or that it is gone).
  $effect(() => {
    void sizeKey;
    const orb = visible ? { side: side === "left" ? -1 : 1, size: px("--pill-h"), gap: px("--orb-gap") } : null;
    invoke("set_island_orb", { orb }).catch(() => {});
    if (!visible) hovered = false;
  });
  onMount(() => {
    const un = listen<boolean>("orb-hover", (e) => (hovered = e.payload));
    return () => {
      un.then((f) => f());
      invoke("set_island_orb", { orb: null }).catch(() => {});
    };
  });

  function open() {
    invoke("island_open_tab", { tab: "ask" }).catch(() => {});
  }
</script>

<button
  type="button"
  class="orb {side}"
  class:shown={visible}
  class:hovered
  class:pressed
  class:busy
  aria-label="Ask AI"
  title="Ask AI"
  style:--ol-sig={signal ? `var(--c-${signal})` : "var(--c-accent)"}
  tabindex={visible ? 0 : -1}
  inert={!visible}
  onpointerdown={() => (pressed = true)}
  onpointerup={() => (pressed = false)}
  onpointerleave={() => (pressed = false)}
  onclick={open}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <defs>
      <linearGradient id="orb-blue" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="var(--c-orb-1)" />
        <stop offset="1" stop-color="var(--c-orb-2)" />
      </linearGradient>
    </defs>
    <path
      fill="url(#orb-blue)"
      d="M12 0q0 2.49.96 4.68.93 2.19 2.55 3.81t3.81 2.55Q21.51 12 24 12q-2.49 0-4.68.96-2.19.93-3.81 2.55t-2.55 3.81Q12 21.51 12 24q0-2.49-.96-4.68-.93-2.19-2.55-3.81t-3.81-2.55Q2.49 12 0 12q2.49 0 4.68-.96 2.19-.93 3.81-2.55t2.55-3.81Q12 2.49 12 0"
    />
  </svg>
</button>

<style>
  /* Outline colour (Settings → Appearance → Outline); registered so it fades. */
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
  .orb {
    --ol-c: var(--ol-orb-c, transparent);
    position: absolute;
    top: 0;
    width: var(--pill-h);
    height: var(--pill-h);
    padding: 0;
    border: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    cursor: pointer;
    background: rgba(var(--c-hull-rgb), var(--pill-alpha));
    box-shadow:
      var(--ol-orb-glow, 0 0 0 0) color-mix(in srgb, var(--ol-c) var(--ol-orb-glow-a, 0%), transparent),
      0 16px 40px var(--c-drop);
    /* Inside the edge (negative offset) or around it: drawn over the button. */
    outline: var(--ol-orb-w, 0px) var(--ol-orb-style, solid) color-mix(in srgb, var(--ol-c) var(--ol-orb-a, 0%), transparent);
    outline-offset: var(--ol-orb-offset, 0px);
    opacity: 0;
    transform: scale(0.6);
    pointer-events: none;
    transition:
      opacity calc(var(--dur-fast) / var(--speed)) var(--ease-settle),
      transform calc(var(--dur-slow) / var(--speed)) var(--ease-settle),
      --ol-c calc(var(--dur-slow) / var(--speed)) var(--ease-settle);
  }
  :global(:root[data-ol-orb="status"]) .orb { --ol-c: var(--ol-sig); }
  .orb.left { right: calc(100% + var(--orb-gap)); }
  .orb.right { left: calc(100% + var(--orb-gap)); }
  .orb.shown {
    opacity: 1;
    transform: scale(1);
    pointer-events: auto;
    /* arrive after the pill has settled back */
    transition-delay: calc(var(--dur-fast) / var(--speed));
  }
  .orb.shown.hovered { transform: scale(1.06); transition-delay: 0s; }
  .orb.shown.pressed { transform: scale(0.92); transition-delay: 0s; }
  .orb:focus-visible { outline: 2px solid var(--c-orb-2); outline-offset: 2px; }

  svg {
    width: 52%;
    height: 52%;
    overflow: visible;
    filter: drop-shadow(0 0 0 transparent);
    transition:
      transform calc(var(--dur-slow) / var(--speed)) var(--ease-settle),
      filter calc(var(--dur-fast) / var(--speed)) var(--ease-settle);
  }
  .hovered svg {
    transform: rotate(45deg) scale(1.08);
    filter: drop-shadow(0 0 6px color-mix(in srgb, var(--c-orb-2) 70%, transparent));
  }
  .busy svg { animation: turn 2.4s linear infinite; }
  @keyframes turn {
    0% { transform: rotate(0deg) scale(1); }
    50% { transform: rotate(180deg) scale(0.86); }
    100% { transform: rotate(360deg) scale(1); }
  }

  :global([data-reduce-motion="true"]) .orb,
  :global([data-reduce-motion="true"]) .orb svg {
    transition-property: opacity;
    animation: none;
  }
  :global([data-reduce-motion="true"]) .orb.shown { transform: none; }
  :global([data-reduce-motion="true"]) .hovered svg { transform: none; }
</style>
