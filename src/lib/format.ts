import type { TaxClass, VesselKind } from "./types";

export const CLASS_ORDER: TaxClass[] = [
  "not_over_16",
  "over_16_to_21",
  "over_21_to_24",
  "artificially_carbonated",
  "sparkling",
  "hard_cider",
  "juice",
];

export const CLASS_LETTER: Record<TaxClass, string> = {
  juice: "–",
  not_over_16: "a",
  over_16_to_21: "b",
  over_21_to_24: "c",
  artificially_carbonated: "d",
  sparkling: "e",
  hard_cider: "f",
};

export const CLASS_LABEL: Record<TaxClass, string> = {
  juice: "Juice / must",
  not_over_16: "Not over 16%",
  over_16_to_21: "Over 16 to 21%",
  over_21_to_24: "Over 21 to 24%",
  artificially_carbonated: "Artificially carbonated",
  sparkling: "Sparkling",
  hard_cider: "Hard cider",
};

export const CLASS_SHORT: Record<TaxClass, string> = {
  juice: "Juice",
  not_over_16: "≤16%",
  over_16_to_21: "16–21%",
  over_21_to_24: "21–24%",
  artificially_carbonated: "Carbonated",
  sparkling: "Sparkling",
  hard_cider: "Cider",
};

export const VESSEL_KIND_LABEL: Record<VesselKind, string> = {
  tank: "Tank",
  fermenter: "Fermenter",
  barrel: "Barrel",
  tote: "Tote",
  keg: "Keg",
  other: "Other",
};

export const KIND_LABEL: Record<string, string> = {
  crush: "Crush",
  press: "Press",
  rack: "Rack",
  ferment_complete: "Fermentation complete",
  blend: "Blend",
  treatment: "Treatment",
  bottle: "Bottle",
  removal: "Removal",
  receipt: "Receipt",
  dump: "Dump to bulk",
  gauge: "Gauge",
  bottled_count: "Bottle count",
  write_in: "Write-in",
};

const nf0 = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
const nf1 = new Intl.NumberFormat("en-US", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** Gallons for display: whole numbers above 100, one decimal below. */
export function gal(v: number | null | undefined, opts: { decimals?: number; sign?: boolean } = {}): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "–";
  const d = opts.decimals ?? (Math.abs(v) >= 100 ? 0 : 1);
  const s = d === 0 ? nf0.format(Math.round(v)) : nf1.format(Math.round(v * 10) / 10);
  const signed = opts.sign && v > 0 ? `+${s}` : s;
  return signed.replace("-", "−");
}

/** A value already in reporting units (whole gallons or tenths). */
export function units(v: number, precision: "whole" | "tenths"): string {
  if (v === 0) return "";
  const n = precision === "tenths" ? v / 10 : v;
  return (precision === "tenths" ? nf1 : nf0).format(n).replace("-", "−");
}

export function pct(v: number, digits = 1): string {
  return `${v.toFixed(digits)}%`;
}

export function bottlesToGallons(bottles: number, ml: number): number {
  return (bottles * ml) / 3785.411784;
}

const dateFmt = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });
const shortFmt = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", timeZone: "UTC" });

export function date(iso: string | null | undefined, short = false): string {
  if (!iso) return "–";
  const d = new Date(`${iso.slice(0, 10)}T00:00:00Z`);
  if (Number.isNaN(d.getTime())) return iso;
  return (short ? shortFmt : dateFmt).format(d);
}

export function today(): string {
  const d = new Date();
  const off = d.getTimezoneOffset();
  return new Date(d.getTime() - off * 60000).toISOString().slice(0, 10);
}

export function relativeDays(days: number): string {
  if (days === 0) return "today";
  if (days === 1) return "tomorrow";
  if (days === -1) return "yesterday";
  return days > 0 ? `in ${days} days` : `${-days} days ago`;
}

export function plural(n: number, word: string, pluralWord = `${word}s`): string {
  return `${nf0.format(n)} ${n === 1 ? word : pluralWord}`;
}
