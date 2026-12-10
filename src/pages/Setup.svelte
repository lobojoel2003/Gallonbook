<script lang="ts">
  import { call, isTauri } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { VESSEL_KIND_LABEL, date, gal } from "../lib/format";
  import { href } from "../lib/router.svelte";
  import type { AppInfo, Block, SyncStatus, VesselKind, VesselView, Winery } from "../lib/types";
  import Icon from "../components/Icon.svelte";
  import Sheet from "../components/Sheet.svelte";

  let { tab = "winery" }: { tab?: string } = $props();

  const TABS = [
    ["winery", "Winery"],
    ["vessels", "Vessels"],
    ["blocks", "Vineyard blocks"],
    ["sync", "Sync"],
    ["about", "About"],
  ] as const;

  let winery = $state<Winery | null>(null);
  let vessels = $state<VesselView[]>([]);
  let blocks = $state<Block[]>([]);
  let info = $state<AppInfo | null>(null);
  let sync = $state<SyncStatus | null>(null);
  let syncForm = $state({ url: "", book: "", token: "" });
  let saving = $state(false);

  let editVessel = $state<Partial<VesselView> | null>(null);
  let editBlock = $state<Partial<Block> | null>(null);
  let trace = $state<{ block: Block; lots: { id: string; code: string; bottled: boolean; percent: number; on_hand: number; bottles: number | null; created_date: string }[] } | null>(null);

  $effect(() => {
    void app.version;
    void load();
  });

  async function load() {
    try {
      const [w, v, b, i, s] = await Promise.all([
        call<{ winery: Winery }>("winery.get"),
        call<VesselView[]>("vessels.list"),
        call<Block[]>("blocks.list"),
        call<AppInfo>("app.info"),
        call<SyncStatus>("sync.status"),
      ]);
      winery = w.winery;
      vessels = v;
      blocks = b;
      info = i;
      sync = s;
      syncForm = { url: s.url, book: s.book, token: "" };
    } catch (e) {
      app.error(e);
    }
  }

  async function saveWinery(e: Event) {
    e.preventDefault();
    if (!winery) return;
    saving = true;
    try {
      await call("winery.save", winery);
      app.toast({ kind: "ok", title: "Winery details saved" });
      app.changed();
    } catch (err) {
      app.error(err, "Could not save");
    } finally {
      saving = false;
    }
  }

  async function saveVessel(e: Event) {
    e.preventDefault();
    if (!editVessel) return;
    try {
      await call("vessels.save", { ...editVessel, capacity: Number(editVessel.capacity ?? 0) });
      app.toast({ kind: "ok", title: `Vessel ${editVessel.code} saved` });
      editVessel = null;
      app.changed();
    } catch (err) {
      app.error(err, "Could not save vessel");
    }
  }

  async function saveBlock(e: Event) {
    e.preventDefault();
    if (!editBlock) return;
    try {
      const acres = editBlock.acres === null || editBlock.acres === undefined || (editBlock.acres as unknown) === "" ? null : Number(editBlock.acres);
      await call("blocks.save", { active: true, ...editBlock, acres });
      app.toast({ kind: "ok", title: `Block ${editBlock.code} saved` });
      editBlock = null;
      app.changed();
    } catch (err) {
      app.error(err, "Could not save block");
    }
  }

  async function openTrace(b: Block) {
    try {
      trace = await call("blocks.trace", { id: b.id });
    } catch (err) {
      app.error(err);
    }
  }

  async function saveSync(e: Event) {
    e.preventDefault();
    try {
      sync = await call<SyncStatus>("sync.configure", syncForm);
      syncForm.token = "";
      app.toast({ kind: "ok", title: sync.configured ? "Sync configured" : "Sync turned off" });
      await app.refreshSync();
      if (sync.configured) await app.runSync();
    } catch (err) {
      app.error(err, "Could not configure sync");
    }
  }

  const kinds: VesselKind[] = ["tank", "fermenter", "barrel", "tote", "keg", "other"];
</script>

<div class="page-head">
  <div>
    <h1>Setup</h1>
    <div class="sub">Winery details for the report header, the vessels in your cellar and the vineyard blocks you crush.</div>
  </div>
</div>

<nav class="tabs" aria-label="Setup sections">
  {#each TABS as [k, label]}
    <a class:on={tab === k} href={href("setup", k)}>{label}</a>
  {/each}
</nav>

{#if tab === "winery" && winery}
  <form class="card pad stack" onsubmit={saveWinery}>
    <div class="grid2">
      <label class="field">Operating name <input bind:value={winery.name} required /></label>
      <label class="field">Proprietor (legal entity) <input bind:value={winery.proprietor} /></label>
      <label class="field">TTB registry number <input bind:value={winery.registry_number} placeholder="BW-CA-12345" /></label>
      <label class="field">EIN <input bind:value={winery.ein} placeholder="12-3456789" /></label>
    </div>
    <div class="grid3">
      <label class="field">Street <input bind:value={winery.address.street} /></label>
      <label class="field">City <input bind:value={winery.address.city} /></label>
      <div class="grid2">
        <label class="field">State <input bind:value={winery.address.state} maxlength="2" /></label>
        <label class="field">ZIP <input bind:value={winery.address.zip} /></label>
      </div>
    </div>
    <div class="grid3">
      <label class="field">
        Report frequency
        <select bind:value={winery.report_frequency}>
          <option value="annual">Annual (up to 20,000 gal on hand)</option>
          <option value="quarterly">Quarterly (up to 60,000 gal)</option>
          <option value="monthly">Monthly</option>
        </select>
      </label>
      <label class="field">
        Report precision
        <select bind:value={winery.precision}>
          <option value="whole">Whole gallons</option>
          <option value="tenths">Tenths of a gallon</option>
        </select>
      </label>
      <label class="field">
        Loss alert
        <span class="input-unit"><input type="number" min="0" max="100" step="0.1" bind:value={winery.loss_alert_percent} /><span>%</span></span>
        <span class="hint">Flag transfers that lose more than this</span>
      </label>
    </div>
    <div class="grid2">
      <label class="field">Signer <input bind:value={winery.signer} placeholder="Name, title" /></label>
      <label class="field">Email <input type="email" bind:value={winery.email} /></label>
    </div>
    <div class="row"><span class="spacer"></span><button class="primary" disabled={saving}><Icon name="check" /> Save</button></div>
  </form>
{:else if tab === "vessels"}
  <div class="row bar">
    <span class="muted">{vessels.length} vessels · {gal(vessels.reduce((s, v) => s + v.capacity, 0), { decimals: 0 })} gal capacity</span>
    <span class="spacer"></span>
    <button class="primary" onclick={() => (editVessel = { code: "", name: "", kind: "tank", capacity: 0, location: "", active: true })}><Icon name="plus" /> Add vessel</button>
  </div>
  <div class="card">
    <table class="data">
      <thead><tr><th>Code</th><th>Kind</th><th>Name</th><th>Location</th><th class="r">Capacity</th><th class="r">Now</th><th></th></tr></thead>
      <tbody>
        {#each vessels as v (v.id)}
          <tr class="clickable" onclick={() => (editVessel = { ...v })}>
            <td><b>{v.code}</b>{#if !v.active} <span class="pill">inactive</span>{/if}</td>
            <td>{VESSEL_KIND_LABEL[v.kind]}</td>
            <td class="muted">{v.name}</td>
            <td class="muted">{v.location}</td>
            <td class="r">{gal(v.capacity, { decimals: 0 })}</td>
            <td class="r">{v.total ? gal(v.total) : ""}</td>
            <td class="r"><Icon name="chevron" size={16} /></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{:else if tab === "blocks"}
  <div class="row bar">
    <span class="muted">Blocks carry the variety, AVA and county used for lot history and label checks.</span>
    <span class="spacer"></span>
    <button class="primary" onclick={() => (editBlock = { code: "", vineyard: "", variety: "", ava: "", county: "", state: "", acres: null, grower: "", active: true })}><Icon name="plus" /> Add block</button>
  </div>
  <div class="card">
    <table class="data">
      <thead><tr><th>Block</th><th>Vineyard</th><th>Variety</th><th>AVA</th><th>County</th><th class="r">Acres</th><th></th></tr></thead>
      <tbody>
        {#each blocks as b (b.id)}
          <tr>
            <td><b>{b.code}</b>{#if b.grower} <span class="pill">purchased</span>{/if}</td>
            <td>{b.vineyard}</td>
            <td>{b.variety}</td>
            <td class="muted">{b.ava}</td>
            <td class="muted">{b.county}{b.state ? `, ${b.state}` : ""}</td>
            <td class="r">{b.acres ?? ""}</td>
            <td class="r">
              <button class="small ghost" onclick={() => openTrace(b)}>Trace</button>
              <button class="small ghost" onclick={() => (editBlock = { ...b })}>Edit</button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="7" class="empty">No blocks yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{:else if tab === "sync"}
  <div class="grid2 top">
    <form class="card pad stack" onsubmit={saveSync}>
      <h2>Self-hosted sync</h2>
      <p class="small muted">Point every device at the same <code>gallonbook-sync</code> server and book id to share one cellar log. Works offline; changes go up and come down whenever you sync. Leave the URL empty to turn sync off.</p>
      <label class="field">Server URL <input bind:value={syncForm.url} placeholder="https://sync.example.org" /></label>
      <label class="field">Book id <input bind:value={syncForm.book} placeholder="juniper-ridge" /></label>
      <label class="field">Token <input type="password" bind:value={syncForm.token} placeholder={sync?.has_token ? "saved — enter to replace" : "from gallonbook-sync token create"} autocomplete="off" /></label>
      <div class="row"><span class="spacer"></span><button class="primary"><Icon name="check" /> Save</button></div>
    </form>
    <div class="card pad stack">
      <h2>Status</h2>
      {#if sync?.configured}
        <div class="kv"><span>Server</span><b>{sync.url}</b></div>
        <div class="kv"><span>Book</span><b>{sync.book}</b></div>
        <div class="kv"><span>Last sync</span><b>{sync.last_sync ? new Date(sync.last_sync).toLocaleString() : "never"}</b></div>
        <div class="kv"><span>Waiting to send</span><b>{sync.pending} changes</b></div>
        {#if sync.last_error}<div class="callout err small"><Icon name="alert" size={18} /> {sync.last_error}</div>{/if}
        <button onclick={() => app.runSync()} disabled={app.syncing}><Icon name="sync" /> {app.syncing ? "Syncing…" : "Sync now"}</button>
      {:else}
        <p class="muted">Sync is off. This book lives only on this device{info?.path ? ` at ${info.path}` : ""}.</p>
      {/if}
    </div>
  </div>
{:else if tab === "about" && info}
  <div class="card pad stack about">
    <div class="row">
      <img src="/favicon.svg" alt="" width="56" height="56" />
      <div>
        <h2>Gallonbook {info.build.version}</h2>
        <div class="muted small">Build {info.build.build} · {info.build.commit} · {info.build.date} · {info.build.channel}</div>
      </div>
    </div>
    <div class="kv"><span>Running as</span><b>{isTauri() ? "Desktop app" : "Web (gallonbook serve)"}</b></div>
    <div class="kv"><span>Book file</span><b class="mono">{info.path ?? "in memory"}</b></div>
    <div class="kv"><span>Device id</span><b class="mono">{info.device_id}</b></div>
    <div class="kv"><span>Events</span><b>{info.events.toLocaleString()} ({info.unpushed} not yet synced)</b></div>
    <p class="small muted">
      Gallonbook is free software under the GNU GPL v3 or later; the sync server is under the GNU AGPL v3 or later.
      The PDF is a worksheet that mirrors Form 5120.17 Part I line by line. It is not an official TTB form, and the person who signs the report is responsible for it.
    </p>
    <a class="btn small" href="https://github.com/lobojoel2003/Gallonbook" target="_blank" rel="noreferrer">Source code and documentation</a>
  </div>
{/if}

{#if editVessel}
  <Sheet title={editVessel.id ? `Edit ${editVessel.code}` : "Add vessel"} onclose={() => (editVessel = null)}>
    <form id="vessel-form" class="stack" onsubmit={saveVessel}>
      <div class="grid2">
        <label class="field">Code <input bind:value={editVessel.code} required placeholder="T9" /></label>
        <label class="field">Kind <select bind:value={editVessel.kind}>{#each kinds as k}<option value={k}>{VESSEL_KIND_LABEL[k]}</option>{/each}</select></label>
        <label class="field">Capacity <span class="input-unit"><input type="number" min="0" step="0.1" bind:value={editVessel.capacity} required /><span>gal</span></span></label>
        <label class="field">Location <input bind:value={editVessel.location} /></label>
      </div>
      <label class="field">Description <input bind:value={editVessel.name} placeholder="e.g. Jacketed stainless" /></label>
      <label class="check"><input type="checkbox" bind:checked={editVessel.active} /> Active</label>
    </form>
    {#snippet footer()}
      <button class="ghost" onclick={() => (editVessel = null)}>Cancel</button>
      <button class="primary" type="submit" form="vessel-form"><Icon name="check" /> Save vessel</button>
    {/snippet}
  </Sheet>
{/if}

{#if editBlock}
  <Sheet title={editBlock.id ? `Edit ${editBlock.code}` : "Add vineyard block"} onclose={() => (editBlock = null)}>
    <form id="block-form" class="stack" onsubmit={saveBlock}>
      <div class="grid2">
        <label class="field">Block code <input bind:value={editBlock.code} required placeholder="HR-4" /></label>
        <label class="field">Vineyard <input bind:value={editBlock.vineyard} required /></label>
        <label class="field">Variety <input bind:value={editBlock.variety} required placeholder="Cabernet Sauvignon" /></label>
        <label class="field">AVA <input bind:value={editBlock.ava} placeholder="Alexander Valley" /></label>
        <label class="field">County <input bind:value={editBlock.county} /></label>
        <label class="field">State <input bind:value={editBlock.state} /></label>
        <label class="field">Acres <input type="number" step="0.01" min="0" bind:value={editBlock.acres} /></label>
        <label class="field">Grower <span class="hint">empty for estate fruit</span><input bind:value={editBlock.grower} /></label>
      </div>
    </form>
    {#snippet footer()}
      <button class="ghost" onclick={() => (editBlock = null)}>Cancel</button>
      <button class="primary" type="submit" form="block-form"><Icon name="check" /> Save block</button>
    {/snippet}
  </Sheet>
{/if}

{#if trace}
  <Sheet title="Where {trace.block.code} went" subtitle="{trace.block.variety} · {trace.block.vineyard} — every lot and bottling that contains fruit from this block" variant="drawer" onclose={() => (trace = null)}>
    <div class="card">
      {#each trace.lots as l}
        <a class="trow" href={href("lots", l.id)} onclick={() => (trace = null)}>
          <span><b>{l.code}</b> {#if l.bottled}<span class="pill">bottled</span>{/if}<br /><span class="small muted">{date(l.created_date)}</span></span>
          <span class="spacer"></span>
          <span class="r"><b class="num">{l.percent.toFixed(1)}%</b><br /><span class="small muted num">{l.bottles !== null ? `${l.bottles.toLocaleString()} btl on hand` : `${gal(l.on_hand)} gal on hand`}</span></span>
        </a>
      {:else}
        <div class="empty small">No lots contain this block yet.</div>
      {/each}
    </div>
    <p class="small muted">Use this for recalls: these are every lot that would need to be checked if fruit from this block was affected.</p>
  </Sheet>
{/if}

<style>
  .tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--rule-2);
    margin-bottom: 18px;
    overflow-x: auto;
  }
  .tabs a {
    padding: 12px 16px;
    color: var(--ink-2);
    font-weight: 600;
    border-bottom: 3px solid transparent;
    margin-bottom: -1px;
    white-space: nowrap;
  }
  .tabs a.on {
    color: var(--wine);
    border-bottom-color: var(--wine);
  }
  .tabs a:hover {
    text-decoration: none;
    color: var(--ink);
  }
  .bar {
    margin-bottom: 12px;
  }
  .top {
    align-items: start;
  }
  .kv {
    display: flex;
    gap: 12px;
    align-items: baseline;
  }
  .kv span {
    color: var(--ink-2);
    min-width: 140px;
  }
  .kv b {
    word-break: break-all;
  }
  .about {
    max-width: 760px;
  }
  .trow {
    display: flex;
    gap: 12px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--rule);
    color: var(--ink);
  }
  .trow:hover {
    background: var(--paper-2);
    text-decoration: none;
  }
  .r {
    text-align: right;
  }
</style>
