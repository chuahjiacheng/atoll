// Settings → Ask (ask-assistant): what Quick setup and the Local (Ollama)
// section share about local models: sizes, install progress text, and
// uninstalling a model after asking first.
import { setupApi, type SetupEvent } from "../lib/ask";
import type { Settings } from "../lib/settings";
import { change, confirm, toast } from "./store.svelte";

export function gb(n: number): string {
  return n >= 1e9 ? `${(n / 1e9).toFixed(2)} GB` : `${Math.round(n / 1e6)} MB`;
}

export function pct(e: SetupEvent | undefined | null): number {
  return e && e.totalBytes ? Math.min(100, Math.round((e.doneBytes / e.totalBytes) * 100)) : 0;
}

export function stepText(e: SetupEvent): string {
  if (e.step === "downloading" || e.step === "pulling") return e.totalBytes ? `${gb(e.doneBytes)} of ${gb(e.totalBytes)}` : "Starting the download…";
  return e.message;
}

/** Still working on `e.target` (not finished, failed, saved or removed). */
export function inProgress(e: SetupEvent | undefined | null): boolean {
  return !!e && !["done", "error", "saved", "removed"].includes(e.step);
}

/** Ask first, then uninstall `name` from Ollama. Ask stops using it if it was the picked model. */
export function uninstallModel(s: Settings, name: string, sizeBytes = 0) {
  const frees = sizeBytes > 50e6 ? `Frees up to ${gb(sizeBytes)} on this PC. ` : "";
  confirm(`Uninstall ${name}?`, `${frees}To use it again you'd download it again.`, "Uninstall", async () => {
    try {
      await setupApi.deleteModel(name);
      if (s.ask.ollamaModel === name) change("ask.ollamaModel", "");
      toast(`${name} uninstalled`);
    } catch (e) {
      toast(String(e), true);
    }
  });
}
