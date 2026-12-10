<script lang="ts">
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { VESSEL_KIND_LABEL, date, gal, plural, relativeDays } from "../lib/format";
  import { href } from "../lib/router.svelte";
  import type { Dashboard, EntryView, VesselView } from "../lib/types";
  import ClassBadge from "../components/ClassBadge.svelte";
  import EntryRow from "../components/EntryRow.svelte";
  import Icon from "../components/Icon.svelte";
  import Sheet from "../components/Sheet.svelte";
  import TankGlyph from "../components/TankGlyph.svelte";

  let dash = $state<Dashboard | null>(null);
  let vessels = $state<VesselView[]>([]);
  let selected = $state<VesselView | null>(null);
  let vesselEntries = $state<EntryView[]>([]);
  let showEmpty = $state(true);

  $effect(() => {
    void app.version;
    void load();
  });

  async function load() {
    try {
      [dash, vessels] = await Promise.all([call<Dashboard>("dashboard.get"), call<VesselView[]>("vessels.list")]);
      if (selected) selected = vessels.find((v) => v.id === selected!.id) ?? null;
    } catch (e) {
      app.error(e, "Could not load the cellar");
    }
  }

  async function open(v: VesselView) {
    selected = v;
    vesselEntries = [];
    try {
      vesselEntries = await call<EntryView[]>("entries.list", { vessel_id: v.id, limit: 12 });
    } catch (e) {
      app.error(e);
    }
  }

  const groups = $derived.by(() => {
    const order = ["fermenter", "tank", "tote", "keg", "other", "barrel"] as const;
    return order
      .map((k) => ({
        kind: k,
        list: vessels.filter((v) => v.active && v.kind === k && (showEmpty || v.contents.length > 0)),
      }))
      .filter((g) => g.list.length);
  });

  const statusText = (v: VesselView) =>
    ({
      empty: "Empty",
      wine: "Wine",
      fermenting: "Fermenting",
      mixed: "Mixed",
      negative: "Negative",
      over: "Over capacity",
    })[v.status];

  const nextTone = $derived(
    dash?.next_report.status === "overdue" ? "err" : dash?.next_report.status === "due" ? "warn" : dash?.next_report.status === "filed" ? "ok" : "wine",
  );

  function quick(kind: string) {
    const v = selected;
    selected = null;
    app.openEntry(kind, { vessel_id: v?.id });
  }
</script>

<div class="page-head">
  <div>
    <div class="eyebrow">{dash?.winery.registry_number || "Cellar"}</div>
    <h1>{dash?.winery.name ?? "Cellar"}</h1>
    <div class="sub">{date(new Date().toISOString().slice(0, 10))} · {dash ? plural(dash.vessels.in_use, "vessel") : "…"} in use{dash && dash.vessels.fermenting ? ` · ${dash.vessels.fermenting} fermenting` : ""}</div>
  </div>
</div>

{#if dash}
  <section class="tiles">
    <div class="tile card">
      <div class="eyebrow">Wine on hand</div>
      <div class="big num">{gal(dash.summary.wine_total, { decimals: 0 })}<small>gal</small></div>
      <div class="muted small">{gal(dash.summary.wine_bulk, { decimals: 0 })} bulk · {gal(dash.summary.wine_bottled, { decimals: 0 })} bottled</div>
    </div>
    <div class="tile card">
      <div class="eyebrow">Juice fermenting</div>
      <div class="big num">{gal(dash.summary.juice, { decimals: 0 })}<small>gal</small></div>
      <div class="muted small">not wine until fermentation is logged</div>
    </div>
    <div class="tile card">
      <div class="eyebrow">Losses, last 14 days</div>
      <div class="big num">{gal(dash.losses_14d)}<small>gal</small></div>
      <div class="muted small">from racking, bottling and gauges</div>
    </div>
    <a class="tile card report" href={href("report", dash.next_report.period.key)}>
      <div class="eyebrow">Next report · {dash.frequency.current}</div>
      <div class="rp">{dash.next_report.period.label}</div>
      <div class="row">
        <span class="pill {nextTone}">
          {#if dash.next_report.status === "filed"}Filed{:else}Due {date(dash.next_report.period.due, true)}{/if}
        </span>
        {#if dash.next_report.status !== "filed"}<span class="muted small">{relativeDays(dash.next_report.days_to_due)}</span>{/if}
      </div>
    </a>
  </section>

  {#if dash.alerts.length}
    <section class="alerts">
      {#each dash.alerts.slice(0, 6) as a}
        <div class="callout {a.level === 'error' ? 'err' : a.level === 'warn' ? 'warn' : 'info'}">
          <Icon name={a.level === "info" ? "info" : "alert"} size={18} />
          <span>{a.message}</span>
        </div>
      {/each}
    </section>
  {/if}
{:else}
  <div class="tiles">{#each [1, 2, 3, 4] as _}<div class="tile card skeleton" style="height: 118px"></div>{/each}</div>
{/if}

<div class="row section-head">
  <h2>Vessels</h2>
  <span class="spacer"></span>
  <label class="check small"><input type="checkbox" bind:checked={showEmpty} /> Show empty</label>
</div>

{#each groups as g}
  <div class="eyebrow group">{VESSEL_KIND_LABEL[g.kind]}s · {g.list.length}</div>
  <div class="tanks" class:barrels={g.kind === "barrel"}>
    {#each g.list as v (v.id)}
      <button class="tank card {v.status}" data-vessel={v.code} onclick={() => open(v)}>
        <TankGlyph kind={v.kind} fill={v.fill} cls={v.contents[0]?.class ?? null} size={g.kind === "barrel" ? 34 : 46} />
        <div class="tinfo">
          <div class="row tight">
            <strong class="code">{v.code}</strong>
            {#if v.contents[0]}<ClassBadge cls={v.contents[0].class} />{/if}
          </div>
          {#if v.contents.length}
            <div class="lot">{v.contents.map((c) => c.lot_code).join(" + ")}</div>
            <div class="amt num"><b>{gal(v.total)}</b> / {gal(v.capacity, { decimals: 0 })} gal</div>
          {:else}
            <div class="lot faint">Empty</div>
            <div class="amt num faint">{gal(v.capacity, { decimals: 0 })} gal cap</div>
          {/if}
          {#if v.status === "negative" || v.status === "mixed" || v.status === "over"}
            <span class="pill err">{statusText(v)}</span>
          {:else if v.last_gauge && v.last_gauge.days_ago <= 90 && g.kind !== "barrel"}
            <div class="tiny faint">gauged {v.last_gauge.days_ago}d ago{v.last_gauge.variance ? ` · ${gal(v.last_gauge.variance, { sign: true })}` : ""}</div>
          {/if}
        </div>
      </button>
    {/each}
  </div>
{/each}

{#if dash && dash.recent.length}
  <div class="row section-head">
    <h2>Recent entries</h2>
    <span class="spacer"></span>
    <a href={href("log")} class="btn small ghost">All entries <Icon name="chevron" size={16} /></a>
  </div>
  <div class="card list">
    {#each dash.recent as e (e.id)}
      <EntryRow entry={e} />
    {/each}
  </div>
{/if}

{#if selected}
  {@const v = selected}
  <Sheet title="{v.code} · {VESSEL_KIND_LABEL[v.kind]}" subtitle={[v.name, v.location].filter(Boolean).join(" · ")} variant="drawer" onclose={() => (selected = null)}>
    <div class="stack">
      <div class="vhead">
        <TankGlyph kind={v.kind} fill={v.fill} cls={v.contents[0]?.class ?? null} size={70} />
        <div>
          <div class="big num">{gal(v.total)}<small>of {gal(v.capacity, { decimals: 0 })} gal</small></div>
          {#each v.contents as c}
            <div class="row tight"><a href={href("lots", c.lot_id)} onclick={() => (selected = null)}>Lot {c.lot_code}</a><ClassBadge cls={c.class} long /></div>
          {:else}
            <div class="muted">Empty</div>
          {/each}
          {#if v.last_gauge}
            <div class="small muted">Last gauged {date(v.last_gauge.date)} ({gal(v.last_gauge.variance, { sign: true })} gal)</div>
          {/if}
        </div>
      </div>
      <div class="quick">
        {#if v.contents.length}
          <button onclick={() => quick("gauge")}><Icon name="gauge" /> Gauge</button>
          <button onclick={() => quick("rack")}><Icon name="rack" /> Rack</button>
          {#if v.status === "fermenting"}
            <button onclick={() => quick("ferment_complete")}><Icon name="ferment" /> Fermentation done</button>
            <button onclick={() => quick("press")}><Icon name="press" /> Press</button>
          {:else}
            <button onclick={() => quick("bottle")}><Icon name="bottle" /> Bottle</button>
            <button onclick={() => quick("treatment")}><Icon name="treatment" /> Treatment</button>
            <button onclick={() => quick("removal")}><Icon name="removal" /> Removal</button>
          {/if}
          <button onclick={() => quick("blend")}><Icon name="blend" /> Blend into</button>
        {:else}
          <button onclick={() => quick("crush")}><Icon name="grape" /> Crush into</button>
          <button onclick={() => quick("receipt")}><Icon name="receipt" /> Receive into</button>
        {/if}
      </div>
      <h3>History</h3>
      <div class="card list">
        {#each vesselEntries as e (e.id)}
          <EntryRow entry={e} compact />
        {:else}
          <div class="empty small">No entries yet.</div>
        {/each}
      </div>
    </div>
  </Sheet>
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 18px;
  }
  @media (max-width: 1100px) {
    .tiles {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .tile {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--ink);
  }
  .tile.report:hover {
    border-color: var(--wine);
    text-decoration: none;
  }
  .big {
    font-family: var(--serif);
    font-size: 2.1rem;
    font-weight: 600;
    line-height: 1.1;
  }
  .big small {
    font-family: var(--sans);
    font-size: 0.9rem;
    color: var(--ink-3);
    margin-left: 6px;
    font-weight: 500;
  }
  .rp {
    font-family: var(--serif);
    font-size: 1.35rem;
    font-weight: 600;
  }
  .alerts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 8px;
    margin-bottom: 10px;
  }
  .section-head {
    margin: 26px 0 10px;
  }
  .group {
    margin: 14px 0 8px;
  }
  .tanks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
    gap: 10px;
  }
  .tanks.barrels {
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  }
  .tank {
    justify-content: flex-start;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    min-height: 92px;
    text-align: left;
    white-space: normal;
    font-weight: 400;
  }
  .tank:hover {
    border-color: var(--wine);
  }
  .tank.empty {
    background: var(--paper);
    box-shadow: none;
  }
  .tinfo {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .tight {
    gap: 8px;
  }
  .code {
    font-size: 1.08rem;
  }
  .lot {
    font-weight: 600;
    font-size: 0.88rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .amt {
    font-size: 0.84rem;
    color: var(--ink-2);
  }
  .list {
    overflow: hidden;
  }
  .vhead {
    display: flex;
    gap: 18px;
    align-items: center;
  }
  .quick {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
  }
  .quick button {
    justify-content: flex-start;
  }
</style>
