<script lang="ts">
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { date, gal } from "../lib/format";
  import { href, router } from "../lib/router.svelte";
  import type { FamilyNode, LotDetail, LotView } from "../lib/types";
  import ClassBadge from "../components/ClassBadge.svelte";
  import EntryRow from "../components/EntryRow.svelte";
  import Icon from "../components/Icon.svelte";

  let { id = "" }: { id?: string } = $props();

  let lots = $state<LotView[]>([]);
  let detail = $state<LotDetail | null>(null);
  let filter = $state<"active" | "bulk" | "bottled" | "all">("active");
  let q = $state("");

  $effect(() => {
    void app.version;
    call<LotView[]>("lots.list")
      .then((r) => (lots = r))
      .catch((e) => app.error(e));
  });

  $effect(() => {
    void app.version;
    if (!id) {
      detail = null;
      return;
    }
    call<LotDetail>("lots.get", { id })
      .then((r) => (detail = r))
      .catch((e) => app.error(e));
  });

  const shown = $derived(
    lots
      .filter((l) =>
        filter === "all" ? true : filter === "active" ? l.active : filter === "bulk" ? l.bulk > 0 : l.bottled_gallons > 0,
      )
      .filter((l) => !q || `${l.code} ${l.varieties} ${l.vessels.join(" ")}`.toLowerCase().includes(q.toLowerCase())),
  );

  const ruleLabel: Record<string, string> = { varietal: "Varietal", appellation: "Appellation", vintage: "Vintage" };
</script>

{#if id && detail}
  {@const d = detail}
  <div class="page-head">
    <div>
      <a class="back" href={href("lots")}><Icon name="back" size={18} /> All lots</a>
      <h1>Lot {d.lot.code}</h1>
      <div class="sub row wrap">
        <ClassBadge cls={d.class} long />
        <span>· {d.lot.origin === "crush" ? "Crushed" : d.lot.origin === "blend" ? "Blended" : d.lot.origin === "bottling" ? "Bottled" : "Received"} {date(d.lot.created_date)}</span>
        {#if d.lot.vintage}<span>· vintage {d.lot.vintage}</span>{/if}
        {#if d.lot.bottle_ml}<span>· {d.lot.bottle_ml} mL bottles</span>{/if}
      </div>
    </div>
  </div>

  <div class="detail">
    <section class="card pad stack">
      <div class="row"><h2>Where it came from</h2></div>
      <p class="small muted">Every input weighted by the gallons it contributed, traced back through blends and bottlings to the vineyard blocks.</p>
      <div class="comp">
        {#each d.composition as c}
          <div class="crow">
            <div class="clabel">
              <strong>{c.label}</strong>
              <span class="small muted">{c.detail}</span>
            </div>
            <div class="cbar"><span style="width: {Math.max(1, c.percent)}%"></span></div>
            <b class="num pctv">{c.percent.toFixed(1)}%</b>
          </div>
        {/each}
      </div>
      {#if d.family.children.length}
        <h3>Family tree</h3>
        <ul class="tree">{@render node(d.family)}</ul>
      {/if}
    </section>

    <aside class="stack">
      <section class="card pad stack">
        <h2>Label check</h2>
        <p class="small muted">Federal minimums for label statements, from the composition. Guidance for your COLA; 27 CFR part 4 has exceptions.</p>
        {#each d.label_check.rules as r}
          <div class="rule {r.pass ? 'pass' : 'fail'}">
            <span class="ri"><Icon name={r.pass ? "check" : "alert"} size={18} /></span>
            <div>
              <div><span class="eyebrow">{ruleLabel[r.rule]}</span></div>
              <strong>{r.statement}</strong>
              <div class="small">{r.percent.toFixed(1)}% · needs {r.required}%</div>
              <div class="tiny faint">{r.basis}</div>
            </div>
          </div>
        {:else}
          <p class="faint small">No vineyard blocks recorded for this lot.</p>
        {/each}
        {#if d.label_check.unknown_percent > 0.05}
          <div class="callout info small"><Icon name="info" size={18} /> {d.label_check.unknown_percent.toFixed(1)}% has no recorded vineyard origin.</div>
        {/if}
      </section>

      <section class="card pad stack">
        <h2>On hand</h2>
        {#each d.locations as l}
          <div class="row">
            <span>{l.vessel_code ?? "Bottled stock"}</span>
            <span class="spacer"></span>
            <ClassBadge cls={l.class} />
            <b class="num">{gal(l.gallons)} gal</b>
            {#if l.bottles !== null}<span class="muted small num">{l.bottles.toLocaleString()} btl</span>{/if}
          </div>
        {:else}
          <p class="faint small">Nothing left on hand.</p>
        {/each}
        {#if d.used_in.length}
          <h3>Went into</h3>
          {#each d.used_in as u}
            <a href={href("lots", u.id)} class="row"><span>Lot {u.code}</span><span class="spacer"></span><span class="num">{gal(u.gallons)} gal</span></a>
          {/each}
        {/if}
      </section>
    </aside>
  </div>

  <h2 class="hist">History</h2>
  <div class="card list">
    {#each d.entries as e (e.id)}<EntryRow entry={e} />{/each}
  </div>
{:else}
  <div class="page-head">
    <div>
      <h1>Lots</h1>
      <div class="sub">Every wine from crush to bottle, with the vineyard blocks behind it.</div>
    </div>
  </div>

  <div class="row wrap bar">
    <div class="seg">
      {#each [["active", "On hand"], ["bulk", "In tanks"], ["bottled", "Bottled"], ["all", "All"]] as [k, label]}
        <button class:on={filter === k} onclick={() => (filter = k as typeof filter)}>{label}</button>
      {/each}
    </div>
    <span class="spacer"></span>
    <input class="search" placeholder="Find a lot, variety or vessel…" bind:value={q} />
  </div>

  <div class="lots">
    {#each shown as l (l.id)}
      <button class="lot card" data-lot={l.code} onclick={() => router.go("lots", l.id)}>
        <div class="row">
          <strong class="code">{l.code}</strong>
          <ClassBadge cls={l.current_class} />
          <span class="spacer"></span>
          {#if l.bottled}<span class="pill">bottled</span>{:else if l.current_class === "juice"}<span class="pill warn">fermenting</span>{/if}
        </div>
        <div class="var">{l.varieties || "—"}</div>
        <div class="row small muted">
          {#if l.bottled}
            <span class="num">{(l.bottles ?? 0).toLocaleString()} bottles · {gal(l.bottled_gallons)} gal</span>
          {:else if l.bulk > 0}
            <span class="num">{gal(l.bulk)} gal in {l.vessels.join(", ")}</span>
          {:else}
            <span>none on hand</span>
          {/if}
          <span class="spacer"></span>
          <span>{date(l.created_date)}</span>
        </div>
      </button>
    {:else}
      <div class="empty">No lots here yet. Lots are created when you crush, blend, bottle or receive wine.</div>
    {/each}
  </div>
{/if}

{#snippet node(n: FamilyNode)}
  {#each n.children as c}
    <li>
      <span class="tn k-{c.kind}">
        {#if c.kind === "lot" && c.id}<a href={href("lots", c.id)}>{c.label}</a>{:else}<strong>{c.label}</strong>{/if}
        {#if c.detail}<span class="faint small">{c.detail}</span>{/if}
        {#if c.gallons !== undefined}<span class="num small muted">{gal(c.gallons)} gal</span>{/if}
      </span>
      {#if c.children.length}<ul>{@render node(c)}</ul>{/if}
    </li>
  {/each}
{/snippet}

<style>
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 600;
    margin-bottom: 6px;
  }
  .bar {
    margin-bottom: 14px;
  }
  .search {
    width: min(340px, 100%);
  }
  .seg {
    display: inline-flex;
    border: 1px solid var(--rule-2);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }
  .seg button {
    border: none;
    border-radius: 0;
    background: var(--card);
    color: var(--ink-2);
  }
  .seg button + button {
    border-left: 1px solid var(--rule-2);
  }
  .seg button.on {
    background: var(--wine);
    color: #fff;
  }
  .lots {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
  }
  .lot {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    padding: 14px 16px;
    text-align: left;
    white-space: normal;
    font-weight: 400;
    min-height: 110px;
  }
  .lot:hover {
    border-color: var(--wine);
  }
  .code {
    font-size: 1.15rem;
    font-family: var(--serif);
  }
  .var {
    font-weight: 600;
    color: var(--ink-2);
  }
  .detail {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(280px, 1fr);
    gap: 16px;
    align-items: start;
  }
  @media (max-width: 960px) {
    .detail {
      grid-template-columns: 1fr;
    }
  }
  .comp {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .crow {
    display: grid;
    grid-template-columns: minmax(160px, 1fr) minmax(80px, 1.2fr) 64px;
    gap: 12px;
    align-items: center;
  }
  .clabel {
    display: flex;
    flex-direction: column;
  }
  .cbar {
    height: 12px;
    background: var(--paper-2);
    border-radius: 6px;
    overflow: hidden;
  }
  .cbar span {
    display: block;
    height: 100%;
    background: var(--wine);
    border-radius: 0 4px 4px 0;
  }
  .pctv {
    text-align: right;
  }
  .rule {
    display: flex;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--ok-soft);
  }
  .rule.fail {
    background: var(--warn-soft);
  }
  .ri {
    color: var(--ok);
    margin-top: 16px;
  }
  .fail .ri {
    color: var(--warn);
  }
  .tree,
  .tree ul {
    list-style: none;
    padding-left: 18px;
    margin: 0;
    border-left: 2px solid var(--rule);
  }
  .tree {
    border-left: none;
    padding-left: 0;
  }
  .tree li {
    margin: 6px 0;
  }
  .tn {
    display: inline-flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .tn.k-block strong {
    color: var(--ok);
  }
  .hist {
    margin: 26px 0 10px;
  }
  .list {
    overflow: hidden;
  }
</style>
