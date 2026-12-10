<script lang="ts">
  import { KIND_BY_ID } from "../lib/kinds";
  import { date, gal, pct } from "../lib/format";
  import { href } from "../lib/router.svelte";
  import type { EntryView } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { entry, compact = false }: { entry: EntryView; compact?: boolean } = $props();
  const k = $derived(KIND_BY_ID[entry.kind]);
</script>

<a class="er" class:voided={entry.voided} class:compact href={href("log", entry.id)} data-entry={entry.id}>
  <span class="ic"><Icon name={k?.icon ?? "log"} size={compact ? 18 : 22} /></span>
  <span class="body">
    <span class="top">
      <strong>{k?.label ?? entry.kind}</strong>
      <span class="faint small">{date(entry.date)}{entry.author ? ` · ${entry.author}` : ""}</span>
      {#if entry.voided}<span class="pill err">voided</span>{/if}
    </span>
    <span class="sum">{entry.summary}</span>
    {#if entry.note && !compact}<span class="note faint small">“{entry.note}”</span>{/if}
  </span>
  {#if Math.abs(entry.variance) > 0.0005}
    <span class="var num" class:gain={entry.variance < 0}>
      {entry.variance > 0 ? "−" : "+"}{gal(Math.abs(entry.variance))} gal
      {#if entry.variance_percent}<small>{pct(Math.abs(entry.variance_percent))}</small>{/if}
    </span>
  {/if}
</a>

<style>
  .er {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 12px 16px;
    border-bottom: 1px solid var(--rule);
    color: var(--ink);
    text-decoration: none;
  }
  .er:last-child {
    border-bottom: none;
  }
  .er:hover {
    background: var(--paper-2);
    text-decoration: none;
  }
  .er.compact {
    padding: 10px 12px;
    gap: 10px;
  }
  .voided {
    opacity: 0.55;
  }
  .voided .sum {
    text-decoration: line-through;
  }
  .ic {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: var(--wine-soft);
    color: var(--wine);
    display: grid;
    place-items: center;
    flex: none;
  }
  .compact .ic {
    width: 30px;
    height: 30px;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }
  .top {
    display: flex;
    gap: 10px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .sum {
    color: var(--ink-2);
    font-size: 0.92rem;
  }
  .compact .sum {
    font-size: 0.85rem;
  }
  .var {
    color: var(--warn);
    font-weight: 700;
    font-size: 0.9rem;
    white-space: nowrap;
    text-align: right;
    display: flex;
    flex-direction: column;
  }
  .var.gain {
    color: var(--ok);
  }
  .var small {
    font-weight: 500;
    font-size: 0.75rem;
  }
</style>
