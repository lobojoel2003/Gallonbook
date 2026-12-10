<script lang="ts">
  // A vessel drawn to scale of its fill level, colored by tax class.
  import { CLASS_LETTER } from "../lib/format";
  import type { TaxClass, VesselKind } from "../lib/types";

  let {
    kind,
    fill,
    cls = null,
    size = 64,
  }: { kind: VesselKind; fill: number; cls?: TaxClass | null; size?: number } = $props();

  const level = $derived(Math.max(0, Math.min(1, fill)));
  const color = $derived(
    cls === null ? "var(--rule-2)" : cls === "juice" ? "var(--c-juice)" : `var(--c-${CLASS_LETTER[cls]})`,
  );
  const uid = `t${Math.random().toString(36).slice(2, 9)}`;
  // Body outline per vessel kind (viewBox 64×80).
  const body = $derived(
    kind === "barrel"
      ? "M14 16 C10 30 10 50 14 64 L50 64 C54 50 54 30 50 16 Z"
      : kind === "fermenter"
        ? "M12 18 L52 18 L52 66 C52 69 50 71 47 71 L17 71 C14 71 12 69 12 66 Z"
        : "M14 20 C14 10 50 10 50 20 L50 64 C50 68 47 71 43 71 L21 71 C17 71 14 68 14 64 Z",
  );
  const top = $derived(kind === "barrel" ? 16 : kind === "fermenter" ? 18 : 12);
  const bottom = $derived(kind === "barrel" ? 64 : 71);
  const y = $derived(bottom - (bottom - top) * level);
</script>

<svg width={size} height={size * 1.25} viewBox="0 0 64 80" aria-hidden="true">
  <defs>
    <clipPath id={uid}><path d={body} /></clipPath>
  </defs>
  {#if kind !== "barrel"}
    <rect x="19" y="70" width="5" height="9" rx="2" fill="var(--rule-2)" />
    <rect x="40" y="70" width="5" height="9" rx="2" fill="var(--rule-2)" />
  {/if}
  <path d={body} fill="var(--card)" stroke="var(--rule-2)" stroke-width="2" />
  <g clip-path="url(#{uid})">
    <rect x="0" y={y} width="64" height="80" fill={color} opacity="0.85" />
    {#if level > 0}<rect x="0" y={y} width="64" height="1.6" fill="var(--gold)" opacity="0.9" />{/if}
  </g>
  {#if kind === "barrel"}
    <line x1="11" y1="28" x2="53" y2="28" stroke="var(--rule-2)" stroke-width="2" />
    <line x1="11" y1="52" x2="53" y2="52" stroke="var(--rule-2)" stroke-width="2" />
  {/if}
  <path d={body} fill="none" stroke="var(--ink-3)" stroke-width="1.6" />
</svg>
