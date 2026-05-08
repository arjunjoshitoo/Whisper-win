<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import type { PhaseEvent, Phase } from "../ipc";

  let phase: Phase = $state("idle");
  let elapsed = $state(0);
  let timer: ReturnType<typeof setInterval> | null = null;

  function startTimer() {
    elapsed = 0;
    if (timer) clearInterval(timer);
    timer = setInterval(() => (elapsed += 1), 1000);
  }
  function stopTimer() {
    if (timer) clearInterval(timer);
    timer = null;
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    listen<PhaseEvent>("phase", (e) => {
      phase = e.payload.phase;
      if (phase === "recording") startTimer();
      else if (phase === "idle" || phase === "error") stopTimer();
    }).then((fn) => (unlisten = fn));
    return () => {
      unlisten?.();
      stopTimer();
    };
  });

  function label(p: Phase): string {
    switch (p) {
      case "recording": return `● Recording ${elapsed}s`;
      case "transcribing": return "Transcribing…";
      case "postprocessing": return "Restructuring…";
      case "injecting": return "Pasting…";
      case "error": return "Error";
      default: return "";
    }
  }
</script>

<div class="overlay" class:rec={phase === "recording"}>
  <div class="dot"></div>
  <span class="text">{label(phase)}</span>
</div>

<style>
  :global(html), :global(body) {
    background: transparent;
    overflow: hidden;
  }
  .overlay {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    margin: 8px;
    border-radius: 999px;
    background: rgba(20, 20, 22, 0.92);
    color: white;
    font-size: 13px;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.5);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #ff453a;
    box-shadow: 0 0 8px rgba(255, 69, 58, 0.7);
  }
  .overlay.rec .dot { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.6; transform: scale(0.8); }
  }
</style>
