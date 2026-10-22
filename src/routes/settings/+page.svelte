<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";

  type OutputMode = "beside_original" | "custom_folder";
  type AppConfig = { output_mode: OutputMode; custom_output_dir: string | null };
  type ToolStatus = { libreoffice: string | null; inkscape: string | null };

  let config = $state<AppConfig>({ output_mode: "beside_original", custom_output_dir: null });
  let tools = $state<ToolStatus>({ libreoffice: null, inkscape: null });
  let autostart = $state(false);
  let saved = $state(false);

  onMount(async () => {
    config = await invoke<AppConfig>("get_config");
    tools = await invoke<ToolStatus>("tool_status");
    autostart = await invoke<boolean>("get_autostart_enabled");
  });

  async function toggleAutostart() {
    autostart = !autostart;
    try {
      await invoke("set_autostart_enabled", { enabled: autostart });
    } catch (e) {
      console.error(e);
      autostart = !autostart;
    }
  }

  async function pickFolder() {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir === "string") {
      config.custom_output_dir = dir;
      config.output_mode = "custom_folder";
    }
  }

  async function save() {
    await invoke("set_config", { config });
    saved = true;
    setTimeout(() => (saved = false), 1500);
  }
</script>

<main>
  <h1>Einstellungen</h1>

  <section>
    <h2>Hintergrunddienst</h2>
    <label>
      <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
      F-Magic beim Windows-Start automatisch starten
    </label>
    <p class="hint">
      F-Magic läuft ohne Fenster im Tray. Shift+Ziehen einer Datei zeigt das
      Format-Menü, egal wo auf dem Desktop du gerade bist.
    </p>
  </section>

  <section>
    <h2>Ausgabeordner</h2>
    <label>
      <input type="radio" bind:group={config.output_mode} value="beside_original" />
      Neben der Originaldatei speichern
    </label>
    <label>
      <input type="radio" bind:group={config.output_mode} value="custom_folder" />
      In festgelegtem Ordner speichern
    </label>
    {#if config.output_mode === "custom_folder"}
      <div class="folder-row">
        <input type="text" readonly value={config.custom_output_dir ?? "(kein Ordner gewählt)"} />
        <button onclick={pickFolder}>Durchsuchen…</button>
      </div>
    {/if}
  </section>

  <section>
    <h2>Optionale Werkzeuge</h2>
    <p class="tool-row">
      <span class="dot" class:ok={tools.libreoffice}></span>
      LibreOffice (Office-Formate, PDF):
      <strong>{tools.libreoffice ? "gefunden" : "nicht gefunden"}</strong>
    </p>
    {#if tools.libreoffice}
      <p class="path">{tools.libreoffice}</p>
    {:else}
      <p class="hint">
        Installiere LibreOffice, um docx/xlsx/pptx/pdf zu konvertieren.
        <button class="link" onclick={() => openUrl("https://www.libreoffice.org/download/download/")}>
          Herunterladen
        </button>
      </p>
    {/if}

    <p class="tool-row">
      <span class="dot" class:ok={tools.inkscape}></span>
      Inkscape (SVG-Export):
      <strong>{tools.inkscape ? "gefunden" : "nicht gefunden"}</strong>
    </p>
    {#if tools.inkscape}
      <p class="path">{tools.inkscape}</p>
    {:else}
      <p class="hint">
        Installiere Inkscape, um SVG-Dateien zu exportieren.
        <button class="link" onclick={() => openUrl("https://inkscape.org/release/")}>
          Herunterladen
        </button>
      </p>
    {/if}
  </section>

  <button class="save" onclick={save}>{saved ? "Gespeichert ✓" : "Speichern"}</button>
</main>

<style>
  :root {
    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
    color: #0f0f0f;
    background-color: #f6f6f6;
  }

  main {
    padding: 1.25rem 1.5rem;
  }

  h1 {
    font-size: 1.2rem;
    margin-bottom: 0.5rem;
  }

  section {
    margin-bottom: 1.25rem;
  }

  h2 {
    font-size: 0.9rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #888;
    margin-bottom: 0.5rem;
  }

  label {
    display: block;
    margin-bottom: 0.4rem;
  }

  .folder-row {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }

  .folder-row input {
    flex: 1;
    padding: 0.4em 0.6em;
    border-radius: 6px;
    border: 1px solid #ddd;
  }

  .tool-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-bottom: 0.1rem;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #d9534f;
    display: inline-block;
  }

  .dot.ok {
    background: #5cb85c;
  }

  .path {
    font-size: 0.75rem;
    color: #888;
    margin: 0 0 0.6rem 1.1rem;
    word-break: break-all;
  }

  .link {
    border: none;
    background: none;
    padding: 0;
    color: #ff8c42;
    font-size: inherit;
    font-weight: 600;
    cursor: pointer;
    text-decoration: underline;
  }

  .hint {
    font-size: 0.8rem;
    color: #888;
    margin: 0 0 0.6rem 1.1rem;
  }

  button {
    border-radius: 8px;
    border: 1px solid #ddd;
    padding: 0.5em 1.2em;
    font-weight: 500;
    background-color: #fff;
    cursor: pointer;
  }

  button:hover {
    border-color: #ff8c42;
  }

  button.save {
    background-color: #ff8c42;
    color: white;
    border: none;
  }

  @media (prefers-color-scheme: dark) {
    :root {
      color: #f6f6f6;
      background-color: #2f2f2f;
    }
    .folder-row input {
      background: #3a3a3a;
      color: #f6f6f6;
      border-color: #555;
    }
    button {
      background-color: #3a3a3a;
      color: #f6f6f6;
      border-color: #555;
    }
    button.save {
      background-color: #ff8c42;
      color: white;
    }
  }
</style>
