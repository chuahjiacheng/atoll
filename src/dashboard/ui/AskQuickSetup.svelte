<!--
  Settings → Ask → Quick setup (ask-assistant). Everything a new user needs,
  one click each:
  - On this PC: "Set it all up" installs Ollama (download with progress,
    signature check, silent install), installs the recommended model and
    switches Ask to it. Other recommended models install with one click.
  - Gemini, Groq, Tavily: the button opens the key page and Atoll watches the
    clipboard: copy the key there and it is checked and saved by itself.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import GButton from "../../lib/glass/GButton.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import {
    AI_STUDIO_KEYS,
    GROQ_KEYS,
    TAVILY_KEYS,
    askApi,
    onSetup,
    setupApi,
    type SetupEvent,
    type SetupStatus,
  } from "../../lib/ask";
  import type { Settings } from "../../lib/settings";
  import { change, toast } from "../store.svelte";
  import Row from "./Row.svelte";
  import Badge from "./Badge.svelte";

  let { s }: { s: Settings } = $props();

  type Cloud = "gemini" | "groq" | "tavily";
  const CLOUD: Record<Cloud, { name: string; url: string; what: string; looks: string }> = {
    gemini: { name: "Gemini", url: AI_STUDIO_KEYS, what: "Google's free models: the smartest, reads pictures.", looks: "AIza…" },
    groq: { name: "Groq", url: GROQ_KEYS, what: "Very fast free models; a backup when Gemini is busy.", looks: "gsk_…" },
    tavily: { name: "Web search (Tavily)", url: TAVILY_KEYS, what: "1,000 free web searches a month for the Web button.", looks: "tvly-…" },
  };

  let status = $state<SetupStatus | null>(null);
  let keys = $state<Record<Cloud, boolean>>({ gemini: false, groq: false, tavily: false });
  /** Latest progress per target ("ollama" or a model name). */
  let progress = $state<Record<string, SetupEvent>>({});
  /** "Set it all up" is running: install Ollama → model → switch Ask to it. */
  let auto = $state(false);
  /** Waiting for a copied key of this kind. */
  let watching = $state<Cloud | null>(null);

  async function refresh() {
    status = await setupApi.status();
    const [g, q, t] = await Promise.all([askApi.keyStatus(), askApi.groqKeyStatus(), askApi.searchKeyStatus("tavily")]);
    keys = { gemini: g.hasKey, groq: q.hasKey, tavily: t.hasKey };
  }

  onMount(() => {
    refresh();
    const un = onSetup(async (e) => {
      progress = { ...progress, [e.target]: e };
      if (e.step === "error") {
        toast(e.message, true);
        if (e.target === "ollama" || e.target === status?.suggested) auto = false;
      }
      if (e.target === "ollama" && e.step === "done") {
        await refresh();
        if (auto && status) install(status.suggested);
      } else if (e.step === "done" && status?.catalog.some((m) => m.name === e.target)) {
        await refresh();
        if (auto) {
          auto = false;
          use(e.target);
        } else toast(`${e.target} is ready`);
      } else if (e.step === "saved" && e.target in CLOUD) {
        watching = null;
        await refresh();
        const k = e.target as Cloud;
        toast(`${CLOUD[k].name} key saved from your clipboard`);
        // A first cloud key becomes the main choice if nothing is set up yet.
        if (k === "gemini" && s.ask.provider !== "ollama") change("ask.provider", "gemini");
        if (k === "groq" && !keys.gemini && s.ask.provider !== "ollama") change("ask.provider", "groq");
      }
    });
    return () => {
      un.then((f) => f());
      setupApi.stopWatch();
    };
  });

  const busy = (target: string) => {
    const p = progress[target];
    return !!p && !["done", "error", "saved"].includes(p.step);
  };
  const ollamaBusy = $derived(busy("ollama"));

  function pct(e: SetupEvent | undefined): number {
    return e && e.totalBytes ? Math.min(100, Math.round((e.doneBytes / e.totalBytes) * 100)) : 0;
  }
  function gb(n: number): string {
    return n >= 1e9 ? `${(n / 1e9).toFixed(2)} GB` : `${Math.round(n / 1e6)} MB`;
  }
  function stepText(e: SetupEvent): string {
    if (e.step === "downloading" || e.step === "pulling") return e.totalBytes ? `${gb(e.doneBytes)} of ${gb(e.totalBytes)}` : "Starting the download…";
    return e.message;
  }

  /** One click: whatever is missing, in order. */
  function setUpAll() {
    if (!status) return;
    auto = true;
    if (!status.ollamaInstalled) setupApi.installOllama();
    else if (!status.installed.includes(status.suggested)) install(status.suggested);
    else {
      auto = false;
      use(status.suggested);
    }
  }

  function install(model: string) {
    progress = { ...progress, [model]: { target: model, step: "pulling", doneBytes: 0, totalBytes: 0, message: "" } };
    setupApi.pull(model);
  }

  function use(model: string) {
    change("ask.provider", "ollama");
    change("ask.ollamaModel", model);
    toast(`Ask now answers on this PC with ${model}`);
  }

  function getKey(k: Cloud) {
    watching = k;
    setupApi.watchKey(k);
    askApi.openLink(CLOUD[k].url).catch((e) => toast(String(e), true));
  }

  const localReady = $derived(!!status?.ollamaRunning && status.installed.some((m) => m === (s.ask.ollamaModel || status?.suggested)));
</script>

<!-- On this PC -->
<Row
  label="On this PC (Ollama)"
  size="big"
  icon="laptop"
  help={!status
    ? "Checking…"
    : ollamaBusy
      ? stepText(progress.ollama)
      : !status.ollamaInstalled
        ? "Free, unlimited and private: answers come from a model on your PC. One click installs Ollama (about 2 GB) and the recommended model (3 GB)."
        : !status.ollamaRunning
          ? "Ollama is installed but not running. Ask starts it by itself when needed."
          : localReady && s.ask.provider === "ollama"
            ? `Ask is answering on this PC with ${s.ask.ollamaModel || status.suggested}.`
            : "Ollama is running. Pick a model below, or set it all up in one click."}
>
  {#if status?.ollamaRunning && localReady && s.ask.provider === "ollama"}
    <Badge kind="connected" />
  {:else}
    <GButton
      label={auto ? "Setting up…" : "Set it all up"}
      icon="download"
      iconSize={16}
      variant="filled"
      disabled={!status || auto || ollamaBusy}
      onclick={setUpAll}
    />
  {/if}
</Row>
{#if ollamaBusy && progress.ollama?.totalBytes}
  <div class="bar" role="progressbar" aria-label="Installing Ollama" aria-valuenow={pct(progress.ollama)} aria-valuemin={0} aria-valuemax={100}>
    <span style:width="{pct(progress.ollama)}%"></span>
  </div>
{/if}

{#if status?.ollamaInstalled}
  {#each status.catalog as m (m.name)}
    {@const have = status.installed.includes(m.name)}
    {@const p = progress[m.name]}
    {@const pulling = busy(m.name)}
    {@const current = s.ask.provider === "ollama" && (s.ask.ollamaModel || status.suggested) === m.name}
    {@const tight = status.ramGb > 0 && status.ramGb < m.minRamGb}
    <Row
      label="{m.title}{m.name === status.suggested ? ' · recommended' : ''}"
      help={pulling && p
        ? `Downloading: ${stepText(p)}`
        : `${m.blurb} ${m.downloadGb} GB download.${tight ? ` Needs about ${m.minRamGb} GB of memory; this PC has ${status.ramGb} GB.` : ""}`}
    >
      {#if current && have}
        <Badge kind="connected" />
      {:else if have}
        <GButton label="Use" onclick={() => use(m.name)} />
      {:else if pulling}
        <span class="pct tabular">{pct(p)}%</span>
        <GButton label="Cancel" onclick={() => { setupApi.cancelPull(); progress = { ...progress, [m.name]: { ...p!, step: "error" } }; auto = false; }} />
      {:else}
        <GButton label="Install" icon="download" iconSize={16} disabled={!status.ollamaRunning && !status.ollamaInstalled} onclick={() => install(m.name)} />
      {/if}
    </Row>
    {#if pulling && p?.totalBytes}
      <div class="bar" role="progressbar" aria-label="Installing {m.title}" aria-valuenow={pct(p)} aria-valuemin={0} aria-valuemax={100}>
        <span style:width="{pct(p)}%"></span>
      </div>
    {/if}
  {/each}
{/if}

<!-- Cloud keys -->
{#each Object.entries(CLOUD) as [k, c] (k)}
  {@const key = k as Cloud}
  <Row
    label={c.name}
    size="big"
    icon={key === "tavily" ? "search" : "sparkle"}
    help={keys[key]
      ? key === "tavily"
        ? "Key saved. The Web button is ready."
        : `Key saved. ${c.what}`
      : watching === key
        ? `In the page that opened, create a key and copy it (it starts ${c.looks}). Atoll saves it the moment you copy it.`
        : `${c.what} Free key: one click opens the page, then just copy the key.`}
  >
    {#if keys[key]}
      <Badge kind="connected" />
      {#if key !== "tavily" && s.ask.provider !== key}
        <GButton label="Use {c.name}" onclick={() => (change("ask.provider", key), toast(`Ask now answers with ${c.name}`))} />
      {/if}
    {:else if watching === key}
      <span class="waiting"><Icon name="busy" size={16} />Waiting for the copied key…</span>
      <GButton label="Open again" icon="external" iconSize={16} onclick={() => getKey(key)} />
    {:else}
      <GButton label="Get a free key" icon="external" iconSize={16} variant={key === "gemini" && !status?.ollamaInstalled ? "filled" : "glass"} onclick={() => getKey(key)} />
    {/if}
  </Row>
{/each}

<style>
  .bar {
    height: 6px;
    margin: 0 var(--sp-16) var(--sp-12);
    border-radius: var(--r-pill);
    background: var(--c-track);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--c-accent);
    border-radius: inherit;
    transition: width 0.25s ease-out;
  }
  .pct {
    color: var(--c-muted);
    font-size: var(--fs-small);
    min-width: 4ch;
    text-align: right;
  }
  .waiting {
    display: inline-flex;
    align-items: center;
    gap: var(--sp-6);
    color: var(--c-muted);
    font-size: var(--fs-small);
  }
</style>
