<script lang="ts">
  import { call, exportPdf } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { CLASS_LABEL, date, gal, relativeDays, today, units } from "../lib/format";
  import { KIND_BY_ID } from "../lib/kinds";
  import { href, router } from "../lib/router.svelte";
  import type { CellDetail, Frequency, PeriodStatus, Report } from "../lib/types";
  import Icon from "../components/Icon.svelte";
  import Sheet from "../components/Sheet.svelte";

  let { period = "" }: { period?: string } = $props();

  interface Periods {
    year: number;
    frequency: Frequency;
    suggested: Frequency;
    peak: number;
    periods: PeriodStatus[];
    years: number[];
    next: PeriodStatus;
  }

  let periods = $state<Periods | null>(null);
  let year = $state<number | null>(null);
  let report = $state<Report | null>(null);
  let loading = $state(false);
  let cell = $state<CellDetail | null>(null);
  let filing = $state(false);
  let filedOn = $state(today());
  let fileNote = $state("");
  let exporting = $state(false);

  // Default to the report that needs attention next.
  $effect(() => {
    void app.version;
    call<Periods>("report.periods", year ? { year } : {})
      .then((p) => {
        periods = p;
        if (!period) router.go("report", p.next.period.key);
        else if (year === null) year = Number(period.slice(0, 4));
      })
      .catch((e) => app.error(e));
  });

  $effect(() => {
    void app.version;
    if (!period) return;
    loading = true;
    call<Report>("report.get", { period })
      .then((r) => {
        report = r;
        const y = Number(r.period.start.slice(0, 4));
        if (year !== y) year = y;
      })
      .catch((e) => app.error(e))
      .finally(() => (loading = false));
  });

  const status = $derived(periods?.periods.find((p) => p.period.key === period) ?? (periods?.next.period.key === period ? periods?.next : null));
  const ended = $derived(report ? today() > report.period.end : false);
  const errors = $derived(report?.checks.filter((c) => c.level === "error") ?? []);
  const warns = $derived(report?.checks.filter((c) => c.level === "warn") ?? []);
  const changed = $derived(new Set(report?.changed_since_filing.map(([s, l, c]) => `${s}${l}-${c}`) ?? []));
  const usedColumns = $derived.by(() => {
    const used = [false, false, false, false, false, false];
    for (const s of report?.sections ?? []) for (const l of s.lines) l.values.forEach((v, i) => (used[i] ||= v !== 0));
    return used;
  });

  async function openCell(section: string, line: number, column: number) {
    try {
      cell = await call<CellDetail>("report.cell", { period, section, line, column });
    } catch (e) {
      app.error(e);
    }
  }

  async function pdf() {
    if (!report) return;
    exporting = true;
    try {
      const slug = report.winery.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "winery";
      const msg = await exportPdf(period, `5120-17-${slug}-${period}.pdf`);
      if (msg) app.toast({ kind: "ok", title: "PDF worksheet ready", body: msg });
    } catch (e) {
      app.error(e, "PDF export failed");
    } finally {
      exporting = false;
    }
  }

  async function markFiled() {
    try {
      await call("report.file", { period, filed_on: filedOn, note: fileNote });
      filing = false;
      app.toast({ kind: "ok", title: "Marked as filed", body: "Line 1 of the next report now carries these closing balances." });
      app.changed();
    } catch (e) {
      app.error(e, "Could not mark as filed");
    }
  }

  const statusTone = (s: string) => (s === "filed" ? "ok" : s === "overdue" ? "err" : s === "due" ? "warn" : "");
  const statusLabel = (p: PeriodStatus) =>
    p.status === "filed" ? `Filed ${date(p.filed, true)}` : p.status === "overdue" ? "Overdue" : p.status === "due" ? `Due ${date(p.period.due, true)}` : p.status === "open" ? "In progress" : "Upcoming";
</script>

<div class="page-head">
  <div>
    <div class="eyebrow">TTB F 5120.17 · Report of Wine Premises Operations</div>
    <h1>{report?.period.label ?? "Report"}</h1>
    {#if report}
      <div class="sub">{date(report.period.start)} – {date(report.period.end)} · due {date(report.period.due)}{status && status.status !== "filed" ? ` (${relativeDays(status.days_to_due)})` : ""} · from {report.entry_count} cellar entries</div>
    {/if}
  </div>
  <span class="spacer"></span>
  <div class="row wrap">
    {#if report && !report.filed && ended}
      <button onclick={() => (filing = true)} disabled={errors.length > 0}><Icon name="filed" /> Mark as filed</button>
    {/if}
    <button class="primary" onclick={pdf} disabled={!report || exporting}><Icon name="download" /> {exporting ? "Preparing…" : "PDF worksheet"}</button>
  </div>
</div>

{#if periods}
  <div class="periods card">
    <select bind:value={year} aria-label="Year" onchange={() => periods && router.go("report", `${year}${periods.frequency === "annual" ? "" : periods.frequency === "quarterly" ? "-Q1" : "-01"}`)}>
      {#each periods.years as y}<option value={y}>{y}</option>{/each}
    </select>
    <div class="chips">
      {#each periods.periods as p}
        <a class="chip" class:on={p.period.key === period} href={href("report", p.period.key)}>
          <span>{periods.frequency === "annual" ? p.period.key : periods.frequency === "quarterly" ? p.period.key.slice(5) : new Date(`${p.period.start}T00:00:00Z`).toLocaleDateString("en-US", { month: "short", timeZone: "UTC" })}</span>
          <small class={statusTone(p.status)}>{statusLabel(p)}</small>
        </a>
      {/each}
    </div>
    <span class="spacer"></span>
    <div class="small muted freq">
      Filing {periods.frequency}{#if periods.suggested !== periods.frequency}<span class="pill warn">peak {gal(periods.peak, { decimals: 0 })} gal allows {periods.suggested}</span>{/if}
    </div>
  </div>
{/if}

{#if report}
  <div class="banner">
    {#if report.filed}
      <div class="callout ok"><Icon name="filed" size={18} /> Filed on {date(report.filed.filed_on)}{report.filed.note ? ` · ${report.filed.note}` : ""}.</div>
    {/if}
    {#if errors.length}
      {#each errors as c}<div class="callout err"><Icon name="alert" size={18} /> {c.message}</div>{/each}
    {:else}
      <div class="callout ok"><Icon name="check" size={18} /> Balanced: line 12 equals line 32 and line 7 equals line 21 in every column, and both agree with the cellar book.</div>
    {/if}
    {#each warns as c}<div class="callout warn"><Icon name="alert" size={18} /> {c.message}</div>{/each}
    {#if report.opening_from_filing}
      <div class="callout info"><Icon name="info" size={18} /> Line 1 carries the closing balances of the report filed for {report.opening_from_filing}.</div>
    {/if}
  </div>

  <p class="hint small muted"><Icon name="search" size={16} /> Tap any number to see the cellar entries behind it.</p>

  {#each report.sections as s}
    <section class="card form-card" class:loading>
      <div class="sh">
        <h2>{s.title}</h2>
        <span class="small muted">wine gallons{report.precision === "tenths" ? ", tenths" : ""}</span>
      </div>
      <div class="scroll">
        <table class="form">
          <thead>
            <tr>
              <th class="ln">Line</th>
              <th class="desc">Description</th>
              {#each report.columns as c, i}
                <th class="col" class:unused={!usedColumns[i]}><b>({c.letter})</b><span>{c.label}</span></th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each s.lines as l}
              <tr class={l.kind}>
                <td class="ln">{l.number}</td>
                <td class="desc">
                  {#if l.kind === "write_in"}
                    {#if l.label}<em>{l.label}</em>{:else}<span class="faint">(write-in)</span>{/if}
                  {:else}{l.label}{/if}
                </td>
                {#each l.values as v, i}
                  <td class="v" class:unused={!usedColumns[i]} class:changed={changed.has(`${s.key}${l.number}-${i}`)}>
                    {#if v !== 0 && (l.drill[i] || l.kind === "subtotal" || l.kind === "total")}
                      <button class="cell" data-cell="{s.key}{l.number}-{report.columns[i].letter}" onclick={() => openCell(s.key, l.number, i)}>{units(v, report.precision)}</button>
                    {:else}
                      <span class="cellv">{units(v, report.precision)}</span>
                    {/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  {/each}

  <div class="supp">
    <section class="card pad stack">
      <h3>Juice and must <span class="faint small">(not wine; not on Part I)</span></h3>
      <div class="kv"><span>On hand at start</span><b class="num">{gal(report.juice.opening)}</b></div>
      <div class="kv"><span>Produced at crush / press</span><b class="num">{gal(report.juice.produced)}</b></div>
      <div class="kv"><span>Fermented into wine</span><b class="num">{gal(report.juice.fermented)}</b></div>
      <div class="kv"><span>Losses</span><b class="num">{gal(report.juice.losses)}</b></div>
      <div class="kv"><span>In fermenters at end</span><b class="num">{gal(report.juice.closing)}</b></div>
      {#if report.juice.in_fermenters.length}
        <div class="small muted">{report.juice.in_fermenters.map(([v, g]) => `${v} ${gal(g)} gal`).join(" · ")}</div>
      {/if}
    </section>
    <section class="card pad stack">
      <h3>Fruit crushed</h3>
      {#each report.fruit as f}
        <div class="kv"><span>{f.variety}</span><b class="num">{f.tons.toFixed(2)} t</b><span class="num muted small">{gal(f.juice)} gal</span></div>
      {:else}
        <p class="faint small">No crush entries in this period.</p>
      {/each}
    </section>
    <section class="card pad stack">
      <h3>About these numbers</h3>
      <p class="small muted">Each line sums the ledger postings of its flow for the period. Line 31 (and B20) is line 12 minus lines 13–30, as the form instructs; Gallonbook checks it against the tank-by-tank book. {report.form_revision}.</p>
    </section>
  </div>
{:else if loading}
  <div class="skeleton" style="height: 520px"></div>
{/if}

{#if cell}
  {@const c = cell}
  <Sheet title="Line {c.section}{c.line} · {c.label || 'Write-in'}" subtitle="Column ({report?.columns[c.column].letter}) {CLASS_LABEL[c.class]} · {report?.period.label}" variant="drawer" onclose={() => (cell = null)}>
    <div class="stack">
      <div class="cellhead">
        <div class="bigv num">{units(c.value, report?.precision ?? "whole") || "0"}<small>gal</small></div>
        <div class="small muted">exact ledger total {gal(c.exact, { decimals: 1 })} gal</div>
      </div>
      <p class="muted small">{c.explanation}</p>
      <div class="card srcs">
        {#each c.sources as s}
          {#if s.entry_id}
            <a class="src" href={href("log", s.entry_id)} onclick={() => (cell = null)}>
              <span class="sd small faint">{date(s.date, true)}</span>
              <span class="st"><strong>{KIND_BY_ID[s.kind]?.label ?? s.kind}</strong><span class="small muted">{s.description}</span></span>
              <b class="num">{gal(s.gallons, { decimals: 1 })}</b>
            </a>
          {:else}
            <div class="src">
              <span class="st"><strong>{s.description}</strong></span>
              <b class="num">{gal(s.gallons)}</b>
            </div>
          {/if}
        {:else}
          <div class="empty small">This line is a total of the lines above it.</div>
        {/each}
      </div>
    </div>
  </Sheet>
{/if}

{#if filing && report}
  <Sheet title="Mark {report.period.label} as filed" subtitle="Stores these values; later corrections are flagged as needing an amended report." onclose={() => (filing = false)}>
    <div class="stack">
      <label class="field">Filed on <input type="date" bind:value={filedOn} max={today()} /></label>
      <label class="field">Note <input bind:value={fileNote} placeholder="e.g. Pay.gov confirmation number" /></label>
    </div>
    {#snippet footer()}
      <button class="ghost" onclick={() => (filing = false)}>Cancel</button>
      <button class="primary" onclick={markFiled}><Icon name="filed" /> Mark as filed</button>
    {/snippet}
  </Sheet>
{/if}

<style>
  .periods {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    flex-wrap: wrap;
    margin-bottom: 14px;
  }
  .periods select {
    width: 110px;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 6px 12px;
    border-radius: 10px;
    border: 1px solid var(--rule);
    color: var(--ink);
    min-width: 66px;
    font-weight: 650;
  }
  .chip:hover {
    text-decoration: none;
    border-color: var(--ink-3);
  }
  .chip.on {
    border-color: var(--wine);
    background: var(--wine-soft);
  }
  .chip small {
    font-weight: 500;
    font-size: 0.7rem;
    color: var(--ink-3);
  }
  .chip small.ok {
    color: var(--ok);
  }
  .chip small.warn {
    color: var(--warn);
  }
  .chip small.err {
    color: var(--err);
  }
  .freq {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .banner {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 8px;
  }
  .hint {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 0 12px;
  }
  .form-card {
    margin-bottom: 18px;
    overflow: hidden;
  }
  .form-card.loading {
    opacity: 0.6;
  }
  .sh {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 16px 18px 10px;
  }
  .scroll {
    overflow-x: auto;
  }
  table.form {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
    min-width: 860px;
  }
  .form th {
    background: var(--paper-2);
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--ink-2);
    padding: 8px 8px;
    border-top: 1px solid var(--rule-2);
    border-bottom: 1px solid var(--rule-2);
    vertical-align: bottom;
  }
  .form th.col {
    width: 11%;
    text-align: right;
  }
  .form th.col b {
    display: block;
    text-transform: none;
    font-size: 0.82rem;
    color: var(--ink);
  }
  .form th.col span {
    font-weight: 500;
    text-transform: none;
    letter-spacing: 0;
  }
  .form th.ln,
  .form td.ln {
    width: 52px;
    text-align: center;
  }
  .form th.desc {
    text-align: left;
  }
  .form td {
    border-bottom: 1px solid var(--rule);
    padding: 0 8px;
    height: 40px;
  }
  .form td.ln {
    font-weight: 700;
    color: var(--ink-3);
  }
  .form td.desc {
    font-size: 0.93rem;
  }
  .form td.v {
    text-align: right;
    border-left: 1px solid var(--rule);
  }
  .unused {
    opacity: 0.55;
  }
  tr.subtotal td,
  tr.total td {
    background: var(--gold-soft);
    font-weight: 700;
    border-top: 1.5px solid var(--rule-2);
    border-bottom: 1.5px solid var(--rule-2);
  }
  tr.opening td,
  tr.closing td {
    font-weight: 650;
  }
  .cell {
    min-height: 34px;
    padding: 0 8px;
    margin-right: -8px;
    border: 1px solid transparent;
    background: transparent;
    font-weight: inherit;
    font-variant-numeric: tabular-nums;
    border-radius: 8px;
    color: var(--wine);
    text-decoration: underline dotted 1px;
    text-underline-offset: 4px;
  }
  .cell:hover {
    background: var(--wine-soft);
    border-color: var(--wine);
  }
  td.changed {
    box-shadow: inset 0 0 0 2px var(--warn);
  }
  .supp {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
  }
  @media (max-width: 1000px) {
    .supp {
      grid-template-columns: 1fr;
    }
  }
  .kv {
    display: flex;
    gap: 10px;
    align-items: baseline;
  }
  .kv span:first-child {
    flex: 1;
    color: var(--ink-2);
  }
  .cellhead {
    display: flex;
    align-items: baseline;
    gap: 14px;
    flex-wrap: wrap;
  }
  .bigv {
    font-family: var(--serif);
    font-size: 2.4rem;
    font-weight: 600;
  }
  .bigv small {
    font-size: 1rem;
    color: var(--ink-3);
    margin-left: 6px;
    font-family: var(--sans);
  }
  .srcs {
    overflow: hidden;
  }
  .src {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px 14px;
    border-bottom: 1px solid var(--rule);
    color: var(--ink);
  }
  .src:last-child {
    border-bottom: none;
  }
  a.src:hover {
    background: var(--paper-2);
    text-decoration: none;
  }
  .sd {
    width: 52px;
    flex: none;
  }
  .st {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
</style>
