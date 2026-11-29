<script lang="ts">
  import { onMount } from "svelte";
  import { onSnooze, settingsApi, snoozeApi, type MonitorInfo, type Settings, type SnoozeView } from "../../lib/settings";
  import SegRow from "../ui/SegRow.svelte";
  import GButton from "../../lib/glass/GButton.svelte";
  import { change } from "../store.svelte";
  import Section from "../ui/Section.svelte";
  import Row from "../ui/Row.svelte";
  import SwitchRow from "../ui/SwitchRow.svelte";
  import SelectRow from "../ui/SelectRow.svelte";
  import ScreenPicker from "../ui/ScreenPicker.svelte";
  import { pretty } from "../ui/KeyRow.svelte";

  let { s }: { s: Settings } = $props();

  let monitors = $state<MonitorInfo[]>([]);
  let exe = $state("");
  let snooze = $state<SnoozeView | null>(null);
  let now = $state(Date.now());
  onMount(() => {
    (async () => {
      monitors = await settingsApi.monitors();
      exe = (await settingsApi.appInfo()).exe;
    })();
    snoozeApi.status().then((v) => (snooze = v));
    const off = onSnooze((v) => (snooze = v));
    const tick = setInterval(() => (now = Date.now()), 15_000);
    return () => {
      off.then((f) => f());
      clearInterval(tick);
    };
  });

  const HIDE_LENGTHS = [
    { id: "15", label: "15 min" },
    { id: "30", label: "30 min" },
    { id: "60", label: "1 h" },
    { id: "120", label: "2 h" },
    { id: "app", label: "App" },
    { id: "manual", label: "Manual" },
  ];
  const lengthHelp: Record<string, string> = {
    "15": "Comes back by itself after 15 minutes.",
    "30": "Comes back by itself after 30 minutes.",
    "60": "Comes back by itself after an hour.",
    "120": "Comes back by itself after two hours.",
    app: "Stays away while the app you are in stays in front: a film in a window, a slideshow. Switch apps and it comes back.",
    manual: "Stays away until you press the shortcut again or pick Bring the island back in the tray.",
  };
  const hideKey = $derived(s.hotkeys.modules.hideFor ? pretty(s.hotkeys.modules.hideFor) : "");
  const clock = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  const snoozeLine = $derived.by(() => {
    if (!snooze?.active) return "";
    void now;
    const when =
      snooze.kind === "time" && snooze.untilMs
        ? `Back at ${clock(snooze.untilMs)}`
        : snooze.kind === "app"
          ? `Back when you leave ${snooze.app ?? "that app"}`
          : "Back when you bring it back";
    const held = snooze.silenced ? ` · ${snooze.silenced} alert${snooze.silenced === 1 ? "" : "s"} silenced so far` : "";
    return when + held;
  });

  const a = $derived(s.appearance);
  const monitor = $derived(
    monitors.find((m) => (a.monitor === "primary" ? m.primary : m.name === a.monitor)) ?? monitors.find((m) => m.primary) ?? null,
  );
  const monitorOptions = $derived([
    { v: "primary", label: "Main display" },
    ...monitors.map((m, i) => ({
      v: m.name,
      label: `Display ${i + 1}${m.primary ? " (main)" : ""}, ${Math.round(m.width / m.scale)} × ${Math.round(m.height / m.scale)}`,
    })),
  ]);
  const devBuild = $derived(/target[\\/]debug/i.test(exe));
  const settingsKey = $derived(s.hotkeys.openSettings ? pretty(s.hotkeys.openSettings) : "");
</script>

<Section title="Startup">
  <SwitchRow
    label="Start with Windows"
    help={devBuild && s.general.startWithWindows
      ? "This is a development build, so Windows would start it from target\\debug. Turn this on from the release build."
      : "Opens the island when you sign in."}
    checked={s.general.startWithWindows}
    onchange={(v) => change("general.startWithWindows", v)}
  />
  <SwitchRow
    label="Show tray icon"
    help={settingsKey ? `When off, open settings with ${settingsKey}.` : "When off, set an Open settings hotkey first, or you can't get back here."}
    checked={s.general.showTray}
    onchange={(v) => change("general.showTray", v)}
  />
</Section>

<Section
  title="Hide for a while"
  desc={hideKey
    ? `For a film, a presentation or work that needs quiet. Press ${hideKey} to hide the island, and again to bring it back. The tray menu has every length.`
    : "For a film, a presentation or work that needs quiet. The tray menu has every length; set a shortcut under Hotkeys."}
>
  <Row
    icon={snooze?.active ? "clock" : "min"}
    label={snooze?.active ? "The island is hidden" : "Hide it now"}
    help={snooze?.active ? snoozeLine : lengthHelp[s.hide.length]}
  >
    {#if snooze?.active}
      <GButton label="Bring it back" variant="filled" onclick={() => snoozeApi.wake()} />
    {:else}
      <GButton label="Hide" onclick={() => snoozeApi.hide("default")} />
    {/if}
  </Row>
  <SegRow
    label="How long"
    items={HIDE_LENGTHS}
    value={s.hide.length}
    onchange={(v) => change("hide.length", v)}
  />
  <SwitchRow
    label="Silence alerts while hidden"
    help="No sounds or Windows notifications. The tray icon still shows a status dot."
    checked={s.hide.silence}
    onchange={(v) => change("hide.silence", v)}
  />
  <SwitchRow
    label="Come back when Claude needs you"
    help="A permission request or a question brings the island back early."
    checked={s.hide.wakeForClaude}
    onchange={(v) => change("hide.wakeForClaude", v)}
    note={!s.general.showTray ? "The tray icon is off, so nothing shows Claude's status while the island is hidden." : ""}
    noteIcon="alert"
    noteTone="ink"
  />
</Section>

<Section title="Language">
  <SelectRow
    label="Language"
    help="Used in the island and in this window."
    value={s.general.language}
    options={[{ v: "en-GB", label: "English (United Kingdom)" }]}
    onchange={(v) => change("general.language", v)}
  />
</Section>

<Section title="Position">
  <Row line={false}>
    {#snippet below()}
      <ScreenPicker
        {a}
        {monitor}
        onmove={(x, y) => {
          if (x !== a.positionX) change("appearance.positionX", x);
          if (y !== a.positionY) change("appearance.positionY", y);
        }}
      />
    {/snippet}
  </Row>
  <SelectRow
    label="Monitor"
    help="Which display shows the island."
    value={a.monitor}
    options={monitorOptions}
    onchange={(v) => change("appearance.monitor", v)}
  />
  <SwitchRow
    label="Hide during fullscreen apps"
    help="The tray icon shows status while the island is hidden."
    checked={s.general.hideFullscreen}
    onchange={(v) => change("general.hideFullscreen", v)}
    note={!s.general.showTray && s.general.hideFullscreen
      ? "The tray icon is off, so status will not show anywhere while a fullscreen app is open."
      : ""}
    noteIcon="alert"
    noteTone="ink"
  />
</Section>
