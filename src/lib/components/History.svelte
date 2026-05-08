<script lang="ts">
  import { onMount } from "svelte";
  import { ipc, type HistoryItem } from "../ipc";

  interface Props { onBack: () => void; }
  let { onBack }: Props = $props();

  let items: HistoryItem[] = $state([]);
  let expanded: Record<string, boolean> = $state({});

  async function refresh() {
    items = await ipc.listHistory();
  }
  onMount(refresh);

  async function clear() {
    await ipc.clearHistory();
    await refresh();
  }

  function fmtTime(iso: string): string {
    const d = new Date(iso);
    return d.toLocaleString();
  }
</script>

<div class="page">
  <header class="row">
    <button onclick={onBack}>← Back</button>
    <h1>Recent runs</h1>
    <span class="spacer"></span>
    <button onclick={refresh}>Refresh</button>
    <button class="danger" onclick={clear}>Clear</button>
  </header>

  <hr />

  {#if items.length === 0}
    <p class="empty">No history yet. Hold your hotkey and dictate something.</p>
  {/if}

  {#each items as item (item.id)}
    <div class="item">
      <div class="meta row">
        <span class="time">{fmtTime(item.timestamp)}</span>
        <span class="dur">{item.duration_ms} ms</span>
        {#if item.error}
          <span class="err">{item.error}</span>
        {/if}
        <span class="spacer"></span>
        <button onclick={() => (expanded[item.id] = !expanded[item.id])}>
          {expanded[item.id] ? "Hide" : "Details"}
        </button>
      </div>
      {#if item.restructured}
        <pre class="restructured">{item.restructured}</pre>
      {/if}
      {#if expanded[item.id] && item.raw}
        <details open>
          <summary>Raw transcript</summary>
          <pre class="raw">{item.raw}</pre>
        </details>
      {/if}
    </div>
  {/each}
</div>

<style>
  .page { max-width: 640px; margin: 0 auto; padding: 20px 24px 60px; }
  header h1 { margin: 0; font-size: 16px; }
  .empty { color: #888; }
  .item {
    border: 1px solid #2c2c2e;
    border-radius: 8px;
    padding: 10px 12px;
    margin-bottom: 10px;
  }
  .meta { font-size: 11px; color: #888; gap: 10px; }
  .time { font-weight: 500; }
  .err { color: #ff6b6b; }
  pre {
    margin: 6px 0 0;
    padding: 8px 10px;
    background: #111;
    border-radius: 6px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .raw { background: #161616; color: #aaa; }
  details summary { cursor: pointer; color: #888; font-size: 12px; margin-top: 6px; }
</style>
