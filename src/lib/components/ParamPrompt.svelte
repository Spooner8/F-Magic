<script lang="ts">
  let {
    centerX,
    centerY,
    label,
    placeholder = "",
    onConfirm,
    onCancel,
  }: {
    centerX: number;
    centerY: number;
    label: string;
    placeholder?: string;
    onConfirm: (value: string) => void;
    onCancel: () => void;
  } = $props();

  let value = $state("");
  let inputEl: HTMLInputElement | undefined;

  $effect(() => {
    inputEl?.focus();
  });

  function submit() {
    // Empty is a valid answer for some actions (e.g. "rotate all pages") -
    // the caller decides what an empty value means, this just reports it.
    onConfirm(value.trim());
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onCancel();
    if (e.key === "Enter") submit();
  }
</script>

<!--
  Deliberately an in-webview UI, not window.prompt(): a native blocking
  dialog here would freeze this window's JS thread, and the background
  drag-watcher (which only knows "menu_active true/false", not "a modal is
  up") would then park the window out from under it the instant shift or
  the mouse button lets go - leaving an unreachable, unanswerable dialog.
  Keeping this inside the normal render tree means menu_active just stays
  true for as long as this is showing, which is all the watcher needs to
  leave the window alone.
-->
<div
  class="backdrop"
  onclick={onCancel}
  onkeydown={(e) => e.key === "Escape" && onCancel()}
  role="presentation"
>
  <div
    class="prompt"
    style="left: {centerX}px; top: {centerY}px;"
    onclick={(e) => e.stopPropagation()}
    role="presentation"
  >
    <label for="param-input">{label}</label>
    <input
      id="param-input"
      bind:this={inputEl}
      bind:value
      {placeholder}
      onkeydown={handleKeydown}
    />
    <div class="actions">
      <button type="button" onclick={onCancel}>Abbrechen</button>
      <button type="button" class="primary" onclick={submit}>OK</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1100;
    background: rgba(0, 0, 0, 0.25);
  }

  .prompt {
    position: absolute;
    transform: translate(-50%, -50%);
    width: 220px;
    background: white;
    border-radius: 10px;
    padding: 0.9rem;
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.3);
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  label {
    font-size: 0.75rem;
    font-weight: 600;
    color: #333;
  }

  input {
    font-size: 0.85rem;
    padding: 0.35rem 0.5rem;
    border: 1px solid #ccc;
    border-radius: 6px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.4rem;
    margin-top: 0.2rem;
  }

  button {
    font-size: 0.75rem;
    padding: 0.3rem 0.7rem;
    border-radius: 6px;
    border: 1px solid #ccc;
    background: #f0f0f0;
    cursor: pointer;
  }

  button.primary {
    background: #ff8c42;
    color: white;
    border-color: #ff8c42;
  }

  @media (prefers-color-scheme: dark) {
    .prompt {
      background: #2f2f2f;
    }
    label {
      color: #ddd;
    }
    input {
      background: #1f1f1f;
      color: #f6f6f6;
      border-color: #555;
    }
    button {
      background: #3a3a3a;
      color: #f6f6f6;
      border-color: #555;
    }
    button.primary {
      background: #ff8c42;
      border-color: #ff8c42;
    }
  }
</style>
