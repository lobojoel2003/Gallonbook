<script lang="ts">
  import { CLASS_LETTER, CLASS_SHORT } from "../lib/format";
  import type { TaxClass } from "../lib/types";

  let { cls, long = false }: { cls: TaxClass; long?: boolean } = $props();
  const color = $derived(cls === "juice" ? "var(--c-juice)" : `var(--c-${CLASS_LETTER[cls]})`);
</script>

<span class="badge" style="--c: {color}" title={CLASS_SHORT[cls]}>
  <span class="sw"></span>
  {#if cls !== "juice"}<b>({CLASS_LETTER[cls]})</b>{/if}
  {#if long || cls === "juice"}{CLASS_SHORT[cls]}{/if}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--c);
  }
  b {
    font-weight: 700;
    color: var(--c);
  }
</style>
