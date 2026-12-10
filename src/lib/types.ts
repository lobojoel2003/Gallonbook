// JSON shapes returned by the Gallonbook API (see crates/gallonbook-core/src/api.rs).

export type TaxClass =
  | "juice"
  | "not_over_16"
  | "over_16_to_21"
  | "over_21_to_24"
  | "artificially_carbonated"
  | "sparkling"
  | "hard_cider";

export type Frequency = "monthly" | "quarterly" | "annual";
export type Precision = "whole" | "tenths";
export type VesselKind = "tank" | "fermenter" | "barrel" | "tote" | "keg" | "other";

export interface Address {
  street: string;
  city: string;
  state: string;
  zip: string;
}

export interface Winery {
  name: string;
  proprietor: string;
  registry_number: string;
  ein: string;
  address: Address;
  phone: string;
  email: string;
  report_frequency: Frequency;
  precision: Precision;
  loss_alert_percent: number;
  signer: string;
}

export interface Vessel {
  id: string;
  code: string;
  name: string;
  kind: VesselKind;
  capacity: number;
  location: string;
  active: boolean;
}

export interface VesselContent {
  lot_id: string;
  lot_code: string;
  class: TaxClass;
  gallons: number;
}

export interface VesselView extends Vessel {
  contents: VesselContent[];
  total: number;
  fill: number;
  status: "empty" | "wine" | "fermenting" | "mixed" | "negative" | "over";
  last_gauge: { date: string; variance: number; days_ago: number } | null;
  last_activity: string | null;
}

export interface Block {
  id: string;
  code: string;
  vineyard: string;
  variety: string;
  ava: string;
  county: string;
  state: string;
  acres: number | null;
  grower: string;
  active: boolean;
}

export interface LotRow {
  id: string;
  code: string;
  created_entry: string;
  created_date: string;
  vintage: number | null;
  origin: string;
  bottle_ml: number | null;
  bottled: boolean;
  class: TaxClass;
}

export interface LotView extends LotRow {
  current_class: TaxClass;
  bulk: number;
  bottled_gallons: number;
  bottles: number | null;
  vessels: string[];
  active: boolean;
  varieties: string;
}

export interface Entry {
  id: string;
  date: string;
  note: string;
  author: string;
  kind: string;
  [key: string]: unknown;
}

export interface EntryView extends Entry {
  hlc: string;
  voided: boolean;
  void_reason: string;
  summary: string;
  variance: number;
  variance_percent: number;
  vessels: string[];
}

export interface PostingView {
  account: "bulk" | "bottled" | "flow";
  vessel_id?: string;
  lot_id?: string;
  flow?: string;
  label?: string;
  class: TaxClass;
  amount: number;
  account_label: string;
  form_line: string | null;
}

export interface RecordResult {
  entry: Entry;
  summary: string;
  postings: PostingView[];
  variance: number;
  variance_percent: number;
  warnings: string[];
}

export interface Period {
  key: string;
  label: string;
  frequency: Frequency;
  start: string;
  end: string;
  due: string;
}

export interface PeriodStatus {
  period: Period;
  filed: string | null;
  status: "filed" | "overdue" | "due" | "open" | "future";
  days_to_due: number;
}

export interface ReportLine {
  number: number;
  label: string;
  kind: "opening" | "flow" | "write_in" | "subtotal" | "closing" | "total";
  flow: string | null;
  values: number[];
  exact: number[];
  drill: boolean[];
}

export interface Check {
  level: "ok" | "warn" | "error";
  message: string;
}

export interface Report {
  form: string;
  form_title: string;
  form_revision: string;
  period: Period;
  winery: Winery;
  precision: Precision;
  columns: { letter: string; class: TaxClass; label: string }[];
  sections: { key: string; title: string; lines: ReportLine[] }[];
  checks: Check[];
  juice: {
    opening: number;
    produced: number;
    received: number;
    gains: number;
    fermented: number;
    removed: number;
    losses: number;
    closing: number;
    in_fermenters: [string, number][];
  };
  fruit: { variety: string; tons: number; juice: number }[];
  filed: { filed_on: string; note: string } | null;
  changed_since_filing: [string, number, number][];
  entry_count: number;
  opening_from_filing: string | null;
  generated_on: string;
}

export interface CellDetail {
  section: string;
  line: number;
  label: string;
  column: number;
  class: TaxClass;
  value: number;
  exact: number;
  explanation: string;
  sources: {
    entry_id: string | null;
    date: string | null;
    kind: string;
    description: string;
    gallons: number;
  }[];
}

export interface Alert {
  level: "error" | "warn" | "info";
  message: string;
  vessel_id?: string;
  entry_id?: string;
}

export interface LedgerSummary {
  as_of: string;
  classes: { class: TaxClass; letter: string; label: string; bulk: number; bottled: number; total: number }[];
  wine_bulk: number;
  wine_bottled: number;
  wine_total: number;
  juice: number;
}

export interface Dashboard {
  winery: Winery;
  initialized: boolean;
  summary: LedgerSummary;
  vessels: { total: number; in_use: number; fermenting: number };
  alerts: Alert[];
  next_report: PeriodStatus;
  recent: EntryView[];
  losses_14d: number;
  frequency: { current: Frequency; suggested: Frequency; peak: number };
}

export interface AppInfo {
  build: { version: string; build: string; commit: string; date: string; channel: string };
  version: string;
  device_id: string;
  path: string | null;
  events: number;
  unpushed: number;
  initialized: boolean;
}

export interface SyncStatus {
  configured: boolean;
  url: string;
  book: string;
  has_token: boolean;
  last_sync: string | null;
  last_error: string | null;
  pending: number;
  cursor: number;
}

export interface LabelRule {
  statement: string;
  rule: "varietal" | "appellation" | "vintage";
  percent: number;
  required: number;
  pass: boolean;
  basis: string;
}

export interface FamilyNode {
  kind: "lot" | "block" | "external";
  id?: string;
  label: string;
  detail?: string;
  gallons?: number;
  children: FamilyNode[];
}

export interface LotDetail {
  lot: LotRow;
  class: TaxClass;
  composition: { leaf: string; fraction: number; percent: number; label: string; detail: string; block_id?: string }[];
  label_check: {
    rules: LabelRule[];
    by_variety: [string, number][];
    by_appellation: [string, number][];
    by_vintage: [string, number][];
    unknown_percent: number;
  };
  family: FamilyNode;
  used_in: { id: string; code: string; gallons: number }[];
  locations: { account: string; vessel_id: string | null; vessel_code: string | null; class: TaxClass; gallons: number; bottles: number | null }[];
  entries: EntryView[];
}
