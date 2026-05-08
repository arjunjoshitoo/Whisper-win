<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { ipc, type UiSettings } from "../ipc";

  interface Props {
    settings: UiSettings;
    onChanged: () => void;
    onShowHistory: () => void;
  }
  let { settings, onChanged, onShowHistory }: Props = $props();

  let apiKey = $state("");
  let hotkeyKey = $state(untrack(() => settings.hotkey_key));
  let hotkeyMode = $state(untrack(() => settings.hotkey_mode));
  let audioDevice = $state(untrack(() => settings.audio_device));
  let customVocab = $state(untrack(() => settings.custom_vocabulary));
  let customPrompt = $state(untrack(() => settings.custom_system_prompt));
  let captureContext = $state(untrack(() => settings.capture_window_context));
  let restoreClipboard = $state(untrack(() => settings.restore_clipboard));
  let autostart = $state(untrack(() => settings.autostart));
  let devices: string[] = $state([]);
  let saving = $state(false);
  let savedToast = $state(false);
  let error = $state("");

  onMount(async () => {
    devices = await ipc.listAudioDevices();
  });

  async function save() {
    saving = true;
    error = "";
    try {
      const update: any = {
        hotkey_key: hotkeyKey,
        hotkey_mode: hotkeyMode,
        audio_device: audioDevice,
        custom_vocabulary: customVocab,
        custom_system_prompt: customPrompt,
        capture_window_context: captureContext,
        restore_clipboard: restoreClipboard,
        autostart: autostart,
      };
      if (apiKey.trim()) update.api_key = apiKey.trim();
      await ipc.updateSettings(update);
      apiKey = "";
      onChanged();
      savedToast = true;
      setTimeout(() => (savedToast = false), 1500);
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<div class="page">
  <header class="row">
    <h1>Whisper</h1>
    <span class="spacer"></span>
    <button onclick={onShowHistory}>History</button>
    <button onclick={() => ipc.openSettingsDir()}>Open folder</button>
    <button class="danger" onclick={() => ipc.quit()}>Quit</button>
  </header>

  <hr />

  <section>
    <h2>API key</h2>
    <label class="field">
      <span class="label">
        Groq API key
        {#if settings.has_api_key}
          <span class="ok">✓ saved</span>
        {/if}
      </span>
      <input
        type="password"
        bind:value={apiKey}
        placeholder={settings.has_api_key ? "•••••• (leave blank to keep)" : "gsk_…"}
        autocomplete="off"
        spellcheck="false"
      />
    </label>
  </section>

  <section>
    <h2>Hotkey</h2>
    <label class="field">
      <span class="label">Key</span>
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
        <option value="hold">Hold to record</option>
        <option value="toggle">Toggle (press to start/stop)</option>
      </select>
    </label>
  </section>

  <section>
    <h2>Audio</h2>
    <label class="field">
      <span class="label">Input device</span>
      <select bind:value={audioDevice}>
        <option value="">System default</option>
        {#each devices as d}
          <option value={d}>{d}</option>
        {/each}
      </select>
    </label>
  </section>

  <section>
    <h2>Restructuring</h2>
    <label class="field">
      <span class="label">Custom vocabulary (comma-separated)</span>
      <input type="text" bind:value={customVocab} placeholder="Tauri, rdev, Groq, Anthropic" />
    </label>
    <label class="field">
      <span class="label">Custom system prompt (optional, replaces default)</span>
      <textarea bind:value={customPrompt} rows="6" placeholder="Leave blank to use default."></textarea>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={captureContext} />
      Send foreground app + window title with each request
    </label>
  </section>

  <section>
    <h2>Behavior</h2>
    <label class="check">
      <input type="checkbox" bind:checked={restoreClipboard} />
      Restore previous clipboard after pasting
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={autostart} />
      Launch Whisper at login
    </label>
  </section>

  {#if error}
    <p class="error">{error}</p>
  {/if}

  <div class="footer row">
    {#if savedToast}<span class="saved">Saved.</span>{/if}
    <span class="spacer"></span>
    <button class="primary" onclick={save} disabled={saving}>
      {saving ? "Saving…" : "Save"}
    </button>
  </div>
</div>

<style>
  .page {
    max-width: 640px;
    margin: 0 auto;
    padding: 20px 24px 60px;
  }
  header h1 { margin: 0; font-size: 18px; }
  section { margin-bottom: 18px; }
  h2 {
    font-size: 13px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #888;
    margin: 0 0 8px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
    font-size: 13px;
  }
  .ok { color: #4cd964; font-size: 11px; margin-left: 6px; }
  .saved { color: #4cd964; font-size: 12px; }
  .footer {
    position: sticky;
    bottom: 0;
    background: linear-gradient(transparent, #1d1d1f 30%);
    padding: 16px 0 8px;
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
