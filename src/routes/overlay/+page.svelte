<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import PieMenu, { type MenuAction, layoutFor } from "#lib/components/PieMenu.svelte";
  import ParamPrompt from "#lib/components/ParamPrompt.svelte";

  // Tools whose behaviour depends on a page spec the pie menu's single
  // click can't collect - picking one of these opens the in-overlay prompt
  // below instead of running immediately.
  const PARAM_PROMPTS: Record<string, { label: string; placeholder: string; emptyMeansCancel: boolean }> = {
    remove_pdf_pages: { label: "Welche Seiten entfernen? (z. B. 2,4-6)", placeholder: "2,4-6", emptyMeansCancel: true },
    rotate_pdf: { label: "Welche Seiten drehen? Leer = alle", placeholder: "2,4-6", emptyMeansCancel: false },
  };

  let droppedPaths = $state<string[]>([]);
  let actions = $state<MenuAction[]>([]);
  let hoverIndex = $state<number | null>(null);
  let errorMessage = $state<string | null>(null);
  let errorTimeout: ReturnType<typeof setTimeout> | undefined;
  // Set while a PARAM_PROMPTS action is awaiting its input - the pie menu
  // itself is replaced by the prompt, but `actions`/droppedPaths/menu_active
  // all stay as-is so the background drag-watcher keeps the overlay window
  // exactly where it is instead of parking it out from under an unanswered
  // prompt.
  let pendingParamAction = $state<MenuAction | null>(null);

  function showError(message: string) {
    errorMessage = message;
    clearTimeout(errorTimeout);
    errorTimeout = setTimeout(() => {
      errorMessage = null;
    }, 5000);
  }

  // Hit-test radius around each petal center, generous enough that an
  // imprecise release (or a small tool petal) still counts as a hit.
  const HIT_RADIUS = 56;

  function offsetFromCenter(physicalX: number, physicalY: number) {
    const dpr = window.devicePixelRatio || 1;
    return {
      x: physicalX / dpr - window.innerWidth / 2,
      y: physicalY / dpr - window.innerHeight / 2,
    };
  }

  function nearestPetalIndex(offsetX: number, offsetY: number): number | null {
    if (!actions.length) return null;
    const { positions } = layoutFor(actions);
    let bestIndex: number | null = null;
    let bestDist = Infinity;
    for (let i = 0; i < positions.length; i++) {
      const dist = Math.hypot(offsetX - positions[i].x, offsetY - positions[i].y);
      if (dist < HIT_RADIUS && dist < bestDist) {
        bestIndex = i;
        bestDist = dist;
      }
    }
    return bestIndex;
  }

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(async (event) => {
      const type = event.payload.type;

      if (type === "enter") {
        const paths = event.payload.paths;
        if (!paths.length) return;
        droppedPaths = paths;
        pendingParamAction = null;
        try {
          const result = await invoke<MenuAction[]>("list_actions", { paths });
          if (result.length) {
            actions = result;
            // Freezes the overlay window in place (see global_drag_watcher.rs) -
            // from here on the cursor moves *away* from window-center toward
            // a petal, which is what makes the wheel aimable at all.
            await invoke("set_menu_active", { active: true });
          }
        } catch (e) {
          console.error(e);
        }
        return;
      }

      if (type === "over") {
        if (!actions.length) return;
        const { x, y } = offsetFromCenter(event.payload.position.x, event.payload.position.y);
        hoverIndex = nearestPetalIndex(x, y);
        return;
      }

      if (type === "leave") {
        if (!actions.length) return;
        await dismiss();
        return;
      }

      if (type === "drop") {
        if (!actions.length) {
          return;
        }
        const { x, y } = offsetFromCenter(event.payload.position.x, event.payload.position.y);
        const hit = nearestPetalIndex(x, y);
        const paths = droppedPaths;
        const action = hit !== null ? actions[hit] : null;

        if (action) {
          await selectAction(action);
        } else {
          // Didn't land on a petal - the drag has now ended though, so it's
          // finally safe to take focus (doing this earlier, in "enter",
          // would break Explorer's still-running drag loop) and let the
          // user click a petal or the center to cancel normally.
          try {
            await invoke("focus_overlay");
          } catch (e) {
            console.error(e);
          }
        }
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  });

  // Shared by both "clicked a petal while focused" and "released the OS
  // drag directly on a petal" - routes to the param prompt when the tool
  // needs one, otherwise runs immediately.
  async function selectAction(action: MenuAction) {
    const prompt = action.kind === "tool" ? PARAM_PROMPTS[action.tool] : undefined;
    if (prompt) {
      pendingParamAction = action;
      return;
    }
    const paths = droppedPaths;
    await dismiss();
    await executeAction(paths, action);
  }

  async function confirmParam(value: string) {
    const action = pendingParamAction;
    pendingParamAction = null;
    if (!action) return;
    const prompt = action.kind === "tool" ? PARAM_PROMPTS[action.tool] : undefined;
    if (!value && prompt?.emptyMeansCancel) {
      await dismiss();
      return;
    }
    const paths = droppedPaths;
    await dismiss();
    await executeAction(paths, action, value || undefined);
  }

  function cancelParam() {
    pendingParamAction = null;
    dismiss();
  }

  async function runAction(action: MenuAction) {
    await selectAction(action);
  }

  async function executeAction(paths: string[], action: MenuAction, param?: string) {
    try {
      if (action.kind === "convert") {
        await invoke("convert_file", { inputPath: paths[0], outputExt: action.extension });
      } else {
        await invoke("run_tool", { paths, tool: action.tool, param });
      }
    } catch (e) {
      console.error(e);
      showError(String(e));
    }
  }

  async function dismiss() {
    actions = [];
    droppedPaths = [];
    hoverIndex = null;
    pendingParamAction = null;
    try {
      await invoke("set_menu_active", { active: false });
    } catch (e) {
      console.error(e);
    }
  }

  function summaryOf(paths: string[]) {
    if (paths.length === 1) return paths[0].split(/[\\/]/).pop() ?? paths[0];
    return `${paths.length} Dateien`;
  }
</script>

{#if pendingParamAction}
  <ParamPrompt
    centerX={window.innerWidth / 2}
    centerY={window.innerHeight / 2}
    label={PARAM_PROMPTS[pendingParamAction.kind === "tool" ? pendingParamAction.tool : ""]?.label ?? ""}
    placeholder={PARAM_PROMPTS[pendingParamAction.kind === "tool" ? pendingParamAction.tool : ""]?.placeholder ?? ""}
    onConfirm={confirmParam}
    onCancel={cancelParam}
  />
{:else if actions.length}
  <PieMenu
    items={actions}
    centerX={window.innerWidth / 2}
    centerY={window.innerHeight / 2}
    fileName={summaryOf(droppedPaths)}
    {hoverIndex}
    onSelect={runAction}
    onCancel={dismiss}
    dim={false}
  />
{/if}

{#if errorMessage}
  <div class="toast" role="alert">{errorMessage}</div>
{/if}

<style>
  :global(html),
  :global(body) {
    background: transparent;
    margin: 0;
    overflow: hidden;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 24px;
    transform: translateX(-50%);
    max-width: min(90vw, 420px);
    background: #c0392b;
    color: white;
    padding: 0.6rem 1rem;
    border-radius: 8px;
    font-size: 0.8rem;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.3);
    z-index: 2000;
    word-break: break-word;
  }
</style>
