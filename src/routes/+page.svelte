<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import PieMenu, { type MenuAction } from "#lib/components/PieMenu.svelte";
  import ParamPrompt from "#lib/components/ParamPrompt.svelte";

  // Tools whose behaviour depends on a page spec the pie menu's single
  // click can't collect - picking one of these opens the prompt below.
  const PARAM_PROMPTS: Record<string, { label: string; placeholder: string; emptyMeansCancel: boolean }> = {
    remove_pdf_pages: { label: "Welche Seiten entfernen? (z. B. 2,4-6)", placeholder: "2,4-6", emptyMeansCancel: true },
    rotate_pdf: { label: "Welche Seiten drehen? Leer = alle", placeholder: "2,4-6", emptyMeansCancel: false },
  };

  let droppedPaths = $state<string[]>([]);
  let actions = $state<MenuAction[]>([]);
  let status = $state<string>("Datei(en) hierher ziehen");
  let isDragOver = $state(false);
  let menuPos = $state<{ x: number; y: number } | null>(null);
  let pendingParamAction = $state<MenuAction | null>(null);

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "enter") {
        // Show the menu as soon as the drag enters the window instead of
        // waiting for the drop - feels immediate rather than delayed.
        isDragOver = true;
        const paths = event.payload.paths;
        const physical = event.payload.position;
        if (paths.length) handleDrop(paths, physical.x, physical.y);
      } else if (event.payload.type === "leave") {
        isDragOver = false;
      } else if (event.payload.type === "drop") {
        isDragOver = false;
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  });

  async function handleDrop(paths: string[], physicalX: number, physicalY: number) {
    droppedPaths = paths;
    status = "Lade verfügbare Optionen...";
    const dpr = window.devicePixelRatio || 1;
    const margin = 110;
    const x = Math.min(Math.max(physicalX / dpr, margin), window.innerWidth - margin);
    const y = Math.min(Math.max(physicalY / dpr, margin), window.innerHeight - margin);
    menuPos = { x, y };
    try {
      actions = await invoke<MenuAction[]>("list_actions", { paths });
      if (!actions.length) {
        status = "Keine Konvertierung/Werkzeug für diese Auswahl gefunden.";
        menuPos = null;
      }
    } catch (e) {
      status = `Fehler: ${e}`;
      menuPos = null;
    }
  }

  function cancelMenu() {
    menuPos = null;
    actions = [];
    pendingParamAction = null;
    status = "Datei(en) hierher ziehen";
  }

  async function runAction(action: MenuAction) {
    if (!droppedPaths.length) return;

    const prompt = action.kind === "tool" ? PARAM_PROMPTS[action.tool] : undefined;
    if (prompt) {
      pendingParamAction = action;
      return;
    }
    await runWithParam(action, undefined);
  }

  async function confirmParam(value: string) {
    const action = pendingParamAction;
    pendingParamAction = null;
    if (!action) return;
    const prompt = action.kind === "tool" ? PARAM_PROMPTS[action.tool] : undefined;
    if (!value && prompt?.emptyMeansCancel) return;
    await runWithParam(action, value || undefined);
  }

  async function runWithParam(action: MenuAction, param: string | undefined) {
    menuPos = null;
    status = action.kind === "convert" ? `Konvertiere zu .${action.extension}...` : `${action.label}...`;
    try {
      const result =
        action.kind === "convert"
          ? await invoke<{ output_path: string }>("convert_file", {
              inputPath: droppedPaths[0],
              outputExt: action.extension,
            })
          : await invoke<{ output_path: string }>("run_tool", {
              paths: droppedPaths,
              tool: action.tool,
              param,
            });
      status = `Fertig: ${result.output_path}`;
    } catch (e) {
      status = `Fehler: ${e}`;
    }
    actions = [];
  }

  function summaryOf(paths: string[]) {
    if (paths.length === 1) return paths[0].split(/[\\/]/).pop() ?? paths[0];
    return `${paths.length} Dateien`;
  }

  function openSettings() {
    invoke("open_settings").catch((e) => console.error(e));
  }
</script>

<main class="container">
  <div class="dropzone" class:drag-over={isDragOver}>
    <p class="status">{status}</p>
    {#if droppedPaths.length}
      <p class="path">{summaryOf(droppedPaths)}</p>
    {/if}
  </div>
  <button class="settings-link" onclick={openSettings} title="Einstellungen">⚙</button>
</main>

{#if pendingParamAction && menuPos}
  <ParamPrompt
    centerX={menuPos.x}
    centerY={menuPos.y}
    label={PARAM_PROMPTS[pendingParamAction.kind === "tool" ? pendingParamAction.tool : ""]?.label ?? ""}
    placeholder={PARAM_PROMPTS[pendingParamAction.kind === "tool" ? pendingParamAction.tool : ""]?.placeholder ?? ""}
    onConfirm={confirmParam}
    onCancel={() => (pendingParamAction = null)}
  />
{:else if menuPos && actions.length}
  <PieMenu
    items={actions}
    centerX={menuPos.x}
    centerY={menuPos.y}
    fileName={summaryOf(droppedPaths)}
    onSelect={runAction}
    onCancel={cancelMenu}
  />
{/if}

<style>
  :root {
    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
    color: #0f0f0f;
    background-color: #f6f6f6;
  }

  .container {
    position: relative;
    height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem;
  }

  .settings-link {
    position: absolute;
    bottom: 0.5rem;
    right: 0.75rem;
    border: none;
    background: transparent;
    font-size: 1.1rem;
    cursor: pointer;
    opacity: 0.5;
    padding: 0.25rem;
  }

  .settings-link:hover {
    opacity: 1;
  }

  .dropzone {
    width: 100%;
    height: 100%;
    border: 2px dashed #b0b0b0;
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    text-align: center;
    transition: border-color 0.15s, background-color 0.15s;
  }

  .dropzone.drag-over {
    border-color: #ff8c42;
    background-color: rgba(255, 140, 66, 0.08);
  }

  .status {
    font-size: 1.1rem;
    font-weight: 500;
  }

  .path {
    font-size: 0.8rem;
    color: #666;
    word-break: break-all;
    padding: 0 1rem;
  }

  @media (prefers-color-scheme: dark) {
    :root {
      color: #f6f6f6;
      background-color: #2f2f2f;
    }
    .path {
      color: #aaa;
    }
  }
</style>
