//! Builds Form 5120.17 Part I from the ledger, keeps track of which entries
//! feed every cell, and checks that the report reconciles.

use crate::class::TaxClass;
use crate::error::{Error, Result, invalid};
use crate::form::{self, LineKind};
use crate::ledger::Flow;
use crate::model::*;
use crate::store::{Book, FlowRow};
use crate::units::{Gallons, Precision};
use chrono::{Datelike, Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Gallons on hand that decide the filing frequency (27 CFR 24.300(g)).
pub const ANNUAL_LIMIT_GALLONS: i64 = 20_000;
pub const QUARTERLY_LIMIT_GALLONS: i64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    /// `2026`, `2026-Q3` or `2026-07`.
    pub key: String,
    pub label: String,
    pub frequency: Frequency,
    pub start: NaiveDate,
    pub end: NaiveDate,
    /// Reports are due by the 15th day after the end of the period.
    pub due: NaiveDate,
}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

fn month_end(y: i32, m: u32) -> NaiveDate {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    ymd(ny, nm, 1) - Duration::days(1)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Period {
    fn make(frequency: Frequency, start: NaiveDate, end: NaiveDate) -> Period {
        let (key, label) = match frequency {
            Frequency::Annual => (
                start.year().to_string(),
                format!("Calendar year {}", start.year()),
            ),
            Frequency::Quarterly => {
                let q = (start.month() - 1) / 3 + 1;
                (
                    format!("{}-Q{q}", start.year()),
                    format!(
                        "Q{q} {} ({} – {})",
                        start.year(),
                        MONTHS[start.month0() as usize],
                        MONTHS[end.month0() as usize]
                    ),
                )
            }
            Frequency::Monthly => (
                format!("{}-{:02}", start.year(), start.month()),
                format!("{} {}", MONTHS[start.month0() as usize], start.year()),
            ),
        };
        Period {
            key,
            label,
            frequency,
            start,
            end,
            due: end + Duration::days(15),
        }
    }

    pub fn containing(date: NaiveDate, frequency: Frequency) -> Period {
        let y = date.year();
        match frequency {
            Frequency::Annual => Period::make(frequency, ymd(y, 1, 1), ymd(y, 12, 31)),
            Frequency::Quarterly => {
                let q0 = (date.month() - 1) / 3;
                let sm = q0 * 3 + 1;
                Period::make(frequency, ymd(y, sm, 1), month_end(y, sm + 2))
            }
            Frequency::Monthly => Period::make(
                frequency,
                ymd(y, date.month(), 1),
                month_end(y, date.month()),
            ),
        }
    }

    pub fn parse(key: &str) -> Result<Period> {
        let bad = || {
            Error::Invalid(format!(
                "unknown period `{key}` (use 2026, 2026-Q3 or 2026-07)"
            ))
        };
        let (year, rest) = match key.split_once('-') {
            Some((y, r)) => (y, Some(r)),
            None => (key, None),
        };
        let y: i32 = year.parse().map_err(|_| bad())?;
        if !(1900..=9999).contains(&y) {
            return Err(bad());
        }
        match rest {
            None => Ok(Period::containing(ymd(y, 1, 1), Frequency::Annual)),
            Some(r) if r.starts_with(['Q', 'q']) => {
                let q: u32 = r[1..].parse().map_err(|_| bad())?;
                if !(1..=4).contains(&q) {
                    return Err(bad());
                }
                Ok(Period::containing(
                    ymd(y, (q - 1) * 3 + 1, 1),
                    Frequency::Quarterly,
                ))
            }
            Some(r) => {
                let m: u32 = r.parse().map_err(|_| bad())?;
                if !(1..=12).contains(&m) {
                    return Err(bad());
                }
                Ok(Period::containing(ymd(y, m, 1), Frequency::Monthly))
            }
        }
    }

    pub fn previous(&self) -> Period {
        Period::containing(self.start - Duration::days(1), self.frequency)
    }

    pub fn next(&self) -> Period {
        Period::containing(self.end + Duration::days(1), self.frequency)
    }

    pub fn in_year(year: i32, frequency: Frequency) -> Vec<Period> {
        let mut out = Vec::new();
        let mut p = Period::containing(ymd(year, 1, 1), frequency);
        while p.start.year() == year {
            out.push(p.clone());
            p = p.next();
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportLine {
    pub number: u8,
    pub label: String,
    pub kind: String,
    pub flow: Option<Flow>,
    /// Values in reporting units (whole gallons or tenths), one per column.
    pub values: [i64; 6],
    /// Exact ledger values, in gallons.
    pub exact: [Gallons; 6],
    /// Whether the cell can be explained by cellar entries or balances.
    pub drill: [bool; 6],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SectionReport {
    pub key: String,
    pub title: String,
    pub lines: Vec<ReportLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    /// `ok`, `warn` or `error`.
    pub level: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct JuiceSchedule {
    pub opening: Gallons,
    pub produced: Gallons,
    pub received: Gallons,
    pub gains: Gallons,
    pub fermented: Gallons,
    pub removed: Gallons,
    pub losses: Gallons,
    pub closing: Gallons,
    /// Juice and must still fermenting at the end of the period, by vessel.
    pub in_fermenters: Vec<(String, Gallons)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FruitRow {
    pub variety: String,
    pub tons: f64,
    pub juice: Gallons,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub form: String,
    pub form_title: String,
    pub form_revision: String,
    pub period: Period,
    pub winery: Winery,
    pub precision: Precision,
    pub columns: Vec<ColumnInfo>,
    pub sections: Vec<SectionReport>,
    pub checks: Vec<Check>,
    pub juice: JuiceSchedule,
    pub fruit: Vec<FruitRow>,
    pub filed: Option<Filing>,
    /// Cells that differ from the filed snapshot: `(section, line, column)`.
    pub changed_since_filing: Vec<(String, u8, usize)>,
    pub entry_count: usize,
    pub opening_from_filing: Option<String>,
    pub generated_on: NaiveDate,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub letter: String,
    pub class: TaxClass,
    pub label: String,
}

impl Report {
    pub fn line(&self, section: &str, number: u8) -> Option<&ReportLine> {
        self.sections
            .iter()
            .find(|s| s.key == section)?
            .lines
            .iter()
            .find(|l| l.number == number)
    }

    pub fn snapshot(&self) -> BTreeMap<String, BTreeMap<u8, [i64; 6]>> {
        self.sections
            .iter()
            .map(|s| {
                (
                    s.key.clone(),
                    s.lines.iter().map(|l| (l.number, l.values)).collect(),
                )
            })
            .collect()
    }

    pub fn is_balanced(&self) -> bool {
        !self.checks.iter().any(|c| c.level == "error")
    }
}

/// One cellar entry (or balance) behind a report cell.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CellSource {
    pub entry_id: Option<Id>,
    pub date: Option<NaiveDate>,
    pub kind: String,
    pub description: String,
    pub gallons: Gallons,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CellDetail {
    pub section: String,
    pub line: u8,
    pub label: String,
    pub column: usize,
    pub class: TaxClass,
    pub value: i64,
    pub exact: Gallons,
    pub sources: Vec<CellSource>,
    pub explanation: String,
}

fn section_of(key: &str) -> Result<Section> {
    match key {
        "A" | "a" => Ok(Section::A),
        "B" | "b" => Ok(Section::B),
        _ => invalid(format!("unknown section {key}")),
    }
}

fn holding_account(section: Section) -> &'static str {
    match section {
        Section::A => "bulk",
        Section::B => "bottled",
    }
}

/// Assign write-in labels to write-in slots in a stable order.
fn write_in_slots(section: Section, rows: &[FlowRow]) -> (HashMap<u8, Vec<String>>, Vec<String>) {
    let mut slots: HashMap<u8, Vec<String>> = HashMap::new();
    let mut warnings = Vec::new();
    let mut by_flow: BTreeMap<Flow, Vec<u8>> = BTreeMap::new();
    for l in form::lines(section) {
        if let LineKind::WriteIn(f) = l.kind {
            by_flow.entry(f).or_default().push(l.number);
        }
    }
    for (flow, numbers) in by_flow {
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for r in rows.iter().filter(|r| r.flow == flow) {
            *totals
                .entry(r.label.clone().unwrap_or_default())
                .or_default() += r.amount.milli();
        }
        let labels: Vec<String> = totals
            .into_iter()
            .filter(|(_, v)| *v != 0)
            .map(|(k, _)| k)
            .collect();
        for (i, label) in labels.iter().enumerate() {
            let slot = if i < numbers.len() {
                numbers[i]
            } else {
                let last = *numbers.last().expect("write-in slots");
                warnings.push(format!(
                    "More write-ins than the form has lines; \"{label}\" is combined into line {last}"
                ));
                last
            };
            slots.entry(slot).or_default().push(label.clone());
        }
    }
    (slots, warnings)
}

impl Book {
    pub fn report(&self, period: &Period) -> Result<Report> {
        let winery = self.winery()?;
        let precision = winery.precision;
        let rows = self.flows_between(period.start, period.end)?;
        let opening = self.balances_before(period.start)?;
        let closing = self.balances(Some(period.end))?;
        let filings = self.filings()?;
        let prior_filing = filings
            .iter()
            .find(|f| f.end == period.start - Duration::days(1) && f.precision == precision);
        let filed = filings.iter().find(|f| f.period_key == period.key).cloned();

        let mut sections = Vec::new();
        let mut checks = Vec::new();
        let mut entry_ids: BTreeSet<String> = BTreeSet::new();
        for r in &rows {
            entry_ids.insert(r.entry_id.clone());
        }

        for section in [Section::A, Section::B] {
            let key = form::section_key(section);
            let account = holding_account(section);
            let sec_rows: Vec<FlowRow> = rows
                .iter()
                .filter(|r| r.flow.section() == Some(section))
                .cloned()
                .collect();
            let (slots, slot_warnings) = write_in_slots(section, &sec_rows);
            for w in slot_warnings {
                checks.push(Check {
                    level: "warn".into(),
                    message: w,
                });
            }
            let sum_holdings = |list: &[crate::store::Balance]| -> [Gallons; 6] {
                let mut out = [Gallons::ZERO; 6];
                for b in list.iter().filter(|b| b.account == account) {
                    if let Some(c) = b.class.column() {
                        out[c] += b.gallons;
                    }
                }
                out
            };
            let open_exact = sum_holdings(&opening);
            let close_exact = sum_holdings(&closing);

            let mut lines_out: Vec<ReportLine> = Vec::new();
            let mut subtotal = [0i64; 6];
            let mut decreases = [0i64; 6];
            let mut after_subtotal = false;
            for def in form::lines(section) {
                let mut values = [0i64; 6];
                let mut exact = [Gallons::ZERO; 6];
                let mut drill = [false; 6];
                let mut label = def.label.to_string();
                match def.kind {
                    LineKind::Opening => {
                        exact = open_exact;
                        let filed_open = prior_filing.and_then(|f| {
                            f.values
                                .get(key)
                                .and_then(|m| m.get(&form::closing_line(section)))
                        });
                        for c in 0..6 {
                            values[c] = match filed_open {
                                Some(v) => v[c],
                                None => exact[c].round_to(precision),
                            };
                            drill[c] = !exact[c].is_zero();
                        }
                    }
                    LineKind::Flow(flow) | LineKind::WriteIn(flow) => {
                        let labels = if matches!(def.kind, LineKind::WriteIn(_)) {
                            let l = slots.get(&def.number).cloned().unwrap_or_default();
                            label = l.join("; ");
                            Some(l)
                        } else {
                            None
                        };
                        for r in sec_rows.iter().filter(|r| r.flow == flow) {
                            if let Some(ls) = &labels
                                && !ls.contains(&r.label.clone().unwrap_or_default())
                            {
                                continue;
                            }
                            if let Some(c) = r.class.column() {
                                exact[c] += if flow.is_increase() {
                                    -r.amount
                                } else {
                                    r.amount
                                };
                                drill[c] = true;
                            }
                        }
                        for c in 0..6 {
                            values[c] = exact[c].round_to(precision);
                        }
                    }
                    LineKind::Subtotal => {
                        values = subtotal;
                        after_subtotal = true;
                        for line in &lines_out {
                            for (e, add) in exact.iter_mut().zip(line.exact) {
                                *e += add;
                            }
                        }
                    }
                    LineKind::Closing => {
                        exact = close_exact;
                        for c in 0..6 {
                            values[c] = subtotal[c] - decreases[c];
                            drill[c] = !exact[c].is_zero();
                        }
                    }
                    LineKind::Total => {
                        values = subtotal;
                        for (c, e) in exact.iter_mut().enumerate() {
                            *e = lines_out
                                .iter()
                                .skip_while(|l| l.kind != "subtotal")
                                .skip(1)
                                .map(|l| l.exact[c])
                                .sum();
                        }
                    }
                }
                if !matches!(def.kind, LineKind::Subtotal | LineKind::Total) {
                    for c in 0..6 {
                        if after_subtotal {
                            if def.kind != LineKind::Closing {
                                decreases[c] += values[c];
                            }
                        } else {
                            subtotal[c] += values[c];
                        }
                    }
                }
                lines_out.push(ReportLine {
                    number: def.number,
                    label,
                    kind: def.kind.key().to_string(),
                    flow: def.kind.flow(),
                    values,
                    exact,
                    drill,
                });
            }

            // Reconciliation checks.
            let closing_line = lines_out
                .iter()
                .find(|l| l.kind == "closing")
                .cloned()
                .expect("closing line");
            for (c, class) in TaxClass::FORM.iter().enumerate() {
                let book = closing_line.exact[c].round_to(precision);
                let reported = closing_line.values[c];
                let diff = reported - book;
                if diff != 0 {
                    let tolerance = match precision {
                        Precision::Whole => 2,
                        Precision::Tenths => 20,
                    };
                    // Without a filed opening balance the difference is pure
                    // rounding of the individual lines.
                    let level = if prior_filing.is_some() && diff.abs() > tolerance {
                        "warn"
                    } else {
                        "ok"
                    };
                    checks.push(Check {
                        level: level.into(),
                        message: format!(
                            "Section {key} column ({}) {}: on hand end of period is {} by the report and {} by the cellar book ({} from rounding{})",
                            class.letter(),
                            class.short(),
                            precision.format_units(reported),
                            precision.format_units(book),
                            precision.format_units(diff),
                            if prior_filing.is_some() { " and the filed opening balance" } else { "" }
                        ),
                    });
                }
                if reported < 0 {
                    checks.push(Check {
                        level: "error".into(),
                        message: format!(
                            "Section {key} column ({}) ends the period negative; an entry is missing or a volume is wrong",
                            class.letter()
                        ),
                    });
                }
                for l in lines_out
                    .iter()
                    .filter(|l| l.kind == "flow" || l.kind == "write_in")
                {
                    if l.values[c] < 0 {
                        checks.push(Check {
                            level: "error".into(),
                            message: format!(
                                "Section {key} line {} column ({}) is negative",
                                l.number,
                                class.letter()
                            ),
                        });
                    }
                }
            }
            sections.push(SectionReport {
                key: key.to_string(),
                title: form::section_title(section).to_string(),
                lines: lines_out,
            });
        }

        // Cross-checks between sections.
        let a13 = sections[0].lines[12].values;
        let b2 = sections[1].lines[1].values;
        if a13 != b2 {
            checks.push(Check {
                level: "error".into(),
                message: "Section A line 13 (bottled) does not equal Section B line 2".into(),
            });
        }
        let a8 = sections[0].lines[7].values;
        let b10 = sections[1].lines[9].values;
        if a8 != b10 {
            checks.push(Check {
                level: "error".into(),
                message: "Section A line 8 (dumped to bulk) does not equal Section B line 10"
                    .into(),
            });
        }
        for s in &sections {
            let sub = s
                .lines
                .iter()
                .find(|l| l.kind == "subtotal")
                .map(|l| l.values);
            let tot = s.lines.iter().find(|l| l.kind == "total").map(|l| l.values);
            if sub != tot {
                checks.push(Check {
                    level: "error".into(),
                    message: format!("Section {} totals do not balance", s.key),
                });
            }
        }

        // Negative tank balances anywhere at period end.
        for b in &closing {
            if b.gallons.is_negative() {
                let what = match &b.vessel_id {
                    Some(v) => self.vessel(v).map(|v| v.code).unwrap_or_default(),
                    None => self.lot(&b.lot_id).map(|l| l.code).unwrap_or_default(),
                };
                checks.push(Check {
                    level: "error".into(),
                    message: format!(
                        "{what} is negative on the book ({} gal) at period end",
                        b.gallons
                    ),
                });
            }
        }

        if !checks.iter().any(|c| c.level != "ok") {
            checks.insert(
                0,
                Check {
                    level: "ok".into(),
                    message: "Both sections balance and agree with the cellar book".into(),
                },
            );
        }

        // Juice schedule and fruit received.
        let mut juice = JuiceSchedule::default();
        for b in opening.iter().filter(|b| b.class == TaxClass::Juice) {
            juice.opening += b.gallons;
        }
        for b in closing.iter().filter(|b| b.class == TaxClass::Juice) {
            juice.closing += b.gallons;
            if let Some(v) = &b.vessel_id {
                let code = self.vessel(v).map(|v| v.code).unwrap_or_default();
                juice.in_fermenters.push((code, b.gallons));
            }
        }
        for r in rows.iter().filter(|r| r.class == TaxClass::Juice) {
            match r.flow {
                Flow::JuiceProduced => juice.produced -= r.amount,
                Flow::JuiceReceived => juice.received -= r.amount,
                Flow::JuiceGain => juice.gains -= r.amount,
                Flow::JuiceFermented => juice.fermented += r.amount,
                Flow::JuiceRemoved => juice.removed += r.amount,
                Flow::JuiceLoss => juice.losses += r.amount,
                _ => {}
            }
        }
        let blocks = self.block_map()?;
        let mut fruit: BTreeMap<String, (f64, Gallons)> = BTreeMap::new();
        let crushes = self.entries(&crate::store::EntryFilter {
            from: Some(period.start),
            to: Some(period.end),
            kind: Some("crush".into()),
            ..Default::default()
        })?;
        for row in &crushes {
            if let Op::Crush { blocks: shares, .. } = &row.entry.op {
                for s in shares {
                    let variety = blocks
                        .get(&s.block_id)
                        .map(|b| b.variety.clone())
                        .unwrap_or_else(|| "Unknown".into());
                    let e = fruit.entry(variety).or_default();
                    e.0 += s.tons;
                    e.1 += s.gallons;
                }
            }
        }
        for row in crushes {
            entry_ids.insert(row.entry.id);
        }

        let mut report = Report {
            form: form::FORM_NAME.into(),
            form_title: form::FORM_TITLE.into(),
            form_revision: form::FORM_REVISION.into(),
            period: period.clone(),
            winery,
            precision,
            columns: TaxClass::FORM
                .iter()
                .map(|c| ColumnInfo {
                    letter: c.letter().into(),
                    class: *c,
                    label: c.label().into(),
                })
                .collect(),
            sections,
            checks,
            juice,
            fruit: fruit
                .into_iter()
                .map(|(variety, (tons, juice))| FruitRow {
                    variety,
                    tons,
                    juice,
                })
                .collect(),
            filed: filed.clone(),
            changed_since_filing: Vec::new(),
            entry_count: entry_ids.len(),
            opening_from_filing: prior_filing.map(|f| f.period_key.clone()),
            generated_on: Local::now().date_naive(),
        };
        if let Some(f) = &filed {
            let now = report.snapshot();
            for (sec, lines) in &now {
                for (line, vals) in lines {
                    let old = f.values.get(sec).and_then(|m| m.get(line));
                    for c in 0..6 {
                        if old.map(|o| o[c]) != Some(vals[c]) {
                            report.changed_since_filing.push((sec.clone(), *line, c));
                        }
                    }
                }
            }
            if !report.changed_since_filing.is_empty() {
                report.checks.push(Check {
                    level: "warn".into(),
                    message: format!(
                        "{} value(s) changed since this report was filed on {}; file an amended report",
                        report.changed_since_filing.len(),
                        f.filed_on
                    ),
                });
            }
        }
        Ok(report)
    }

    /// The cellar entries (or balances) behind one cell of the report.
    pub fn report_cell(
        &self,
        period: &Period,
        section: &str,
        line: u8,
        column: usize,
    ) -> Result<CellDetail> {
        let sec = section_of(section)?;
        if column >= 6 {
            return invalid("column must be 0..5");
        }
        let class = TaxClass::FORM[column];
        let report = self.report(period)?;
        let rl = report
            .line(form::section_key(sec), line)
            .ok_or_else(|| Error::NotFound(format!("line {line}")))?
            .clone();
        let account = holding_account(sec);
        let mut sources = Vec::new();
        let explanation = match rl.kind.as_str() {
            "opening" | "closing" => {
                let balances = if rl.kind == "opening" {
                    self.balances_before(period.start)?
                } else {
                    self.balances(Some(period.end))?
                };
                for b in balances
                    .iter()
                    .filter(|b| b.account == account && b.class == class)
                {
                    let lot = self.lot(&b.lot_id).map(|l| l.code).unwrap_or_default();
                    let description = match &b.vessel_id {
                        Some(v) => format!(
                            "{} — lot {lot}",
                            self.vessel(v).map(|v| v.code).unwrap_or_default()
                        ),
                        None => format!("Bottled lot {lot}"),
                    };
                    sources.push(CellSource {
                        entry_id: None,
                        date: None,
                        kind: "balance".into(),
                        description,
                        gallons: b.gallons,
                    });
                }
                sources.sort_by(|a, b| crate::store::natural_cmp(&a.description, &b.description));
                if rl.kind == "opening" {
                    match &report.opening_from_filing {
                        Some(k) => format!(
                            "Carried from line {} of the report filed for {k}. Book balances on {} are listed below.",
                            form::closing_line(sec),
                            period.start
                        ),
                        None => format!("Book balances at the start of {}.", period.start),
                    }
                } else {
                    "Line 12 minus lines 13–30 (Section A) or line 7 minus lines 8–19 (Section B). Book balances at period end are listed below.".to_string()
                }
            }
            "subtotal" | "total" => {
                "Sum of the lines above; tap those lines to see their entries.".to_string()
            }
            _ => {
                let flow = rl
                    .flow
                    .ok_or_else(|| Error::Invalid("line has no flow".into()))?;
                let labels: Option<Vec<String>> = if rl.kind == "write_in" {
                    Some(rl.label.split("; ").map(str::to_string).collect())
                } else {
                    None
                };
                let rows = self.flows_between(period.start, period.end)?;
                let mut by_entry: BTreeMap<String, Gallons> = BTreeMap::new();
                for r in rows.iter().filter(|r| r.flow == flow && r.class == class) {
                    if let Some(ls) = &labels
                        && !ls.contains(&r.label.clone().unwrap_or_default())
                    {
                        continue;
                    }
                    *by_entry.entry(r.entry_id.clone()).or_default() += if flow.is_increase() {
                        -r.amount
                    } else {
                        r.amount
                    };
                }
                let ids: Vec<String> = by_entry.keys().cloned().collect();
                let entries = self.entries(&crate::store::EntryFilter {
                    ids: Some(ids),
                    ..Default::default()
                })?;
                let vessels: HashMap<String, String> = self
                    .vessels()?
                    .into_iter()
                    .map(|v| (v.id, v.code))
                    .collect();
                let lots: HashMap<String, String> =
                    self.lots()?.into_iter().map(|l| (l.id, l.code)).collect();
                for row in entries.iter().rev() {
                    sources.push(CellSource {
                        entry_id: Some(row.entry.id.clone()),
                        date: Some(row.entry.date),
                        kind: row.entry.op.kind().into(),
                        description: crate::describe::describe(&row.entry, &vessels, &lots),
                        gallons: by_entry.get(&row.entry.id).copied().unwrap_or_default(),
                    });
                }
                format!(
                    "{} entries in column ({}) between {} and {}.",
                    flow.label(),
                    class.letter(),
                    period.start,
                    period.end
                )
            }
        };
        Ok(CellDetail {
            section: form::section_key(sec).into(),
            line,
            label: rl.label,
            column,
            class,
            value: rl.values[column],
            exact: rl.exact[column],
            sources,
            explanation,
        })
    }

    /// Mark a period as filed, storing the values as reported.
    pub fn file_report(
        &mut self,
        period: &Period,
        filed_on: NaiveDate,
        note: &str,
    ) -> Result<Filing> {
        let report = self.report(period)?;
        if !report.is_balanced() {
            return invalid("the report has errors; fix them before marking it filed");
        }
        let filing = Filing {
            period_key: period.key.clone(),
            start: period.start,
            end: period.end,
            filed_on,
            note: note.trim().to_string(),
            values: report.snapshot(),
            precision: report.precision,
        };
        self.append(EventBody::ReportFiled(filing.clone()))?;
        Ok(filing)
    }

    /// Largest wine inventory (bulk + bottled, all wine classes) held on any
    /// day of `year`, which decides the allowed filing frequency.
    pub fn max_on_hand(&self, year: i32) -> Result<Gallons> {
        let start = ymd(year, 1, 1);
        let end = ymd(year, 12, 31);
        let mut running = Gallons::ZERO;
        let mut max = Gallons::ZERO;
        let mut day_total: Option<(NaiveDate, Gallons)> = None;
        for (date, _account, class, amount) in self.daily_inventory_changes()? {
            if !class.is_wine() || date > end {
                continue;
            }
            match &mut day_total {
                Some((d, g)) if *d == date => *g += amount,
                _ => {
                    if let Some((d, g)) = day_total.take() {
                        running += g;
                        if d >= start {
                            max = max.max(running);
                        }
                    }
                    day_total = Some((date, amount));
                }
            }
        }
        if let Some((d, g)) = day_total {
            running += g;
            if d >= start {
                max = max.max(running);
            }
        }
        // Inventory carried into the year counts even if nothing moved.
        let opening: Gallons = self
            .balances_before(start)?
            .into_iter()
            .filter(|b| b.class.is_wine())
            .map(|b| b.gallons)
            .sum();
        Ok(max.max(opening))
    }

    /// Frequency allowed by the previous year's peak inventory.
    pub fn suggested_frequency(&self, year: i32) -> Result<(Frequency, Gallons)> {
        let peak = self.max_on_hand(year - 1)?.max(self.max_on_hand(year)?);
        let whole = peak.round_to(Precision::Whole);
        let f = if whole <= ANNUAL_LIMIT_GALLONS {
            Frequency::Annual
        } else if whole <= QUARTERLY_LIMIT_GALLONS {
            Frequency::Quarterly
        } else {
            Frequency::Monthly
        };
        Ok((f, peak))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods() {
        let p = Period::parse("2026-Q3").unwrap();
        assert_eq!(p.start, ymd(2026, 7, 1));
        assert_eq!(p.end, ymd(2026, 9, 30));
        assert_eq!(p.due, ymd(2026, 10, 15));
        assert_eq!(p.previous().key, "2026-Q2");
        let m = Period::parse("2026-02").unwrap();
        assert_eq!(m.end, ymd(2026, 2, 28));
        assert_eq!(m.due, ymd(2026, 3, 15));
        let a = Period::parse("2025").unwrap();
        assert_eq!(a.due, ymd(2026, 1, 15));
        assert_eq!(a.next().key, "2026");
        assert_eq!(Period::in_year(2026, Frequency::Monthly).len(), 12);
        assert_eq!(Period::in_year(2026, Frequency::Quarterly).len(), 4);
        assert!(Period::parse("2026-Q5").is_err());
        assert!(Period::parse("nope").is_err());
        assert_eq!(
            Period::containing(ymd(2026, 12, 31), Frequency::Monthly).key,
            "2026-12"
        );
    }
}
