<!--
  Outline colour (Settings → Appearance → Outline). Like the colour row, the
  trigger shows the colour in use and opens the choices: follow the accent or
  the status colour, a few ready colours, or any colour from the picker or a
  hex code. Unlike text colours there is no contrast rule: it is only a line.
-->
<script lang="ts" module>
  /** Ready colours (saved as custom hex values, so they work in both themes). */
  export const OUTLINE_SWATCHES: [string, string][] = [
    ["#ffffff", "White"],
    ["#c4c9d4", "Silver"],
    ["#111111", "Black"],
    ["#ffd166", "Gold"],
    ["#ff9e6d", "Peach"],
    ["#ff5d73", "Red"],
    ["#ff8fc7", "Pink"],
    ["#c08bff", "Violet"],
    ["#7aa2ff", "Blue"],
    ["#5ad1e6", "Cyan"],
    ["#5be3a0", "Mint"],
    ["#b8e05a", "Lime"],
  ];
</script>

<script lang="ts">
  import { tick } from "svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import { isHex, luminance, token, type Theme } from "../../lib/theme";
  import type { Outline } from "../../lib/settings";
  import { dur, ease, gsap, reduced } from "../../lib/motion";
  import Row from "./Row.svelte";

  let {
    id,
    label,
    help = "",
    outline,
    theme,
    disabled = false,
    open,
    ontoggle,
    onchange,
  }: {
    /** Unique per row (ids for the panel and fields). */
    id: string;
    label: string;
    help?: string;
    outline: Outline;
    /** Re-reads the accent when the theme flips. */
    theme: Theme;
    disabled?: boolean;
    open: boolean;
    ontoggle: () => void;
    onchange: (patch: Pick<Outline, "source"> & Partial<Outline>) => void;
  } = $props();

  /** Text in the hex box while it isn't a usable colour yet (not saved). */
  let typing = $state<string | null>(null);
  const text = $derived(typing ?? outline.color.toUpperCase());
  const bad = $derived(typing !== null && !isHex(typing));
  let panel = $state<HTMLElement>();

  const accentHex = $derived((theme, token("--c-accent").toUpperCase()));
  const named = $derived(OUTLINE_SWATCHES.find(([hex]) => hex === outline.color.toLowerCase())?.[1]);
  const shown = $derived(
    outline.source === "accent"
      ? { name: "Accent", hex: accentHex, swatch: "var(--c-accent)" }
      : outline.source === "status"
        ? { name: "Status colour", hex: "Follows status", swatch: "" }
        : { name: named ?? "Custom", hex: outline.color.toUpperCase(), swatch: outline.color },
  );

  function pick(hex: string) {
    typing = null;
    onchange({ source: "custom", color: hex.toLowerCase() });
  }
  function typed(v: string) {
    typing = v;
    const t = v.trim();
    if (isHex(t)) onchange({ source: "custom", color: t.toLowerCase() });
  }
  const ink = (hex: string) => (luminance(hex) > 0.3 ? "var(--ink-on-light)" : "var(--ink-on-dark)");

  // The panel slides open with GSAP (fade only with Reduce motion).
  $effect(() => {
    if (!open) return;
    tick().then(() => {
      if (!panel) return;
      gsap.fromTo(
        panel,
        { height: reduced() ? "auto" : 0, autoAlpha: 0 },
        { height: "auto", autoAlpha: 1, duration: dur("fast"), ease: ease(), clearProps: "height" },
      );
    });
  });
</script>

<Row {label} {help} {disabled} note={bad ? "Enter # and six hex digits, for example #FFFFFF." : ""} noteIcon="alert" noteTone="err">
  <button
    class="trigger"
    aria-expanded={open && !disabled}
    aria-controls="{id}-panel"
    aria-label="{label}: {shown.name}, {shown.hex}. {open ? 'Close' : 'Open'} colour choices."
    {disabled}
    onclick={ontoggle}
  >
    <span class="swatch" class:status={outline.source === "status"} style:background={shown.swatch || null}></span>
    <span class="name">{shown.name}</span>
    <span class="hex tabular">{shown.hex}</span>
    <Icon name={open ? "chevronUp" : "chevronDown"} size={16} />
  </button>
  {#snippet below()}
    {#if open && !disabled}
      <div class="panel" id="{id}-panel" bind:this={panel}>
        <div class="group" role="radiogroup" aria-label="{label}: follow a colour">
          {#each [["accent", "Accent", "Your accent colour"], ["status", "Status colour", "Busy, Done or Error while one shows, else the accent"]] as [src, name, tip] (src)}
            {@const on = outline.source === src}
            <button class="chip" class:on role="radio" aria-checked={on} title={tip} onclick={() => onchange({ source: src as Outline["source"] })}>
              <span class="dot" class:status={src === "status"} style:background={src === "accent" ? "var(--c-accent)" : null}>
                {#if on}<Icon name="check" size={14} />{/if}
              </span>
              <span>{name}</span>
            </button>
          {/each}
        </div>
        <div class="swatches" role="radiogroup" aria-label="{label}: ready colours">
          {#each OUTLINE_SWATCHES as [hex, name] (hex)}
            {@const on = outline.source === "custom" && outline.color.toLowerCase() === hex}
            <button
              class="sw"
              class:on
              role="radio"
              aria-checked={on}
              aria-label={name}
              title="{name} {hex.toUpperCase()}"
              style:background={hex}
              style:color={ink(hex)}
              onclick={() => pick(hex)}
            >
              {#if on}<Icon name="check" size={14} />{/if}
            </button>
          {/each}
        </div>
        <div class="custom">
          <label for="{id}-picker">Any colour</label>
          <input
            id="{id}-picker"
            class="picker"
            type="color"
            value={isHex(outline.color) ? outline.color.toLowerCase() : "#ffffff"}
            oninput={(e) => pick(e.currentTarget.value)}
          />
          <input
            class="d-field hexfield"
            type="text"
            spellcheck="false"
            maxlength="7"
            placeholder="#RRGGBB"
            aria-label="{label}: hex code"
            value={text}
            aria-invalid={bad}
            oninput={(e) => typed(e.currentTarget.value)}
            onblur={() => !bad && (typing = null)}
          />
        </div>
      </div>
    {/if}
  {/snippet}
</Row>

<style>
  .trigger {
    flex: none;
    box-sizing: border-box;
    height: var(--size-control);
    padding: 0 var(--sp-10) 0 var(--sp-6);
    border-radius: var(--r-control);
    border: 1px solid var(--c-ctrl);
    background: var(--c-field);
    font-size: var(--fs-small);
    display: flex;
    align-items: center;
    gap: var(--sp-8);
  }
  .trigger:hover:not(:disabled) {
    background-image: linear-gradient(var(--c-hover), var(--c-hover));
  }
  .swatch {
    width: var(--size-swatch);
    height: var(--size-swatch);
    border-radius: var(--r-nav);
    box-shadow: inset 0 0 0 1px var(--c-line);
  }
  /* Status colour: the three status colours side by side. */
  .status {
    background: linear-gradient(135deg, var(--c-busy) 0 33%, var(--c-done) 33% 66%, var(--c-error) 66%);
  }
  .name {
    min-width: var(--size-number);
    text-align: left;
  }
  .hex {
    color: var(--c-muted);
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--sp-12);
    padding: var(--sp-12);
    border-radius: var(--r-control);
    background: var(--c-win);
    box-shadow: inset 0 0 0 1px var(--c-line);
    overflow: hidden;
  }
  .group,
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-8);
  }
  .chip {
    box-sizing: border-box;
    height: var(--size-button);
    padding: 0 var(--sp-12) 0 var(--sp-8);
    border-radius: var(--r-control);
    border: 1px solid var(--c-ctrl);
    background: var(--c-card);
    font-size: var(--fs-small);
    display: flex;
    align-items: center;
    gap: var(--sp-8);
  }
  .chip.on {
    border: var(--focus-width) solid var(--c-ink);
  }
  .dot {
    width: var(--size-preset-dot);
    height: var(--size-preset-dot);
    border-radius: var(--r-pill);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-on-dark);
  }
  .sw {
    box-sizing: border-box;
    width: var(--size-swatch);
    height: var(--size-swatch);
    padding: 0;
    border: 0;
    border-radius: var(--r-pill);
    box-shadow: inset 0 0 0 1px var(--c-line);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .sw.on {
    box-shadow:
      inset 0 0 0 1px var(--c-line),
      0 0 0 2px var(--c-win),
      0 0 0 calc(2px + var(--focus-width)) var(--c-ink);
  }
  .custom {
    display: flex;
    align-items: center;
    gap: var(--sp-12);
    flex-wrap: wrap;
  }
  label {
    font-size: var(--fs-small);
    color: var(--c-muted);
  }
  .picker {
    box-sizing: border-box;
    width: var(--size-control);
    height: var(--size-control);
    padding: var(--sp-2);
    border-radius: var(--r-control);
    border: 1px solid var(--c-ctrl);
    background: var(--c-field);
    cursor: pointer;
  }
  .picker::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  .picker::-webkit-color-swatch {
    border: 0;
    border-radius: var(--r-nav);
  }
  .hexfield {
    width: var(--size-hex-field);
    padding: 0 var(--sp-10);
  }
</style>
