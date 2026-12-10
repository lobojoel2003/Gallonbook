<script lang="ts">
  // Touch-friendly vessel grid: big buttons with what is in each vessel.
  import { CLASS_LETTER, gal } from "../lib/format";
  import type { VesselView } from "../lib/types";

  let {
    vessels,
    value = $bindable(""),
    filter = "any",
    exclude = [],
    label = "Vessel",
  }: {
    vessels: VesselView[];
    value?: string;
    filter?: "any" | "filled" | "empty" | "juice" | "wine";
    exclude?: string[];
    label?: string;
  } = $props();

  let showAll = $state(false);
  let query = $state("");

  const matches = (v: VesselView) => {
    if (!v.active) return false;
    if (exclude.includes(v.id)) return false;
    switch (filter) {
      case "filled":
        return v.total > 0;
      case "empty":
        return v.contents.length === 0;
      case "juice":
        return v.contents.some((c) => c.class === "juice");
      case "wine":
        return v.contents.some((c) => c.class !== "juice" && c.gallons > 0);
      default:
        return true;
    }
  };

  const list = $derived(
    vessels
      .filter((v) => (showAll ? v.active && !exclude.includes(v.id) : matches(v)))
      .filter((v) => !query || v.code.toLowerCase().includes(query.toLowerCase()) || v.contents.some((c) => c.lot_code.toLowerCase().includes(query.toLowerCase()))),
  );

  function color(v: VesselView) {
    const c = v.contents[0]?.class;
    if (!c) return "var(--rule-2)";
    return c === "juice" ? "var(--c-juice)" : `var(--c-${CLASS_LETTER[c]})`;
  }
</script>

<div class="picker">
  <div class="row head">
    <span class="lbl">{label}</span>
    <span class="spacer"></span>
    {#if vessels.length > 12}
      <input class="q" placeholder="Find…" bind:value={query} aria-label="Find vessel" />
    {/if}
    {#if filter !== "any"}
      <label class="check tiny"><input type="checkbox" bind:checked={showAll} /> show all</label>
    {/if}
  </div>
  <div class="grid" role="radiogroup" aria-label={label}>
    {#each list as v (v.id)}
      <button
        type="button"
        role="radio"
        aria-checked={value === v.id}
        class="v"
        class:on={value === v.id}
        style="--c: {color(v)}"
        data-code={v.code}
        onclick={() => (value = v.id)}
      >
        <span class="code">{v.code}</span>
        {#if v.contents.length}
          <span class="what">{v.contents.map((c) => c.lot_code).join(" + ")}</span>
          <span class="amt num">{gal(v.total)} gal</span>
        {:else}
          <span class="what faint">empty</span>
          <span class="amt faint num">{gal(v.capacity)} cap</span>
        {/if}
        <span class="bar" style="width: {Math.min(100, v.fill * 100)}%"></span>
      </button>
    {:else}
      <div class="faint small none">No matching vessels.</div>
    {/each}
  </div>
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .head {
    gap: 10px;
  }
  .lbl {
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--ink-2);
  }
  .q {
    width: 140px;
    min-height: 36px;
  }
  .check.tiny {
    min-height: 36px;
    font-size: 0.82rem;
    color: var(--ink-2);
  }
  .check.tiny input {
    width: 18px;
    height: 18px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
    gap: 8px;
    max-height: 260px;
    overflow: auto;
    padding: 2px;
  }
  .v {
    position: relative;
    overflow: hidden;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    padding: 8px 10px 10px;
    min-height: 74px;
    white-space: normal;
    text-align: left;
    border-left: 5px solid var(--c);
  }
  .v.on {
    border-color: var(--wine);
    border-left-color: var(--c);
    background: var(--wine-soft);
    box-shadow: 0 0 0 2px var(--wine) inset;
  }
  .code {
    font-weight: 750;
    font-size: 1.02rem;
  }
  .what {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--ink-2);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .amt {
    font-size: 0.8rem;
    font-weight: 500;
    color: var(--ink-2);
  }
  .bar {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 4px;
    background: var(--c);
    opacity: 0.7;
  }
  .none {
    padding: 10px;
  }
</style>
