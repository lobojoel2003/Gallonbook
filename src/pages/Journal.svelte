<script lang="ts">
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { gal, date } from "../lib/format";
  import { KINDS, KIND_BY_ID } from "../lib/kinds";
  import { router } from "../lib/router.svelte";
  import type { EntryView, PostingView } from "../lib/types";
  import ClassBadge from "../components/ClassBadge.svelte";
  import EntryRow from "../components/EntryRow.svelte";
  import Icon from "../components/Icon.svelte";
  import Sheet from "../components/Sheet.svelte";

  let { id = "" }: { id?: string } = $props();

  let entries = $state<EntryView[]>([]);
  let loading = $state(true);
  let kind = $state("");
  let from = $state("");
  let to = $state("");
  let q = $state("");
  let voided = $state(false);

  let detail = $state<{ entry: EntryView; postings: PostingView[] } | null>(null);
  let voidReason = $state("");
  let voiding = $state(false);

  $effect(() => {
    void app.version;
    const params = { kind: kind || undefined, from: from || undefined, to: to || undefined, include_voided: voided, limit: 2000 };
    loading = true;
    call<EntryView[]>("entries.list", params)
      .then((r) => (entries = r))
      .catch((e) => app.error(e))
      .finally(() => (loading = false));
  });

  $effect(() => {
    void app.version;
    if (id) {
      call<{ entry: EntryView; postings: PostingView[] }>("entries.get", { id })
        .then((r) => (detail = r))
        .catch((e) => app.error(e));
    } else {
      detail = null;
    }
  });

  const filtered = $derived(
    q ? entries.filter((e) => `${e.summary} ${e.note} ${e.author}`.toLowerCase().includes(q.toLowerCase())) : entries,
  );
  const months = $derived.by(() => {
    const out: { key: string; label: string; items: EntryView[] }[] = [];
    for (const e of filtered) {
      const key = e.date.slice(0, 7);
      let g = out[out.length - 1];
      if (!g || g.key !== key) {
        const d = new Date(`${key}-01T00:00:00Z`);
        g = { key, label: d.toLocaleDateString("en-US", { month: "long", year: "numeric", timeZone: "UTC" }), items: [] };
        out.push(g);
      }
      g.items.push(e);
    }
    return out;
  });

  async function doVoid() {
    if (!detail) return;
    voiding = true;
    try {
      await call("entries.void", { id: detail.entry.id, reason: voidReason });
      app.toast({ kind: "ok", title: "Entry voided", body: "Its postings were removed from the ledger." });
      voidReason = "";
      app.changed();
    } catch (e) {
      app.error(e, "Could not void");
    } finally {
      voiding = false;
    }
  }

  function close() {
    router.go("log");
  }
</script>

<div class="page-head">
  <div>
    <h1>Cellar log</h1>
    <div class="sub">Every entry, newest first. Tap one to see the ledger postings it made.</div>
  </div>
</div>

<div class="filters card pad">
  <label class="field">
    Kind
    <select bind:value={kind}>
      <option value="">All kinds</option>
      {#each KINDS as k}<option value={k.kind}>{k.label}</option>{/each}
    </select>
  </label>
  <label class="field">From <input type="date" bind:value={from} /></label>
  <label class="field">To <input type="date" bind:value={to} /></label>
  <label class="field grow">Search <input bind:value={q} placeholder="Vessel, lot, note…" /></label>
  <label class="check"><input type="checkbox" bind:checked={voided} /> Voided</label>
</div>

{#if loading && !entries.length}
  <div class="skeleton" style="height: 300px; margin-top: 16px"></div>
{:else if !filtered.length}
  <div class="empty">No entries match.</div>
{:else}
  {#each months as m (m.key)}
    <div class="eyebrow month">{m.label} · {m.items.length}</div>
    <div class="card list">
      {#each m.items as e (e.id)}<EntryRow entry={e} />{/each}
    </div>
  {/each}
{/if}

{#if detail}
  {@const e = detail.entry}
  <Sheet title={KIND_BY_ID[e.kind]?.label ?? e.kind} subtitle="{date(e.date)}{e.author ? ` · ${e.author}` : ''}" variant="drawer" onclose={close}>
    <div class="stack">
      <p class="sum">{e.summary}</p>
      {#if e.note}<p class="muted">“{e.note}”</p>{/if}
      {#if e.voided}
        <div class="callout err"><Icon name="void" size={18} /> Voided: {e.void_reason}</div>
      {/if}
      {#if Math.abs(e.variance) > 0.0005}
        <div class="callout {e.variance > 0 ? 'warn' : 'info'}">
          <Icon name="alert" size={18} />
          {e.variance > 0 ? "Loss" : "Gain"} of {gal(Math.abs(e.variance))} gal{e.variance_percent ? ` (${Math.abs(e.variance_percent).toFixed(1)}% of the volume moved)` : ""}
        </div>
      {/if}
      <h3>Ledger postings</h3>
      <p class="small muted">Postings in each tax class sum to zero: every gallon that leaves an account lands in another or on a line of the form.</p>
      <table class="data">
        <thead><tr><th>Account</th><th>Class</th><th>Line</th><th class="r">Gallons</th></tr></thead>
        <tbody>
          {#each detail.postings as p}
            <tr>
              <td class="small">{p.account_label}</td>
              <td><ClassBadge cls={p.class} /></td>
              <td class="small">{p.form_line ?? ""}</td>
              <td class="r num" class:neg={p.amount < 0}>{p.amount > 0 ? "+" : ""}{gal(p.amount)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <div class="tiny faint mono">id {e.id} · {e.hlc}</div>
      {#if !e.voided}
        <details class="void">
          <summary>Void this entry</summary>
          <div class="stack">
            <p class="small muted">Voiding keeps the entry in the log but removes its postings. Fix mistakes by voiding and logging again.</p>
            <label class="field">Reason <input bind:value={voidReason} placeholder="e.g. wrong tank" /></label>
            <button class="danger" disabled={!voidReason.trim() || voiding} onclick={doVoid}><Icon name="void" size={18} /> Void entry</button>
          </div>
        </details>
      {/if}
    </div>
  </Sheet>
{/if}

<style>
  .filters {
    display: flex;
    gap: 12px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .filters .field {
    min-width: 150px;
  }
  .grow {
    flex: 1;
  }
  .month {
    margin: 22px 0 8px;
  }
  .list {
    overflow: hidden;
  }
  .sum {
    font-size: 1.05rem;
    margin: 0;
  }
  .neg {
    color: var(--ink-2);
  }
  .void summary {
    cursor: pointer;
    color: var(--err);
    font-weight: 600;
    min-height: 40px;
    display: flex;
    align-items: center;
  }
</style>
