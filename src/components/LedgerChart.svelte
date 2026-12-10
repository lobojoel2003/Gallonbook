<script lang="ts">
  // Gallons on hand over time, as step lines (inventory changes on the day an
  // entry posts). Crosshair + tooltip on hover/touch, legend and end labels.
  import { date, gal } from "../lib/format";

  type Point = { date: string; bulk: number; bottled: number; juice: number };
  let { points }: { points: Point[] } = $props();

  const SERIES = [
    { key: "bulk", name: "Bulk wine", color: "var(--s-bulk)" },
    { key: "bottled", name: "Bottled wine", color: "var(--s-bottled)" },
    { key: "juice", name: "Juice & must", color: "var(--s-juice)" },
  ] as const;

  let width = $state(720);
  const height = 280;
  const m = { top: 16, right: 112, bottom: 30, left: 56 };
  const iw = $derived(Math.max(100, width - m.left - m.right));
  const ih = height - m.top - m.bottom;

  const t = (d: string) => new Date(`${d}T00:00:00Z`).getTime();
  const t0 = $derived(points.length ? t(points[0].date) : 0);
  const t1 = $derived(points.length ? t(points[points.length - 1].date) : 1);
  const max = $derived.by(() => {
    let v = 0;
    for (const p of points) v = Math.max(v, p.bulk, p.bottled, p.juice);
    if (v <= 0) return 100;
    const mag = 10 ** Math.floor(Math.log10(v));
    const step = [1, 2, 2.5, 5, 10].map((s) => s * mag).find((s) => v / s <= 5) ?? mag * 10;
    return Math.ceil(v / step) * step;
  });
  const x = (d: string) => m.left + ((t(d) - t0) / Math.max(1, t1 - t0)) * iw;
  const y = (v: number) => m.top + ih - (Math.max(0, v) / max) * ih;

  function path(key: "bulk" | "bottled" | "juice") {
    if (!points.length) return "";
    let d = `M${x(points[0].date)},${y(points[0][key])}`;
    for (let i = 1; i < points.length; i++) {
      const px = x(points[i].date);
      d += `H${px}V${y(points[i][key])}`;
    }
    return d;
  }

  const yTicks = $derived([0, 0.25, 0.5, 0.75, 1].map((f) => f * max));
  const xTicks = $derived.by(() => {
    if (!points.length) return [];
    const out: { x: number; label: string }[] = [];
    const start = new Date(t0);
    const d = new Date(Date.UTC(start.getUTCFullYear(), start.getUTCMonth() + 1, 1));
    const span = (t1 - t0) / 86400000;
    const every = span > 400 ? 3 : span > 200 ? 2 : 1;
    let i = 0;
    while (d.getTime() <= t1) {
      if (i % every === 0) {
        const iso = d.toISOString().slice(0, 10);
        out.push({
          x: x(iso),
          label: d.toLocaleDateString("en-US", { month: "short", timeZone: "UTC" }) + (d.getUTCMonth() === 0 ? ` ${d.getUTCFullYear()}` : ""),
        });
      }
      d.setUTCMonth(d.getUTCMonth() + 1);
      i++;
    }
    return out;
  });

  // End labels, pushed apart so they never collide.
  const ends = $derived.by(() => {
    const last = points[points.length - 1];
    if (!last) return [];
    const items = SERIES.map((s) => ({ ...s, value: last[s.key], y: y(last[s.key]) })).sort((a, b) => a.y - b.y);
    for (let i = 1; i < items.length; i++) {
      if (items[i].y - items[i - 1].y < 26) items[i].y = items[i - 1].y + 26;
    }
    const overflow = items.length ? items[items.length - 1].y - (m.top + ih) : 0;
    if (overflow > 0) for (const it of items) it.y -= overflow;
    return items;
  });

  let hover = $state<Point | null>(null);
  function onmove(e: PointerEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const px = e.clientX - r.left;
    if (px < m.left || px > m.left + iw || !points.length) {
      hover = null;
      return;
    }
    const target = t0 + ((px - m.left) / iw) * (t1 - t0);
    let best = points[0];
    for (const p of points) if (t(p.date) <= target) best = p;
    hover = best;
  }
</script>

<div class="chart" bind:clientWidth={width}>
  <div class="legend" aria-hidden="true">
    {#each SERIES as s}
      <span><i style="background: {s.color}"></i>{s.name}</span>
    {/each}
  </div>
  <svg
    {width}
    {height}
    role="img"
    aria-label="Gallons on hand over time: bulk wine, bottled wine and juice"
    onpointermove={onmove}
    onpointerleave={() => (hover = null)}
  >
    {#each yTicks as v}
      <line x1={m.left} x2={m.left + iw} y1={y(v)} y2={y(v)} class="grid" />
      <text x={m.left - 8} y={y(v) + 4} text-anchor="end" class="tick">{gal(v, { decimals: 0 })}</text>
    {/each}
    {#each xTicks as tk}
      <text x={tk.x} y={height - 8} text-anchor="middle" class="tick">{tk.label}</text>
    {/each}
    {#each SERIES as s}
      <path d={path(s.key)} fill="none" stroke={s.color} stroke-width="2" stroke-linejoin="round" />
    {/each}
    {#each ends as e}
      <text x={m.left + iw + 8} y={e.y + 4} class="end">
        <tspan class="endv">{gal(e.value, { decimals: 0 })}</tspan>
        <tspan x={m.left + iw + 8} dy="12" class="endn">{e.name}</tspan>
      </text>
    {/each}
    {#if hover}
      {@const hx = x(hover.date)}
      <line x1={hx} x2={hx} y1={m.top} y2={m.top + ih} class="cross" />
      {#each SERIES as s}
        <circle cx={hx} cy={y(hover[s.key])} r="4.5" fill={s.color} stroke="var(--card)" stroke-width="2" />
      {/each}
    {/if}
  </svg>
  {#if hover}
    {@const left = Math.min(Math.max(x(hover.date) + 12, 0), width - 190)}
    <div class="tip" style="left: {left}px">
      <strong>{date(hover.date)}</strong>
      {#each SERIES as s}
        <div class="tr"><i style="background: {s.color}"></i><span>{s.name}</span><b class="num">{gal(hover[s.key])} gal</b></div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .chart {
    position: relative;
    width: 100%;
    touch-action: pan-y;
  }
  .legend {
    display: flex;
    gap: 18px;
    flex-wrap: wrap;
    font-size: 0.85rem;
    color: var(--ink-2);
    margin-bottom: 6px;
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .legend i,
  .tr i {
    width: 14px;
    height: 3px;
    border-radius: 2px;
    display: inline-block;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .grid {
    stroke: var(--rule);
    stroke-width: 1;
  }
  .tick {
    fill: var(--ink-3);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .end {
    font-size: 12px;
  }
  .endv {
    fill: var(--ink);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .endn {
    fill: var(--ink-2);
    font-size: 11px;
  }
  .cross {
    stroke: var(--ink-3);
    stroke-dasharray: 3 3;
  }
  .tip {
    position: absolute;
    top: 34px;
    width: 190px;
    background: var(--card);
    border: 1px solid var(--rule);
    border-radius: 10px;
    box-shadow: var(--shadow);
    padding: 8px 10px;
    font-size: 0.82rem;
    pointer-events: none;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .tr {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-2);
  }
  .tr span {
    flex: 1;
  }
  .tr b {
    color: var(--ink);
  }
</style>
