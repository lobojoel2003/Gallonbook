<script lang="ts">
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { CLASS_LABEL, gal, today } from "../lib/format";
  import type { LedgerSummary, VesselView } from "../lib/types";
  import ClassBadge from "../components/ClassBadge.svelte";
  import LedgerChart from "../components/LedgerChart.svelte";

  type Point = { date: string; bulk: number; bottled: number; juice: number };
  let summary = $state<LedgerSummary | null>(null);
  let points = $state<Point[]>([]);
  let vessels = $state<VesselView[]>([]);
  let asOf = $state(today());
  let showTable = $state(false);

  $effect(() => {
    void app.version;
    const d = asOf;
    Promise.all([
      call<LedgerSummary>("ledger.summary", { as_of: d }),
      call<{ points: Point[] }>("ledger.series", {}),
      call<VesselView[]>("vessels.list"),
    ])
      .then(([s, p, v]) => {
        summary = s;
        points = p.points;
        vessels = v;
      })
      .catch((e) => app.error(e));
  });

  const filled = $derived(vessels.filter((v) => v.contents.length));
</script>

<div class="page-head">
  <div>
    <h1>Gallon ledger</h1>
    <div class="sub">Running balance by tax class. Every entry posts here the day it is logged.</div>
  </div>
  <span class="spacer"></span>
  <label class="field">As of <input type="date" bind:value={asOf} max={today()} /></label>
</div>

<section class="card pad">
  <div class="row">
    <h2>Gallons on hand, last 12 months</h2>
    <span class="spacer"></span>
    <button class="small ghost" onclick={() => (showTable = !showTable)}>{showTable ? "Hide" : "Show"} data table</button>
  </div>
  {#if points.length}
    <LedgerChart {points} />
  {:else}
    <div class="skeleton" style="height: 280px"></div>
  {/if}
  {#if showTable}
    <div class="tablewrap">
      <table class="data">
        <thead><tr><th>Date</th><th class="r">Bulk wine</th><th class="r">Bottled wine</th><th class="r">Juice &amp; must</th></tr></thead>
        <tbody>
          {#each points as p}
            <tr><td>{p.date}</td><td class="r">{gal(p.bulk)}</td><td class="r">{gal(p.bottled)}</td><td class="r">{gal(p.juice)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

{#if summary}
  <div class="two">
    <section class="card">
      <div class="pad-h"><h2>By tax class</h2><p class="small muted">Balances at the end of {asOf}.</p></div>
      <table class="data">
        <thead><tr><th>Class</th><th class="r">Bulk</th><th class="r">Bottled</th><th class="r">Total</th></tr></thead>
        <tbody>
          {#each summary.classes.filter((c) => c.total !== 0 || c.class !== "juice") as c}
            <tr>
              <td><ClassBadge cls={c.class} />{#if c.class !== "juice"} <span class="small muted">{CLASS_LABEL[c.class]}</span>{/if}</td>
              <td class="r">{c.bulk ? gal(c.bulk) : ""}</td>
              <td class="r">{c.bottled ? gal(c.bottled) : ""}</td>
              <td class="r"><b>{c.total ? gal(c.total) : "–"}</b></td>
            </tr>
          {/each}
          <tr class="tot">
            <td><b>Wine, all classes</b></td>
            <td class="r"><b>{gal(summary.wine_bulk)}</b></td>
            <td class="r"><b>{gal(summary.wine_bottled)}</b></td>
            <td class="r"><b>{gal(summary.wine_total)}</b></td>
          </tr>
        </tbody>
      </table>
    </section>

    <section class="card">
      <div class="pad-h"><h2>By vessel, today</h2><p class="small muted">Book volume in each vessel that holds wine or juice.</p></div>
      <table class="data">
        <thead><tr><th>Vessel</th><th>Lot</th><th>Class</th><th class="r">Gallons</th><th class="r">Fill</th></tr></thead>
        <tbody>
          {#each filled as v}
            <tr>
              <td><b>{v.code}</b></td>
              <td>{v.contents.map((c) => c.lot_code).join(" + ")}</td>
              <td>{#if v.contents[0]}<ClassBadge cls={v.contents[0].class} />{/if}</td>
              <td class="r">{gal(v.total)}</td>
              <td class="r small muted">{v.capacity ? `${Math.round(v.fill * 100)}%` : ""}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  </div>
{/if}

<style>
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    margin-top: 16px;
    align-items: start;
  }
  @media (max-width: 960px) {
    .two {
      grid-template-columns: 1fr;
    }
  }
  .pad-h {
    padding: 16px 18px 4px;
  }
  .pad-h p {
    margin: 4px 0 0;
  }
  .tot td {
    border-top: 2px solid var(--rule-2);
  }
  .tablewrap {
    max-height: 320px;
    overflow: auto;
    margin-top: 12px;
  }
</style>
