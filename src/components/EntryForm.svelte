<script lang="ts">
  // One form for every cellar operation, with a live preview of what the
  // entry will post: losses and gains show up before you save.
  import { onMount, untrack } from "svelte";
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { CLASS_LABEL, CLASS_LETTER, bottlesToGallons, gal, pct, today } from "../lib/format";
  import { BOTTLE_SIZES, KIND_BY_ID, REMOVAL_REASONS, suggestLotCode } from "../lib/kinds";
  import type { Block, LotView, RecordResult, TaxClass, VesselView, Winery } from "../lib/types";
  import ClassBadge from "./ClassBadge.svelte";
  import Icon from "./Icon.svelte";
  import Sheet from "./Sheet.svelte";
  import VesselPicker from "./VesselPicker.svelte";

  let { kind, preset = {} }: { kind: string; preset?: Record<string, unknown> } = $props();
  // The sheet is re-created for each entry, so the preset is read once.
  const initial = untrack(() => preset);

  const info = $derived(KIND_BY_ID[kind]);
  let vessels = $state<VesselView[]>([]);
  let blocks = $state<Block[]>([]);
  let lots = $state<LotView[]>([]);
  let winery = $state<Winery | null>(null);
  let loaded = $state(false);
  let saving = $state(false);
  let error = $state("");

  const AUTHOR_KEY = "gallonbook.author";
  type N = number | null;

  let f = $state({
    date: today(),
    author: (typeof localStorage !== "undefined" && localStorage.getItem(AUTHOR_KEY)) || "",
    note: "",
    vessel_id: (initial.vessel_id as string) ?? "",
    // transfers
    empty: true,
    gallons_out: null as N,
    dests: [{ vessel_id: "", gallons: null as N }],
    // crush
    blocks: [{ block_id: "", tons: null as N }],
    gallons: null as N,
    lot_code: "",
    vintage: new Date().getFullYear() as N,
    // ferment
    wine_gallons: null as N,
    abv: null as N,
    class: "" as "" | TaxClass,
    // blend
    sources: [{ vessel_id: "", all: true, gallons: null as N }],
    gallons_after: null as N,
    new_lot: true,
    // treatment
    treatment: "sweetening",
    class_after: "" as "" | TaxClass,
    material_name: "",
    material_qty: null as N,
    material_unit: "gal",
    // gauge
    measured: null as N,
    inventory: false,
    // bottle
    bottle_ml: 750,
    by_cases: true,
    cases: null as N,
    bottles: null as N,
    draw_all: true,
    bulk_gallons: null as N,
    // lots
    lot_id: (initial.lot_id as string) ?? "",
    counted: null as N,
    // removal / receipt / write-in
    source: "bottled" as "bulk" | "bottled",
    reason: "taxpaid",
    target: "bulk" as "bulk" | "bottled",
    receipt_reason: "in_bond",
    receipt_existing: false,
    from_name: "",
    receipt_class: "not_over_16" as TaxClass,
    section: "A" as "A" | "B",
    increase: false,
    label: "",
  });
  let autoCode = true;

  onMount(async () => {
    try {
      const [v, b, l, w] = await Promise.all([
        call<VesselView[]>("vessels.list"),
        call<Block[]>("blocks.list"),
        call<LotView[]>("lots.list"),
        call<{ winery: Winery }>("winery.get"),
      ]);
      vessels = v;
      blocks = b.filter((x) => x.active);
      lots = l;
      winery = w.winery;
      if (kind === "removal" && initial.vessel_id) f.source = "bulk";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loaded = true;
    }
  });

  const vessel = $derived(vessels.find((v) => v.id === f.vessel_id));
  const lotCodes = $derived(new Set(lots.map((l) => l.code.toLowerCase())));
  const bottledLots = $derived(lots.filter((l) => l.bottled));
  const bottledOnHand = $derived(bottledLots.filter((l) => (l.bottled_gallons ?? 0) > 0));
  const lot = $derived(lots.find((l) => l.id === f.lot_id));
  const n = (v: N) => (typeof v === "number" && Number.isFinite(v) ? v : 0);
  const bottleCount = $derived(f.by_cases ? n(f.cases) * 12 : n(f.bottles));
  const vesselTotal = (id: string) => vessels.find((v) => v.id === id)?.total ?? 0;
  const vesselCode = (id: string) => vessels.find((v) => v.id === id)?.code ?? "";
  const alertPct = $derived(winery?.loss_alert_percent ?? 2);

  // Crush: suggest a lot code from the first block's variety.
  $effect(() => {
    if (kind !== "crush" || !autoCode) return;
    const b = blocks.find((x) => x.id === f.blocks[0]?.block_id);
    if (b) f.lot_code = suggestLotCode(n(f.vintage) || new Date().getFullYear(), b.variety, lotCodes);
  });
  // Bottle: suggest `<lot>-B`.
  $effect(() => {
    if (kind !== "bottle" || !autoCode) return;
    const code = vessel?.contents[0]?.lot_code;
    if (!code) return;
    let c = `${code}-B`;
    for (let i = 2; lotCodes.has(c.toLowerCase()) && i < 50; i++) c = `${code}-B${i}`;
    f.lot_code = c;
  });

  function classForAbv(abv: number): TaxClass | null {
    if (abv <= 16) return "not_over_16";
    if (abv <= 21) return "over_16_to_21";
    if (abv <= 24) return "over_21_to_24";
    return null;
  }

  interface Preview {
    lines: { label: string; value: string; tone?: "ok" | "warn" | "err" }[];
    loss?: number;
    lossPct?: number;
  }

  function lossLine(out: number, arrived: number, p: Preview) {
    const loss = out - arrived;
    const lp = out > 0 ? (loss / out) * 100 : 0;
    p.loss = loss;
    p.lossPct = lp;
    if (Math.abs(loss) < 0.0005) p.lines.push({ label: "Loss", value: "none", tone: "ok" });
    else if (loss > 0)
      p.lines.push({ label: "Loss (line A29)", value: `${gal(loss)} gal · ${pct(lp)}`, tone: lp > alertPct ? "warn" : undefined });
    else p.lines.push({ label: "Gain (line A9)", value: `${gal(-loss)} gal`, tone: "warn" });
  }

  const preview = $derived.by((): Preview => {
    const p: Preview = { lines: [] };
    switch (kind) {
      case "crush": {
        const tons = f.blocks.reduce((s, b) => s + n(b.tons), 0);
        p.lines.push({ label: "Fruit", value: `${tons.toFixed(2)} tons` });
        if (tons > 0 && n(f.gallons) > 0) p.lines.push({ label: "Yield", value: `${gal(n(f.gallons) / tons)} gal/ton` });
        p.lines.push({ label: "Reported", value: "Juice is not wine yet; it reaches the form at fermentation" });
        break;
      }
      case "press":
      case "rack": {
        const out = f.empty ? (vessel?.total ?? 0) : n(f.gallons_out);
        const arrived = f.dests.reduce((s, d) => s + n(d.gallons), 0);
        p.lines.push({ label: "Out of " + (vessel?.code ?? "source"), value: `${gal(out)} gal` });
        p.lines.push({ label: "Arrived", value: `${gal(arrived)} gal` });
        if (out > 0 && arrived > 0) lossLine(out, arrived, p);
        break;
      }
      case "ferment_complete": {
        const juice = vessel?.total ?? 0;
        const cls = f.class || (f.abv !== null ? classForAbv(n(f.abv)) : null);
        p.lines.push({ label: "Juice", value: `${gal(juice)} gal` });
        if (cls) p.lines.push({ label: "Tax class", value: `(${CLASS_LETTER[cls]}) ${CLASS_LABEL[cls]}` });
        else if (f.abv !== null) p.lines.push({ label: "Tax class", value: "above 24% is not wine", tone: "err" });
        if (n(f.wine_gallons) > 0) p.lines.push({ label: "Line A2, produced by fermentation", value: `${gal(n(f.wine_gallons))} gal` });
        break;
      }
      case "blend": {
        const fromSources = f.sources.reduce((s, x) => s + (x.all ? vesselTotal(x.vessel_id) : n(x.gallons)), 0);
        const existing = vessel?.total ?? 0;
        const totalIn = fromSources + (f.new_lot ? existing : 0);
        p.lines.push({ label: "From sources", value: `${gal(fromSources)} gal` });
        if (existing > 0) p.lines.push({ label: `Already in ${vessel?.code}`, value: `${gal(existing)} gal` });
        if (n(f.gallons_after) > 0) {
          if (f.new_lot) lossLine(totalIn, n(f.gallons_after), p);
          else lossLine(fromSources, n(f.gallons_after) - existing, p);
        }
        const classes = new Set(
          f.sources.map((s) => vessels.find((v) => v.id === s.vessel_id)?.contents[0]?.class).filter(Boolean),
        );
        if (classes.size > 1) p.lines.push({ label: "Tax classes differ", value: "lines A5 and A20 will be used", tone: "warn" });
        break;
      }
      case "treatment": {
        const before = vessel?.total ?? 0;
        p.lines.push({ label: "Before", value: `${gal(before)} gal` });
        if (n(f.gallons_after) > 0) p.lines.push({ label: "After", value: `${gal(n(f.gallons_after))} gal (${gal(n(f.gallons_after) - before, { sign: true })})` });
        break;
      }
      case "gauge": {
        const book = vessel?.total ?? 0;
        p.lines.push({ label: "Book", value: `${gal(book)} gal` });
        if (f.measured !== null) {
          const v = n(f.measured) - book;
          const line = v > 0 ? "A9 inventory gains" : f.inventory ? "A30 inventory losses" : "A29 losses";
          p.lines.push({
            label: "Variance",
            value: Math.abs(v) < 0.0005 ? "none — tank reconciles" : `${gal(v, { sign: true })} gal → ${line}`,
            tone: Math.abs(v) < 0.0005 ? "ok" : book > 0 && Math.abs(v / book) * 100 > alertPct ? "warn" : undefined,
          });
        }
        break;
      }
      case "bottle": {
        const bulk = f.draw_all ? (vessel?.total ?? 0) : n(f.bulk_gallons);
        const bottled = bottlesToGallons(bottleCount, f.bottle_ml);
        p.lines.push({ label: "Bulk drawn (A13 + losses)", value: `${gal(bulk)} gal` });
        p.lines.push({ label: "Bottled (A13 → B2)", value: `${gal(bottled)} gal · ${bottleCount.toLocaleString()} bottles` });
        if (bulk > 0 && bottled > 0) lossLine(bulk, bottled, p);
        break;
      }
      case "bottled_count": {
        if (lot && lot.bottle_ml) {
          const book = lot.bottles ?? 0;
          p.lines.push({ label: "Book", value: `${book.toLocaleString()} bottles` });
          if (f.counted !== null) {
            const d = n(f.counted) - book;
            p.lines.push({
              label: "Difference",
              value: d === 0 ? "none" : `${d > 0 ? "+" : ""}${d} bottles → ${d < 0 ? "B19 inventory shortage" : "B write-in"}`,
              tone: d === 0 ? "ok" : "warn",
            });
          }
        }
        break;
      }
      case "removal": {
        const r = REMOVAL_REASONS.find((x) => x.id === f.reason);
        const line = f.source === "bulk" ? r?.bulk : r?.bottled;
        p.lines.push({ label: "Form line", value: line ?? "write-in (no standard line)", tone: line ? undefined : "warn" });
        if (f.source === "bottled" && lot?.bottle_ml)
          p.lines.push({ label: "Volume", value: `${gal(bottlesToGallons(bottleCount, lot.bottle_ml))} gal` });
        break;
      }
      case "dump":
        if (lot?.bottle_ml) p.lines.push({ label: "B10 → A8", value: `${gal(bottlesToGallons(n(f.bottles), lot.bottle_ml))} gal` });
        break;
    }
    return p;
  });

  function addDest() {
    f.dests = [...f.dests, { vessel_id: "", gallons: null }];
  }
  function splitEvenly() {
    const out = f.empty ? (vessel?.total ?? 0) : n(f.gallons_out);
    const k = f.dests.filter((d) => d.vessel_id).length || f.dests.length;
    if (k === 0 || out <= 0) return;
    f.dests = f.dests.map((d) => ({ ...d, gallons: Math.floor((out / k) * 10) / 10 }));
  }

  function payload(): Record<string, unknown> {
    const common = { kind, date: f.date, note: f.note, author: f.author };
    switch (kind) {
      case "crush":
        return {
          ...common,
          vessel_id: f.vessel_id,
          gallons: n(f.gallons),
          lot_code: f.lot_code,
          vintage: f.vintage ?? undefined,
          blocks: f.blocks.filter((b) => b.block_id).map((b) => ({ block_id: b.block_id, tons: n(b.tons) })),
        };
      case "press":
      case "rack":
        return {
          ...common,
          from_vessel_id: f.vessel_id,
          gallons_out: f.empty ? undefined : n(f.gallons_out),
          to: f.dests.filter((d) => d.vessel_id).map((d) => ({ vessel_id: d.vessel_id, gallons: n(d.gallons) })),
        };
      case "ferment_complete":
        return {
          ...common,
          vessel_id: f.vessel_id,
          wine_gallons: n(f.wine_gallons),
          abv: f.abv ?? undefined,
          class: f.class || undefined,
        };
      case "blend":
        return {
          ...common,
          to_vessel_id: f.vessel_id,
          sources: f.sources
            .filter((s) => s.vessel_id)
            .map((s) => ({ vessel_id: s.vessel_id, gallons: s.all ? undefined : n(s.gallons) })),
          gallons_after: n(f.gallons_after),
          lot_code: f.new_lot ? f.lot_code : undefined,
          class: f.class || undefined,
        };
      case "treatment":
        return {
          ...common,
          treatment: f.treatment,
          vessel_id: f.vessel_id,
          gallons_after: n(f.gallons_after),
          class_after: f.class_after || undefined,
          material: f.material_name ? { name: f.material_name, quantity: n(f.material_qty), unit: f.material_unit } : undefined,
        };
      case "gauge":
        return { ...common, vessel_id: f.vessel_id, measured_gallons: n(f.measured), inventory: f.inventory };
      case "bottle":
        return {
          ...common,
          vessel_id: f.vessel_id,
          bulk_gallons: f.draw_all ? undefined : n(f.bulk_gallons),
          bottle_ml: f.bottle_ml,
          bottles: bottleCount,
          lot_code: f.lot_code,
        };
      case "bottled_count":
        return { ...common, lot_id: f.lot_id, counted_bottles: n(f.counted) };
      case "dump":
        return { ...common, lot_id: f.lot_id, bottles: n(f.bottles), to_vessel_id: f.vessel_id };
      case "removal":
        return f.source === "bulk"
          ? { ...common, vessel_id: f.vessel_id, reason: f.reason, gallons: n(f.gallons) }
          : { ...common, lot_id: f.lot_id, reason: f.reason, bottles: bottleCount };
      case "receipt":
        if (f.target === "bulk")
          return {
            ...common,
            vessel_id: f.vessel_id,
            lot_code: f.lot_code,
            class: f.receipt_class,
            reason: "in_bond",
            gallons: n(f.gallons),
            from_name: f.from_name,
          };
        return {
          ...common,
          lot_id: f.receipt_existing ? f.lot_id : undefined,
          lot_code: f.receipt_existing ? undefined : f.lot_code,
          class: f.receipt_existing ? undefined : f.receipt_class,
          reason: f.receipt_reason,
          bottles: bottleCount,
          bottle_ml: f.receipt_existing ? undefined : f.bottle_ml,
          from_name: f.from_name,
        };
      case "write_in":
        return {
          ...common,
          section: f.section,
          increase: f.increase,
          label: f.label,
          vessel_id: f.section === "A" ? f.vessel_id : undefined,
          lot_id: f.section === "B" ? f.lot_id : undefined,
          gallons: n(f.gallons),
        };
    }
    return common;
  }

  async function submit(e: Event) {
    e.preventDefault();
    error = "";
    saving = true;
    try {
      if (f.author) localStorage.setItem(AUTHOR_KEY, f.author);
      const r = await call<RecordResult>("entries.record", payload());
      const lines: string[] = [...r.warnings];
      let body = r.summary;
      if (r.variance > 0.0005) body += ` · loss ${gal(r.variance)} gal (${pct(r.variance_percent)})`;
      else if (r.variance < -0.0005) body += ` · gain ${gal(-r.variance)} gal`;
      app.toast(
        {
          kind: r.warnings.length ? "warn" : "ok",
          title: `${info?.label ?? "Entry"} saved`,
          body,
          lines,
          action: { label: "View entry", href: `#/log/${r.entry.id}` },
        },
        r.warnings.length ? 12000 : 7000,
      );
      app.sheet = null;
      app.changed();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      saving = false;
    }
  }

  const filterFor = $derived.by((): "any" | "filled" | "empty" | "juice" | "wine" => {
    switch (kind) {
      case "crush":
        return "empty";
      case "ferment_complete":
        return "juice";
      case "bottle":
        return "wine";
      case "blend":
      case "receipt":
      case "dump":
        return "any";
      default:
        return "filled";
    }
  });
  const destOptions = $derived(vessels.filter((v) => v.active && v.id !== f.vessel_id));
  const sourceOptions = $derived(vessels.filter((v) => v.active && v.total > 0 && v.id !== f.vessel_id));
  function optionLabel(v: VesselView) {
    return v.contents.length
      ? `${v.code} · ${v.contents.map((c) => c.lot_code).join("+")} · ${gal(v.total)} gal`
      : `${v.code} · empty · ${gal(v.capacity)} cap`;
  }
</script>

<Sheet title={info?.label ?? kind} subtitle={info?.desc} onclose={() => (app.sheet = null)} wide>
  {#if !loaded}
    <div class="skeleton" style="height: 220px"></div>
  {:else}
    <form id="entry-form" class="form" onsubmit={submit}>
      <div class="main">
        {#if kind === "crush"}
          <div class="stack">
            <div class="eyebrow">Fruit</div>
            {#each f.blocks as b, i}
              <div class="row">
                <label class="field grow">
                  Vineyard block
                  <select bind:value={b.block_id} required={i === 0} aria-label="Block {i + 1}">
                    <option value="">Choose a block…</option>
                    {#each blocks as bl}
                      <option value={bl.id}>{bl.code} · {bl.variety} · {bl.vineyard}</option>
                    {/each}
                  </select>
                </label>
                <label class="field w140">
                  Tons
                  <input type="number" step="0.01" min="0" bind:value={b.tons} required={i === 0} />
                </label>
                {#if f.blocks.length > 1}
                  <button type="button" class="ghost rm" aria-label="Remove block" onclick={() => (f.blocks = f.blocks.filter((_, j) => j !== i))}><Icon name="close" /></button>
                {/if}
              </div>
            {/each}
            <button type="button" class="small add" onclick={() => (f.blocks = [...f.blocks, { block_id: "", tons: null }])}><Icon name="plus" size={18} /> Another block</button>
            <VesselPicker {vessels} bind:value={f.vessel_id} filter={filterFor} label="Into vessel" />
            <div class="grid3">
              <label class="field">Juice / must <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons} required /><span>gal</span></span></label>
              <label class="field">Lot code <input bind:value={f.lot_code} oninput={() => (autoCode = false)} required /></label>
              <label class="field">Vintage <input type="number" bind:value={f.vintage} min="1900" max="2100" /></label>
            </div>
          </div>
        {:else if kind === "press" || kind === "rack"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="filled" label="From vessel" />
            <div class="row wrap">
              <label class="check"><input type="checkbox" bind:checked={f.empty} /> Empty the vessel ({gal(vessel?.total ?? 0)} gal)</label>
              {#if !f.empty}
                <label class="field w180">Gallons out <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons_out} required /><span>gal</span></span></label>
              {/if}
            </div>
            <div class="eyebrow">Into</div>
            {#each f.dests as d, i}
              <div class="row">
                <label class="field grow">
                  Destination {f.dests.length > 1 ? i + 1 : ""}
                  <select bind:value={d.vessel_id} required={i === 0}>
                    <option value="">Choose a vessel…</option>
                    {#each destOptions as v}<option value={v.id}>{optionLabel(v)}</option>{/each}
                  </select>
                </label>
                <label class="field w160">Arrived <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={d.gallons} required={i === 0} /><span>gal</span></span></label>
                {#if f.dests.length > 1}
                  <button type="button" class="ghost rm" aria-label="Remove destination" onclick={() => (f.dests = f.dests.filter((_, j) => j !== i))}><Icon name="close" /></button>
                {/if}
              </div>
            {/each}
            <div class="row">
              <button type="button" class="small" onclick={addDest}><Icon name="plus" size={18} /> Destination</button>
              {#if f.dests.length > 1}<button type="button" class="small ghost" onclick={splitEvenly}>Split evenly</button>{/if}
            </div>
          </div>
        {:else if kind === "ferment_complete"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="juice" label="Fermenter" />
            <div class="grid3">
              <label class="field">Wine volume <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.wine_gallons} required /><span>gal</span></span></label>
              <label class="field">Alcohol <span class="input-unit"><input type="number" step="0.1" min="0" max="30" bind:value={f.abv} /><span>% vol</span></span></label>
              <label class="field">
                Tax class
                <select bind:value={f.class}>
                  <option value="">From alcohol (still wine)</option>
                  <option value="sparkling">(e) Sparkling (bottle/tank fermented)</option>
                  <option value="artificially_carbonated">(d) Artificially carbonated</option>
                  <option value="hard_cider">(f) Hard cider</option>
                  <option value="not_over_16">(a) Not over 16%</option>
                  <option value="over_16_to_21">(b) Over 16 to 21%</option>
                  <option value="over_21_to_24">(c) Over 21 to 24%</option>
                </select>
              </label>
            </div>
          </div>
        {:else if kind === "blend"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="any" label="Destination vessel" />
            <div class="eyebrow">Sources</div>
            {#each f.sources as s, i}
              <div class="row wrap">
                <label class="field grow">
                  Source {i + 1}
                  <select bind:value={s.vessel_id} required={i === 0}>
                    <option value="">Choose a vessel…</option>
                    {#each sourceOptions as v}<option value={v.id}>{optionLabel(v)}</option>{/each}
                  </select>
                </label>
                <label class="check"><input type="checkbox" bind:checked={s.all} /> all</label>
                {#if !s.all}
                  <label class="field w140">Gallons <input type="number" step="0.1" min="0" bind:value={s.gallons} required /></label>
                {/if}
                {#if f.sources.length > 1}
                  <button type="button" class="ghost rm" aria-label="Remove source" onclick={() => (f.sources = f.sources.filter((_, j) => j !== i))}><Icon name="close" /></button>
                {/if}
              </div>
            {/each}
            <button type="button" class="small add" onclick={() => (f.sources = [...f.sources, { vessel_id: "", all: true, gallons: null }])}><Icon name="plus" size={18} /> Source</button>
            <div class="row wrap">
              <label class="check"><input type="checkbox" bind:checked={f.new_lot} /> Make a new lot</label>
              {#if !f.new_lot && vessel?.contents[0]}
                <span class="muted small">Sources fold into lot <b>{vessel.contents[0].lot_code}</b> (topping)</span>
              {/if}
            </div>
            <div class="grid3">
              {#if f.new_lot}
                <label class="field">New lot code <input bind:value={f.lot_code} required /></label>
                <label class="field">
                  Tax class of blend
                  <select bind:value={f.class}>
                    <option value="">Same as sources</option>
                    {#each ["not_over_16", "over_16_to_21", "over_21_to_24", "artificially_carbonated", "sparkling", "hard_cider"] as c}
                      <option value={c}>({CLASS_LETTER[c as TaxClass]}) {CLASS_LABEL[c as TaxClass]}</option>
                    {/each}
                  </select>
                </label>
              {/if}
              <label class="field">Volume in {vessel?.code ?? "destination"} after <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons_after} required /><span>gal</span></span></label>
            </div>
          </div>
        {:else if kind === "treatment"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="filled" />
            <div class="grid3">
              <label class="field">
                Treatment
                <select bind:value={f.treatment}>
                  <option value="sweetening">Sweetening (A3 / A18)</option>
                  <option value="wine_spirits">Addition of wine spirits (A4 / A19)</option>
                  <option value="amelioration">Amelioration (A6 / A21)</option>
                  <option value="effervescent">Made effervescent (A2 / A22)</option>
                </select>
              </label>
              <label class="field">Volume after <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons_after} required /><span>gal</span></span></label>
              <label class="field">
                Tax class after
                <select bind:value={f.class_after}>
                  <option value="">Unchanged</option>
                  {#each ["not_over_16", "over_16_to_21", "over_21_to_24", "artificially_carbonated", "sparkling", "hard_cider"] as c}
                    <option value={c}>({CLASS_LETTER[c as TaxClass]}) {CLASS_LABEL[c as TaxClass]}</option>
                  {/each}
                </select>
              </label>
            </div>
            <div class="grid3">
              <label class="field">Material <input bind:value={f.material_name} placeholder="e.g. Wine spirits 190°" /></label>
              <label class="field">Quantity <input type="number" step="0.01" bind:value={f.material_qty} /></label>
              <label class="field">Unit <input bind:value={f.material_unit} /></label>
            </div>
          </div>
        {:else if kind === "gauge"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="filled" />
            <div class="grid2">
              <label class="field">Measured volume <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.measured} required /><span>gal</span></span></label>
              <label class="check"><input type="checkbox" bind:checked={f.inventory} /> Physical inventory (losses go to line A30)</label>
            </div>
          </div>
        {:else if kind === "bottle"}
          <div class="stack">
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="wine" label="From vessel" />
            <div class="row wrap">
              <label class="check"><input type="checkbox" bind:checked={f.draw_all} /> Empty the vessel ({gal(vessel?.total ?? 0)} gal)</label>
              {#if !f.draw_all}
                <label class="field w180">Bulk drawn <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.bulk_gallons} required /><span>gal</span></span></label>
              {/if}
            </div>
            {@render bottleFields()}
            <label class="field">Bottled lot code <input bind:value={f.lot_code} oninput={() => (autoCode = false)} required /></label>
          </div>
        {:else if kind === "bottled_count"}
          <div class="stack">
            {@render lotSelect(bottledLots, "Bottled lot")}
            <label class="field w220">Bottles counted <input type="number" min="0" step="1" bind:value={f.counted} required /></label>
          </div>
        {:else if kind === "dump"}
          <div class="stack">
            {@render lotSelect(bottledOnHand, "Bottled lot")}
            <label class="field w220">Bottles dumped <input type="number" min="1" step="1" bind:value={f.bottles} required /></label>
            <VesselPicker {vessels} bind:value={f.vessel_id} filter="empty" label="Into vessel" />
          </div>
        {:else if kind === "removal"}
          <div class="stack">
            <div class="seg" role="tablist">
              <button type="button" class:on={f.source === "bottled"} onclick={() => (f.source = "bottled")}>Bottled stock</button>
              <button type="button" class:on={f.source === "bulk"} onclick={() => (f.source = "bulk")}>Bulk from a vessel</button>
            </div>
            <label class="field">
              Reason
              <select bind:value={f.reason}>
                {#each REMOVAL_REASONS.filter((r) => (f.source === "bulk" ? r.bulk : r.bottled) || r.id === "export") as r}
                  <option value={r.id}>{r.label}</option>
                {/each}
              </select>
            </label>
            {#if f.source === "bulk"}
              <VesselPicker {vessels} bind:value={f.vessel_id} filter="wine" />
              <label class="field w220">Gallons <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons} required /><span>gal</span></span></label>
            {:else}
              {@render lotSelect(bottledOnHand, "Bottled lot")}
              {@render countFields()}
            {/if}
          </div>
        {:else if kind === "receipt"}
          <div class="stack">
            <div class="seg" role="tablist">
              <button type="button" class:on={f.target === "bulk"} onclick={() => (f.target = "bulk")}>Bulk into a vessel</button>
              <button type="button" class:on={f.target === "bottled"} onclick={() => (f.target = "bottled")}>Bottled stock</button>
            </div>
            <label class="field">From (bonded premises, distributor) <input bind:value={f.from_name} placeholder="Name on the bill of lading" /></label>
            {#if f.target === "bulk"}
              <VesselPicker {vessels} bind:value={f.vessel_id} filter="empty" label="Into vessel" />
              <div class="grid3">
                <label class="field">Gallons <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons} required /><span>gal</span></span></label>
                <label class="field">Lot code <input bind:value={f.lot_code} required /></label>
                {@render classSelect()}
              </div>
            {:else}
              <label class="field">
                Received as
                <select bind:value={f.receipt_reason}>
                  <option value="in_bond">Received in bond (B3)</option>
                  <option value="taxpaid_returned">Taxpaid wine returned to bond (B4)</option>
                </select>
              </label>
              <label class="check"><input type="checkbox" bind:checked={f.receipt_existing} /> Add to an existing bottled lot</label>
              {#if f.receipt_existing}
                {@render lotSelect(bottledLots, "Bottled lot")}
              {:else}
                <div class="grid3">
                  <label class="field">Lot code <input bind:value={f.lot_code} required /></label>
                  {@render classSelect()}
                  <label class="field">
                    Bottle size
                    <select bind:value={f.bottle_ml}>{#each BOTTLE_SIZES as s}<option value={s}>{s} mL</option>{/each}</select>
                  </label>
                </div>
              {/if}
              {@render countFields()}
            {/if}
          </div>
        {:else if kind === "write_in"}
          <div class="stack">
            <div class="grid2">
              <div class="seg" role="tablist">
                <button type="button" class:on={f.section === "A"} onclick={() => (f.section = "A")}>Section A · bulk</button>
                <button type="button" class:on={f.section === "B"} onclick={() => (f.section = "B")}>Section B · bottled</button>
              </div>
              <div class="seg" role="tablist">
                <button type="button" class:on={f.increase} onclick={() => (f.increase = true)}>Increase</button>
                <button type="button" class:on={!f.increase} onclick={() => (f.increase = false)}>Decrease</button>
              </div>
            </div>
            <label class="field">Line description <input bind:value={f.label} placeholder="e.g. Returned to fermenter" required /></label>
            {#if f.section === "A"}
              <VesselPicker {vessels} bind:value={f.vessel_id} filter="filled" />
            {:else}
              {@render lotSelect(bottledLots, "Bottled lot")}
            {/if}
            <label class="field w220">Gallons <span class="input-unit"><input type="number" step="0.1" min="0" bind:value={f.gallons} required /><span>gal</span></span></label>
          </div>
        {/if}

        <div class="meta grid3">
          <label class="field">Date <input type="date" bind:value={f.date} max={today()} required /></label>
          <label class="field">By <input bind:value={f.author} placeholder="Initials" autocomplete="off" /></label>
          <label class="field">Note <input bind:value={f.note} placeholder="Optional" /></label>
        </div>
      </div>

      <aside class="preview">
        <div class="eyebrow">Ledger preview</div>
        {#if vessel && vessel.contents[0] && kind !== "crush" && kind !== "receipt" && kind !== "dump"}
          <div class="cur">
            <strong>{vessel.code}</strong>
            <span>lot {vessel.contents[0].lot_code}</span>
            <ClassBadge cls={vessel.contents[0].class} />
          </div>
        {/if}
        {#each preview.lines as l}
          <div class="pl {l.tone ?? ''}">
            <span>{l.label}</span>
            <b class="num">{l.value}</b>
          </div>
        {:else}
          <p class="faint small">Fill in the form to see what this entry posts.</p>
        {/each}
        {#if preview.lossPct !== undefined && preview.lossPct > alertPct}
          <div class="callout warn small"><Icon name="alert" size={18} /> Above your {alertPct}% loss alert. Double-check the volumes.</div>
        {/if}
      </aside>
    </form>
    {#if error}
      <div class="callout err" role="alert"><Icon name="alert" size={18} /> {error}</div>
    {/if}
  {/if}

  {#snippet footer()}
    <span class="muted small hide-sm">{vessel ? `${vesselCode(f.vessel_id)} selected` : ""}</span>
    <span class="spacer"></span>
    <button type="button" class="ghost" onclick={() => (app.sheet = null)}>Cancel</button>
    <button type="submit" form="entry-form" class="primary" disabled={saving || !loaded}>
      <Icon name="check" size={20} />
      {saving ? "Saving…" : "Save entry"}
    </button>
  {/snippet}
</Sheet>

{#snippet lotSelect(options: LotView[], title: string)}
  <label class="field">
    {title}
    <select bind:value={f.lot_id} required>
      <option value="">Choose a lot…</option>
      {#each options as l}
        <option value={l.id}>{l.code}{l.varieties ? ` · ${l.varieties}` : ""}{l.bottles !== null ? ` · ${l.bottles.toLocaleString()} btl` : ""}</option>
      {/each}
    </select>
  </label>
{/snippet}

{#snippet countFields()}
  <div class="row wrap">
    <div class="seg small-seg">
      <button type="button" class:on={f.by_cases} onclick={() => (f.by_cases = true)}>Cases of 12</button>
      <button type="button" class:on={!f.by_cases} onclick={() => (f.by_cases = false)}>Bottles</button>
    </div>
    {#if f.by_cases}
      <label class="field w160">Cases <input type="number" min="0" step="1" bind:value={f.cases} required /></label>
    {:else}
      <label class="field w160">Bottles <input type="number" min="0" step="1" bind:value={f.bottles} required /></label>
    {/if}
  </div>
{/snippet}

{#snippet bottleFields()}
  <div class="row wrap">
    <label class="field w160">
      Bottle size
      <select bind:value={f.bottle_ml}>{#each BOTTLE_SIZES as s}<option value={s}>{s} mL</option>{/each}</select>
    </label>
    <div class="seg small-seg">
      <button type="button" class:on={f.by_cases} onclick={() => (f.by_cases = true)}>Cases of 12</button>
      <button type="button" class:on={!f.by_cases} onclick={() => (f.by_cases = false)}>Bottles</button>
    </div>
    {#if f.by_cases}
      <label class="field w160">Cases <input type="number" min="0" step="1" bind:value={f.cases} required /></label>
    {:else}
      <label class="field w160">Bottles <input type="number" min="0" step="1" bind:value={f.bottles} required /></label>
    {/if}
  </div>
{/snippet}

{#snippet classSelect()}
  <label class="field">
    Tax class
    <select bind:value={f.receipt_class}>
      {#each ["not_over_16", "over_16_to_21", "over_21_to_24", "artificially_carbonated", "sparkling", "hard_cider"] as c}
        <option value={c}>({CLASS_LETTER[c as TaxClass]}) {CLASS_LABEL[c as TaxClass]}</option>
      {/each}
    </select>
  </label>
{/snippet}

<style>
  .form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 260px;
    gap: 22px;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .meta {
    border-top: 1px dashed var(--rule-2);
    padding-top: 14px;
  }
  .grow {
    flex: 1;
  }
  .w140 {
    width: 140px;
  }
  .w160 {
    width: 160px;
  }
  .w180 {
    width: 180px;
  }
  .w220 {
    width: 220px;
  }
  .rm {
    align-self: flex-end;
    padding: 0 10px;
  }
  .add {
    align-self: flex-start;
  }
  .preview {
    background: var(--card);
    border: 1px solid var(--rule);
    border-radius: 14px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-self: start;
    position: sticky;
    top: 0;
  }
  .cur {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    font-size: 0.9rem;
  }
  .pl {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 0.85rem;
    color: var(--ink-2);
    border-left: 3px solid var(--rule-2);
    padding-left: 10px;
  }
  .pl b {
    color: var(--ink);
    font-size: 0.98rem;
  }
  .pl.ok {
    border-left-color: var(--ok);
  }
  .pl.ok b {
    color: var(--ok);
  }
  .pl.warn {
    border-left-color: var(--warn);
  }
  .pl.warn b {
    color: var(--warn);
  }
  .pl.err {
    border-left-color: var(--err);
  }
  .pl.err b {
    color: var(--err);
  }
  .seg {
    display: inline-flex;
    border: 1px solid var(--rule-2);
    border-radius: var(--radius-sm);
    overflow: hidden;
    align-self: flex-start;
  }
  .seg button {
    border: none;
    border-radius: 0;
    background: var(--card);
    font-weight: 600;
    color: var(--ink-2);
  }
  .seg button + button {
    border-left: 1px solid var(--rule-2);
  }
  .seg button.on {
    background: var(--wine);
    color: #fff;
  }
  .small-seg {
    align-self: flex-end;
  }
  @media (max-width: 800px) {
    .form {
      grid-template-columns: 1fr;
    }
    .preview {
      position: static;
    }
    .hide-sm {
      display: none;
    }
  }
</style>
