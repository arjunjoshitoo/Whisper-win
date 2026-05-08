<script lang="ts">
  import { onMount } from "svelte";
  import Setup from "./lib/components/Setup.svelte";
  import Settings from "./lib/components/Settings.svelte";
  import History from "./lib/components/History.svelte";
  import Overlay from "./lib/components/Overlay.svelte";
  import { ipc, type UiSettings } from "./lib/ipc";

  let settings: UiSettings | null = $state(null);
  let route: "setup" | "settings" | "history" | "overlay" = $state("settings");
  let loading = $state(true);

  function readRoute(): typeof route {
    const h = (location.hash || "").replace(/^#\/?/, "");
    if (h.startsWith("overlay")) return "overlay";
    if (h.startsWith("history")) return "history";
    if (h.startsWith("setup")) return "setup";
    return "settings";
  }

  onMount(async () => {
    route = readRoute();
    window.addEventListener("hashchange", () => (route = readRoute()));
    if (route !== "overlay") {
      settings = await ipc.getSettings();
      if (!settings.onboarded || !settings.has_api_key) {
        route = "setup";
      }
    }
    loading = false;
  });

  async function refresh() {
    settings = await ipc.getSettings();
  }
</script>

{#if route === "overlay"}
  <Overlay />
{:else if loading}
  <div class="loading">Loading…</div>
{:else if route === "setup" && settings}
  <Setup
    {settings}
    onDone={async () => {
      await ipc.updateSettings({ onboarded: true });
      await refresh();
      route = "settings";
      location.hash = "#/settings";
    }}
  />
{:else if route === "history"}
  <History onBack={() => (location.hash = "#/settings")} />
{:else if settings}
  <Settings
    {settings}
    onChanged={refresh}
    onShowHistory={() => (location.hash = "#/history")}
  />
{/if}

<style>
  .loading {
    padding: 24px;
    color: #888;
  }
</style>
