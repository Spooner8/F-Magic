<script module lang="ts">
  export type MenuAction =
    | { kind: "convert"; extension: string; label: string }
    | { kind: "tool"; tool: string; label: string };

  const PETAL_SIZE = 56;
  const TOOL_PETAL_SIZE = 104;
  const GAP = 16;
  const MIN_RADIUS = 100;

  /** Pure layout math, reused for both rendering and hit-testing a Drop
   * position against the wheel (see overlay/+page.svelte). Sizes items by
   * the *largest* petal present (tool petals are bigger than convert
   * petals) so a mix of both still gets even, non-overlapping spacing
   * instead of being sized as if every petal were the small kind. */
  export function layoutFor(items: MenuAction[]): { radius: number; positions: { x: number; y: number }[] } {
    const count = items.length;
    const maxSize = items.some((item) => item.kind === "tool") ? TOOL_PETAL_SIZE : PETAL_SIZE;
    const radius = Math.max(MIN_RADIUS, (count * (maxSize + GAP)) / (2 * Math.PI));
    const positions = Array.from({ length: count }, (_, i) => {
      const angle = -90 + (360 / count) * i;
      const rad = (angle * Math.PI) / 180;
      return { x: Math.cos(rad) * radius, y: Math.sin(rad) * radius };
    });
    return { radius, positions };
  }
</script>

<script lang="ts">
  let {
    items,
    centerX,
    centerY,
    fileName,
    onSelect,
    onCancel,
    dim = true,
    hoverIndex = null,
  }: {
    items: MenuAction[];
    centerX: number;
    centerY: number;
    fileName: string;
    onSelect: (action: MenuAction) => void;
    onCancel: () => void;
    dim?: boolean;
    hoverIndex?: number | null;
  } = $props();

  let positions = $derived(layoutFor(items).positions);

  function petalText(action: MenuAction) {
    return action.kind === "convert" ? `.${action.extension}` : action.label;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onCancel();
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div
  class="backdrop"
  class:dim
  onclick={onCancel}
  onkeydown={(e) => e.key === "Escape" && onCancel()}
  role="presentation"
>
  <div
    class="pie"
    style="left: {centerX}px; top: {centerY}px;"
    onclick={(e) => e.stopPropagation()}
    role="presentation"
  >
    <div
      class="center"
      onclick={onCancel}
      onkeydown={(e) => (e.key === "Enter" || e.key === " ") && onCancel()}
      role="button"
      tabindex="0"
    >
      <span class="filename">{fileName}</span>
      <span class="hint">Esc zum Abbrechen</span>
    </div>
    {#each items as item, i}
      {@const pos = positions[i]}
      <button
        class="petal"
        class:tool={item.kind === "tool"}
        class:hovered={hoverIndex === i}
        style="--x: {pos.x}px; --y: {pos.y}px;"
        onclick={() => onSelect(item)}
      >
        {petalText(item)}
      </button>
    {/each}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: transparent;
  }

  .backdrop.dim {
    background: rgba(0, 0, 0, 0.15);
  }

  .pie {
    position: absolute;
    width: 0;
    height: 0;
  }

  .center {
    position: absolute;
    transform: translate(-50%, -50%);
    width: 84px;
    height: 84px;
    border-radius: 50%;
    background: #00dbbe;
    color: white;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 0.4rem;
    cursor: pointer;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  }

  .filename {
    font-size: 0.65rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 72px;
  }

  .hint {
    font-size: 0.55rem;
    opacity: 0.85;
  }

  .petal {
    position: absolute;
    width: 56px;
    height: 56px;
    margin-left: -28px;
    margin-top: -28px;
    border-radius: 50%;
    border: 1px solid #ddd;
    background: white;
    font-weight: 600;
    font-size: 0.8rem;
    cursor: pointer;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.15);
    transition: transform 0.1s, background-color 0.1s;
    transform: translate(var(--x), var(--y)) scale(1);
    animation: pop-in 0.12s ease-out;
  }

  .petal.tool {
    width: 104px;
    height: 104px;
    margin-left: -52px;
    margin-top: -52px;
    border-radius: 50%;
    font-size: 0.68rem;
    font-weight: 600;
    line-height: 1.15;
    padding: 0.6rem;
    white-space: normal;
    border-color: #00dbbe;
    border-width: 2px;
  }

  .petal:hover,
  .petal.hovered {
    background-color: #00dbbe;
    color: white;
    transform: translate(var(--x), var(--y)) scale(1.15);
  }

  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translate(var(--x), var(--y)) scale(0.5);
    }
    to {
      opacity: 1;
      transform: translate(var(--x), var(--y)) scale(1);
    }
  }

  @media (prefers-color-scheme: dark) {
    .petal {
      background: #3a3a3a;
      color: #f6f6f6;
      border-color: #555;
    }
    .petal.tool {
      border-color: #00dbbe;
    }
  }
</style>
