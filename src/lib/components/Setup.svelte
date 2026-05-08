<script lang="ts">
  import { untrack } from "svelte";
  import { ipc, type UiSettings } from "../ipc";

  interface Props {
    settings: UiSettings;
    onDone: () => void;
  }
  let { settings, onDone }: Props = $props();

  let apiKey = $state("");
  // Snapshot prop fields once; settings is effectively static for this view.
  let hotkeyKey = $state(untrack(() => settings.hotkey_key || "right_ctrl"));
  let hotkeyMode = $state(untrack(() => settings.hotkey_mode || "hold"));
  let saving = $state(false);
  let error = $state("");

  async function save() {
    if (!apiKey.trim()) {
      error = "Enter your Groq API key.";
      return;
    }
    saving = true;
    error = "";
    try {
      await ipc.updateSettings({
        api_key: apiKey.trim(),
        hotkey_key: hotkeyKey,
        hotkey_mode: hotkeyMode,
      });
      onDone();
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="page">
  <h1>Welcome to Whisper</h1>
  <p class="lede">
    Hold a hotkey to speak. Whisper transcribes through Groq, restructures
    your speech into a clean prompt, and pastes it at the cursor.
  </p>

  <hr />

  <label class="field">
    <span class="label">Groq API key</span>
    <input
      type="password"
      bind:value={apiKey}
      placeholder="gsk_…"
      autocomplete="off"
      spellcheck="false"
    />
    <span class="hint">
      Get one free at <code>console.groq.com/keys</code>. Stored locally,
      encrypted with your Windows account.
    </span>
  </label>

  <label class="field">
    <span class="label">Hotkey</span>
    <select bind:value={hotkeyKey}>
      <option value="right_ctrl">Right Ctrl</option>
      <option value="left_ctrl">Left Ctrl</option>
      <option value="right_alt">Right Alt</option>
      <option value="left_alt">Left Alt</option>
      <option value="f9">F9</option>
    </select>
  </label>

  <label class="field">
    <span class="label">Mode</span>
    <select bind:value={hotkeyMode}>
      <option value="hold">Hold to record (push-to-talk)</option>
      <option value="toggle">Press to start, press again to stop</option>
    </select>
  </label>

  {#if error}
    <p class="error">{error}</p>
  {/if}

  <div class="row">
    <span class="spacer"></span>
    <button class="primary" onclick={save} disabled={saving}>
      {saving ? "Saving…" : "Get started"}
    </button>
  </div>
</div>

<style>
  .page {
    max-width: 520px;
    margin: 0 auto;
    padding: 32px 28px;
  }
  h1 { margin: 0 0 8px; font-size: 22px; }
  .lede { color: #b0b0b5; margin: 0 0 16px; line-height: 1.4; }
  .hint { display: block; font-size: 11px; color: #888; margin-top: 4px; }
  .hint code {
    background: #2c2c2e;
    padding: 1px 4px;
    border-radius: 3px;
  }
  .error {
    color: #ff6b6b;
    background: #3a1a1a;
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid #5a2a2a;
    margin: 8px 0;
  }
</style>
