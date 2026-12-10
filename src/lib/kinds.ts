// The cellar operations a user can log, grouped the way work happens.

export interface KindInfo {
  kind: string;
  label: string;
  icon: string;
  group: string;
  desc: string;
}

export const KINDS: KindInfo[] = [
  { kind: "crush", label: "Crush", icon: "grape", group: "Harvest", desc: "Fruit from vineyard blocks into juice or must" },
  { kind: "press", label: "Press", icon: "press", group: "Harvest", desc: "From the press into tanks; pomace loss is booked" },
  { kind: "ferment_complete", label: "Fermentation done", icon: "ferment", group: "Harvest", desc: "Juice becomes wine of a tax class" },
  { kind: "rack", label: "Rack / transfer", icon: "rack", group: "Cellar", desc: "Between vessels or into barrels; lees loss is booked" },
  { kind: "blend", label: "Blend / top", icon: "blend", group: "Cellar", desc: "Combine lots into a new lot, or top up a vessel" },
  { kind: "treatment", label: "Treatment", icon: "treatment", group: "Cellar", desc: "Sweetening, wine spirits, amelioration, sparkling" },
  { kind: "gauge", label: "Gauge / dip", icon: "gauge", group: "Cellar", desc: "Measured volume vs the book; variance posts today" },
  { kind: "bottle", label: "Bottle", icon: "bottle", group: "Bottling & stock", desc: "Bulk wine into a bottled lot" },
  { kind: "bottled_count", label: "Count bottles", icon: "count", group: "Bottling & stock", desc: "Physical count of bottled stock" },
  { kind: "dump", label: "Dump to bulk", icon: "dump", group: "Bottling & stock", desc: "Bottled wine emptied back into a vessel" },
  { kind: "removal", label: "Removal", icon: "removal", group: "In & out", desc: "Taxpaid, in bond, tasting, export, testing, breakage" },
  { kind: "receipt", label: "Receive", icon: "receipt", group: "In & out", desc: "Wine received in bond, or taxpaid returns" },
  { kind: "write_in", label: "Write-in", icon: "write", group: "Other", desc: "Anything else, on a write-in line of the form" },
];

export const KIND_BY_ID: Record<string, KindInfo> = Object.fromEntries(KINDS.map((k) => [k.kind, k]));

export const REMOVAL_REASONS: { id: string; label: string; bulk: string | null; bottled: string | null }[] = [
  { id: "taxpaid", label: "Removed taxpaid", bulk: "A14", bottled: "B8" },
  { id: "transfer_in_bond", label: "Transferred in bond", bulk: "A15", bottled: "B9" },
  { id: "tasting", label: "Used for tasting", bulk: null, bottled: "B11" },
  { id: "export", label: "Removed for export", bulk: "A write-in", bottled: "B12" },
  { id: "family_use", label: "Removed for family use", bulk: null, bottled: "B13" },
  { id: "testing", label: "Used for testing", bulk: "A23", bottled: "B14" },
  { id: "breakage", label: "Breakage", bulk: null, bottled: "B18" },
  { id: "distilling_material", label: "Removed for distilling material", bulk: "A16", bottled: null },
  { id: "vinegar", label: "Removed to vinegar plant", bulk: "A17", bottled: null },
  { id: "casualty", label: "Casualty loss (spill, failure)", bulk: "A29", bottled: "B18" },
];

export const BOTTLE_SIZES = [750, 375, 500, 1500, 187, 1000, 3000];

/** Suggest a lot code like `26CS` from the vintage and variety. */
export function suggestLotCode(vintage: number, variety: string, existing: Set<string>): string {
  const words = variety.trim().split(/\s+/).filter(Boolean);
  let abbr =
    words.length >= 2
      ? (words[0][0] + words[1][0]).toUpperCase()
      : (words[0] ?? "XX").slice(0, 2).toUpperCase();
  abbr = abbr.normalize("NFD").replace(/[^A-Z]/g, "X");
  const base = `${String(vintage).slice(-2)}${abbr}`;
  if (!existing.has(base.toLowerCase())) return base;
  for (let i = 2; i < 100; i++) {
    const c = `${base}-${i}`;
    if (!existing.has(c.toLowerCase())) return c;
  }
  return base;
}
