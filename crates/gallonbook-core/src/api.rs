//! One JSON API for every front end. The desktop app calls it through Tauri
//! IPC, `gallonbook serve` exposes it over HTTP, and the tests drive it
//! directly. `call(book, "entries.record", params)` returns JSON.

use crate::build_info;
use crate::cellar::{Intent, variance_of};
use crate::class::TaxClass;
use crate::describe::describe;
use crate::error::{Error, Result, invalid};
use crate::form;
use crate::ledger::{Account, Posting};
use crate::lineage::{self, Leaf};
use crate::model::*;
use crate::report::Period;
use crate::store::{Balance, Book, EntryFilter, EntryRow, natural_cmp};
use crate::sync;
use crate::units::Gallons;
use base64::Engine;
use chrono::{Datelike, Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

/// Every method name, for documentation and the HTTP router.
pub const METHODS: &[&str] = &[
    "app.info",
    "winery.get",
    "winery.save",
    "vessels.list",
    "vessels.save",
    "blocks.list",
    "blocks.save",
    "blocks.trace",
    "lots.list",
    "lots.get",
    "entries.list",
    "entries.get",
    "entries.record",
    "entries.void",
    "ledger.summary",
    "ledger.series",
    "dashboard.get",
    "report.periods",
    "report.get",
    "report.cell",
    "report.file",
    "report.pdf",
    "report.pdf_save",
    "sync.status",
    "sync.configure",
    "sync.run",
    "demo.seed",
];

fn params<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T> {
    let v = if v.is_null() { json!({}) } else { v };
    serde_json::from_value(v).map_err(|e| Error::Invalid(format!("bad parameters: {e}")))
}

#[derive(Deserialize)]
struct IdParam {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PeriodParam {
    period: Option<String>,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

struct Names {
    vessels: HashMap<String, String>,
    lots: HashMap<String, String>,
}

impl Names {
    fn load(book: &Book) -> Result<Names> {
        Ok(Names {
            vessels: book
                .vessels()?
                .into_iter()
                .map(|v| (v.id, v.code))
                .collect(),
            lots: book.lots()?.into_iter().map(|l| (l.id, l.code)).collect(),
        })
    }

    fn vessel(&self, id: &str) -> String {
        self.vessels.get(id).cloned().unwrap_or_else(|| "?".into())
    }

    fn lot(&self, id: &str) -> String {
        self.lots.get(id).cloned().unwrap_or_else(|| "?".into())
    }
}

#[derive(Serialize)]
struct EntryView {
    #[serde(flatten)]
    row: EntryRow,
    summary: String,
    variance: Gallons,
    variance_percent: f64,
    vessels: Vec<String>,
}

fn entry_view(book: &Book, names: &Names, row: EntryRow) -> Result<EntryView> {
    let postings = if row.voided {
        crate::ledger::postings(&row.entry)
    } else {
        book.entry_postings(&row.entry.id)?
    };
    let (variance, moved) = variance_of(&row.entry, &postings);
    let mut vessels: Vec<String> = postings
        .iter()
        .filter_map(|p| match &p.account {
            Account::Bulk { vessel_id, .. } => Some(names.vessel(vessel_id)),
            _ => None,
        })
        .collect();
    vessels.sort_by(|a, b| natural_cmp(a, b));
    vessels.dedup();
    Ok(EntryView {
        summary: describe(&row.entry, &names.vessels, &names.lots),
        variance,
        variance_percent: if moved.is_positive() {
            variance.as_f64() / moved.as_f64() * 100.0
        } else {
            0.0
        },
        vessels,
        row,
    })
}

#[derive(Serialize)]
struct PostingView {
    #[serde(flatten)]
    posting: Posting,
    account_label: String,
    form_line: Option<String>,
}

fn posting_view(names: &Names, p: Posting) -> PostingView {
    let (account_label, form_line) = match &p.account {
        Account::Bulk { vessel_id, lot_id } => (
            format!(
                "Bulk · {} · lot {}",
                names.vessel(vessel_id),
                names.lot(lot_id)
            ),
            None,
        ),
        Account::Bottled { lot_id } => (format!("Bottled · {}", names.lot(lot_id)), None),
        Account::Flow { flow, label } => {
            let line =
                form::line_for_flow(*flow).map(|(s, n)| format!("{}{n}", form::section_key(s)));
            let line = line.or_else(|| match flow.section() {
                Some(s) if flow.is_write_in() => Some(format!("{} write-in", form::section_key(s))),
                _ => None,
            });
            let text = match label {
                Some(l) => format!("{} — {l}", flow.label()),
                None => flow.label().to_string(),
            };
            (text, line)
        }
    };
    PostingView {
        posting: p,
        account_label,
        form_line,
    }
}

#[derive(Serialize)]
struct Content {
    lot_id: String,
    lot_code: String,
    class: TaxClass,
    gallons: Gallons,
}

#[derive(Serialize)]
struct VesselView {
    #[serde(flatten)]
    vessel: Vessel,
    contents: Vec<Content>,
    total: Gallons,
    fill: f64,
    status: &'static str,
    last_gauge: Option<GaugeInfo>,
    last_activity: Option<NaiveDate>,
}

#[derive(Serialize)]
struct GaugeInfo {
    date: NaiveDate,
    variance: Gallons,
    days_ago: i64,
}

fn vessel_views(book: &Book, names: &Names) -> Result<Vec<VesselView>> {
    let balances = book.balances(None)?;
    let entries = book.entries(&EntryFilter::default())?;
    let mut last_gauge: HashMap<String, GaugeInfo> = HashMap::new();
    let mut last_activity: HashMap<String, NaiveDate> = HashMap::new();
    for row in &entries {
        if let Op::Gauge {
            vessel_id,
            book_gallons,
            measured_gallons,
            ..
        } = &row.entry.op
        {
            last_gauge.entry(vessel_id.clone()).or_insert(GaugeInfo {
                date: row.entry.date,
                variance: *measured_gallons - *book_gallons,
                days_ago: (today() - row.entry.date).num_days(),
            });
        }
    }
    for row in &entries {
        for p in crate::ledger::postings(&row.entry) {
            if let Account::Bulk { vessel_id, .. } = p.account {
                last_activity.entry(vessel_id).or_insert(row.entry.date);
            }
        }
    }
    let mut out = Vec::new();
    for v in book.vessels()? {
        let contents: Vec<Content> = balances
            .iter()
            .filter(|b| b.account == "bulk" && b.vessel_id.as_deref() == Some(&v.id))
            .map(|b| Content {
                lot_id: b.lot_id.clone(),
                lot_code: names.lot(&b.lot_id),
                class: b.class,
                gallons: b.gallons,
            })
            .collect();
        let total: Gallons = contents.iter().map(|c| c.gallons).sum();
        let status = if contents.iter().any(|c| c.gallons.is_negative()) {
            "negative"
        } else if contents.len() > 1 {
            "mixed"
        } else if contents.is_empty() {
            "empty"
        } else if v.capacity.is_positive() && total > v.capacity {
            "over"
        } else if contents[0].class == TaxClass::Juice {
            "fermenting"
        } else {
            "wine"
        };
        let fill = if v.capacity.is_positive() {
            (total.as_f64() / v.capacity.as_f64()).clamp(0.0, 1.2)
        } else {
            0.0
        };
        out.push(VesselView {
            last_gauge: last_gauge.remove(&v.id),
            last_activity: last_activity.get(&v.id).copied(),
            vessel: v,
            contents,
            total,
            fill,
            status,
        });
    }
    Ok(out)
}

#[derive(Serialize)]
struct LotView {
    #[serde(flatten)]
    lot: crate::store::LotRow,
    current_class: TaxClass,
    bulk: Gallons,
    bottled_gallons: Gallons,
    bottles: Option<i64>,
    vessels: Vec<String>,
    active: bool,
    varieties: String,
}

fn lot_views(book: &Book, names: &Names) -> Result<Vec<LotView>> {
    let balances = book.balances(None)?;
    let inputs = book.lot_inputs()?;
    let blocks = book.block_map()?;
    let mut out = Vec::new();
    for lot in book.lots()? {
        let mine: Vec<&Balance> = balances.iter().filter(|b| b.lot_id == lot.id).collect();
        let bulk: Gallons = mine
            .iter()
            .filter(|b| b.account == "bulk")
            .map(|b| b.gallons)
            .sum();
        let bottled: Gallons = mine
            .iter()
            .filter(|b| b.account == "bottled")
            .map(|b| b.gallons)
            .sum();
        let mut vessels: Vec<String> = mine
            .iter()
            .filter_map(|b| b.vessel_id.as_ref().map(|v| names.vessel(v)))
            .collect();
        vessels.sort_by(|a, b| natural_cmp(a, b));
        let current_class = mine
            .iter()
            .max_by_key(|b| b.gallons)
            .map(|b| b.class)
            .unwrap_or(lot.class);
        let comp = lineage::composition(&lot.id, &inputs);
        let check = lineage::label_check(&comp, &blocks);
        let varieties = check
            .by_variety
            .iter()
            .take(3)
            .map(|(v, p)| {
                if *p >= 99.95 {
                    v.clone()
                } else {
                    format!("{v} {p:.0}%")
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let varieties = if varieties.is_empty() {
            comp.iter()
                .find_map(|s| match &s.leaf {
                    Leaf::External { name } => Some(format!("From {name}")),
                    _ => None,
                })
                .unwrap_or_default()
        } else {
            varieties
        };
        out.push(LotView {
            bottles: lot.bottle_ml.map(|ml| bottled.to_bottles(ml)),
            active: !mine.is_empty(),
            current_class,
            bulk,
            bottled_gallons: bottled,
            vessels,
            varieties,
            lot,
        });
    }
    Ok(out)
}

#[derive(Serialize)]
struct CompositionView {
    #[serde(flatten)]
    share: lineage::Share,
    label: String,
    detail: String,
    percent: f64,
}

fn lot_detail(book: &Book, names: &Names, id: &str) -> Result<Value> {
    let lot = book.lot(id)?;
    let inputs = book.lot_inputs()?;
    let blocks = book.block_map()?;
    let comp = lineage::composition(id, &inputs);
    let check = lineage::label_check(&comp, &blocks);
    let composition: Vec<CompositionView> = comp
        .into_iter()
        .map(|s| {
            let (label, detail) = match &s.leaf {
                Leaf::Block { block_id, vintage } => match blocks.get(block_id) {
                    Some(b) => (
                        format!("{} · {}", b.code, b.variety),
                        format!(
                            "{} {}{}",
                            vintage,
                            b.vineyard,
                            if b.ava.is_empty() {
                                String::new()
                            } else {
                                format!(", {}", b.ava)
                            }
                        ),
                    ),
                    None => ("Unknown block".into(), vintage.to_string()),
                },
                Leaf::External { name } => (name.clone(), "Received from outside".into()),
                Leaf::Lot { lot_id } => (
                    format!("Lot {}", names.lot(lot_id)),
                    "No recorded origin".into(),
                ),
            };
            CompositionView {
                percent: s.fraction * 100.0,
                share: s,
                label,
                detail,
            }
        })
        .collect();

    // Family tree: direct inputs, recursively, with codes.
    fn tree(
        id: &str,
        inputs: &HashMap<String, Vec<lineage::LotInput>>,
        names: &Names,
        blocks: &HashMap<String, Block>,
        depth: usize,
    ) -> Value {
        let children: Vec<Value> = if depth > 12 {
            vec![]
        } else {
            inputs
                .get(id)
                .map(|ins| {
                    ins.iter()
                        .map(|i| match &i.source {
                            lineage::LotSource::Lot { lot_id } => {
                                let mut t = tree(lot_id, inputs, names, blocks, depth + 1);
                                t["gallons"] = json!(i.gallons);
                                t
                            }
                            lineage::LotSource::Block { block_id, vintage } => {
                                let b = blocks.get(block_id);
                                json!({
                                    "kind": "block",
                                    "id": block_id,
                                    "label": b.map(|b| format!("{} · {}", b.code, b.variety)).unwrap_or_default(),
                                    "detail": b.map(|b| format!("{vintage} · {}", b.vineyard)).unwrap_or_default(),
                                    "gallons": i.gallons,
                                    "children": []
                                })
                            }
                            lineage::LotSource::External { name } => json!({
                                "kind": "external",
                                "label": name,
                                "detail": "Received in bond",
                                "gallons": i.gallons,
                                "children": []
                            }),
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        json!({
            "kind": "lot",
            "id": id,
            "label": format!("Lot {}", names.lot(id)),
            "children": children
        })
    }
    let family = tree(id, &inputs, names, &blocks, 0);

    // Lots made from this one.
    let mut used_in = Vec::new();
    for (child, ins) in &inputs {
        for i in ins {
            if matches!(&i.source, lineage::LotSource::Lot { lot_id } if lot_id == id) {
                used_in.push(json!({"id": child, "code": names.lot(child), "gallons": i.gallons}));
            }
        }
    }
    let balances: Vec<Balance> = book
        .balances(None)?
        .into_iter()
        .filter(|b| b.lot_id == id)
        .collect();
    let locations: Vec<Value> = balances
        .iter()
        .map(|b| {
            json!({
                "account": b.account,
                "vessel_id": b.vessel_id,
                "vessel_code": b.vessel_id.as_ref().map(|v| names.vessel(v)),
                "class": b.class,
                "gallons": b.gallons,
                "bottles": if b.account == "bottled" { lot.bottle_ml.map(|ml| b.gallons.to_bottles(ml)) } else { None },
            })
        })
        .collect();
    let entries: Vec<EntryView> = book
        .entries(&EntryFilter {
            lot_id: Some(id.to_string()),
            ..Default::default()
        })?
        .into_iter()
        .map(|r| entry_view(book, names, r))
        .collect::<Result<_>>()?;
    Ok(json!({
        "lot": lot,
        "class": book.lot_class(id)?,
        "composition": composition,
        "label_check": check,
        "family": family,
        "used_in": used_in,
        "locations": locations,
        "entries": entries,
    }))
}

fn block_trace(book: &Book, names: &Names, block_id: &str) -> Result<Value> {
    let block = book
        .block_map()?
        .remove(block_id)
        .ok_or_else(|| Error::NotFound(format!("block {block_id}")))?;
    let inputs = book.lot_inputs()?;
    let balances = book.balances(None)?;
    let mut lots = Vec::new();
    for lot in book.lots()? {
        let comp = lineage::composition(&lot.id, &inputs);
        let share: f64 = comp
            .iter()
            .filter(|s| matches!(&s.leaf, Leaf::Block { block_id: b, .. } if b == block_id))
            .map(|s| s.fraction)
            .sum();
        if share > 0.0 {
            let on_hand: Gallons = balances
                .iter()
                .filter(|b| b.lot_id == lot.id)
                .map(|b| b.gallons)
                .sum();
            lots.push(json!({
                "id": lot.id,
                "code": lot.code,
                "bottled": lot.bottled,
                "percent": share * 100.0,
                "on_hand": on_hand,
                "bottles": lot.bottle_ml.map(|ml| on_hand.to_bottles(ml)),
                "created_date": lot.created_date,
            }));
        }
    }
    let _ = names;
    Ok(json!({"block": block, "lots": lots}))
}

fn ledger_summary(book: &Book, as_of: Option<NaiveDate>) -> Result<Value> {
    let balances = book.balances(as_of)?;
    let mut by_class: BTreeMap<TaxClass, (Gallons, Gallons)> = BTreeMap::new();
    for b in &balances {
        let e = by_class.entry(b.class).or_default();
        if b.account == "bulk" {
            e.0 += b.gallons;
        } else {
            e.1 += b.gallons;
        }
    }
    let rows: Vec<Value> = TaxClass::ALL
        .iter()
        .map(|c| {
            let (bulk, bottled) = by_class.get(c).copied().unwrap_or_default();
            json!({
                "class": c,
                "letter": c.letter(),
                "label": c.label(),
                "bulk": bulk,
                "bottled": bottled,
                "total": bulk + bottled,
            })
        })
        .collect();
    let wine_bulk: Gallons = balances
        .iter()
        .filter(|b| b.account == "bulk" && b.class.is_wine())
        .map(|b| b.gallons)
        .sum();
    let wine_bottled: Gallons = balances
        .iter()
        .filter(|b| b.account == "bottled")
        .map(|b| b.gallons)
        .sum();
    let juice: Gallons = balances
        .iter()
        .filter(|b| b.class == TaxClass::Juice)
        .map(|b| b.gallons)
        .sum();
    Ok(json!({
        "as_of": as_of.unwrap_or_else(today),
        "classes": rows,
        "wine_bulk": wine_bulk,
        "wine_bottled": wine_bottled,
        "wine_total": wine_bulk + wine_bottled,
        "juice": juice,
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SeriesParam {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

/// Daily on-hand totals for the running ledger chart: bulk wine, bottled
/// wine and juice, plus every tax class.
fn ledger_series(book: &Book, p: SeriesParam) -> Result<Value> {
    let changes = book.daily_inventory_changes()?;
    let to = p.to.unwrap_or_else(today);
    let from = p.from.unwrap_or_else(|| to - Duration::days(365));
    #[derive(Clone, Default)]
    struct Totals {
        bulk: Gallons,
        bottled: Gallons,
        juice: Gallons,
        by_class: BTreeMap<TaxClass, Gallons>,
    }
    let apply = |t: &mut Totals, account: &str, class: TaxClass, amount: Gallons| {
        if class == TaxClass::Juice {
            t.juice += amount;
        } else if account == "bulk" {
            t.bulk += amount;
        } else {
            t.bottled += amount;
        }
        *t.by_class.entry(class).or_default() += amount;
    };
    let mut running = Totals::default();
    let mut points: Vec<(NaiveDate, Totals)> = Vec::new();
    let mut idx = 0;
    while idx < changes.len() && changes[idx].0 < from {
        let (_, a, c, g) = &changes[idx];
        apply(&mut running, a, *c, *g);
        idx += 1;
    }
    points.push((from, running.clone()));
    while idx < changes.len() && changes[idx].0 <= to {
        let date = changes[idx].0;
        while idx < changes.len() && changes[idx].0 == date {
            let (_, a, c, g) = &changes[idx];
            apply(&mut running, a, *c, *g);
            idx += 1;
        }
        match points.last_mut() {
            Some((d, t)) if *d == date => *t = running.clone(),
            _ => points.push((date, running.clone())),
        }
    }
    if points.last().map(|(d, _)| *d) != Some(to) {
        points.push((to, running.clone()));
    }
    let series: Vec<Value> = points
        .into_iter()
        .map(|(d, t)| {
            let by_class: BTreeMap<&str, Gallons> = TaxClass::ALL
                .iter()
                .map(|c| (c.key(), t.by_class.get(c).copied().unwrap_or_default()))
                .collect();
            json!({"date": d, "bulk": t.bulk, "bottled": t.bottled, "juice": t.juice, "by_class": by_class})
        })
        .collect();
    Ok(json!({"from": from, "to": to, "points": series}))
}

fn period_status(book: &Book, p: &Period) -> Result<Value> {
    let filed = book.filings()?.into_iter().find(|f| f.period_key == p.key);
    let t = today();
    let status = if filed.is_some() {
        "filed"
    } else if t > p.due {
        "overdue"
    } else if t > p.end {
        "due"
    } else if t >= p.start {
        "open"
    } else {
        "future"
    };
    Ok(json!({
        "period": p,
        "filed": filed.map(|f| f.filed_on),
        "status": status,
        "days_to_due": (p.due - t).num_days(),
    }))
}

/// The report that needs attention next: the oldest ended, unfiled period,
/// else the current one.
fn next_report(book: &Book) -> Result<Value> {
    let w = book.winery()?;
    let filed: Vec<String> = book.filings()?.into_iter().map(|f| f.period_key).collect();
    let current = Period::containing(today(), w.report_frequency);
    let mut p = current.previous();
    let first = book.first_entry_date()?;
    let mut candidate: Option<Period> = None;
    for _ in 0..24 {
        if first.is_none_or(|d| p.end < d) {
            break;
        }
        if !filed.contains(&p.key) {
            candidate = Some(p.clone());
        }
        p = p.previous();
    }
    period_status(book, &candidate.unwrap_or(current))
}

fn dashboard(book: &Book, names: &Names) -> Result<Value> {
    let winery = book.winery()?;
    let vessels = vessel_views(book, names)?;
    let summary = ledger_summary(book, None)?;
    let recent: Vec<EntryView> = book
        .entries(&EntryFilter {
            limit: Some(8),
            ..Default::default()
        })?
        .into_iter()
        .map(|r| entry_view(book, names, r))
        .collect::<Result<_>>()?;
    let mut alerts: Vec<Value> = Vec::new();
    for v in &vessels {
        match v.status {
            "negative" => alerts.push(json!({"level": "error", "message": format!("{} is negative on the book; gauge it and check recent entries", v.vessel.code), "vessel_id": v.vessel.id})),
            "mixed" => alerts.push(json!({"level": "warn", "message": format!("{} holds more than one lot or class", v.vessel.code), "vessel_id": v.vessel.id})),
            "over" => alerts.push(json!({"level": "warn", "message": format!("{} is above its rated capacity", v.vessel.code), "vessel_id": v.vessel.id})),
            _ => {}
        }
        if matches!(v.status, "wine") && v.vessel.kind != VesselKind::Barrel {
            let stale = v
                .last_gauge
                .as_ref()
                .map(|g| g.days_ago > 60)
                .unwrap_or(true);
            let quiet = v
                .last_activity
                .map(|d| (today() - d).num_days() > 60)
                .unwrap_or(true);
            if stale && quiet {
                alerts.push(json!({"level": "info", "message": format!("{} has not been gauged in over 60 days", v.vessel.code), "vessel_id": v.vessel.id}));
            }
        }
    }
    // Losses over the alert threshold in the last 14 days.
    let since = today() - Duration::days(14);
    let losses: Vec<EntryView> = book
        .entries(&EntryFilter {
            from: Some(since),
            ..Default::default()
        })?
        .into_iter()
        .map(|r| entry_view(book, names, r))
        .collect::<Result<_>>()?;
    let mut recent_loss = Gallons::ZERO;
    for e in &losses {
        if e.variance.is_positive() {
            recent_loss += e.variance;
        }
        if e.variance.is_positive()
            && winery.loss_alert_percent > 0.0
            && e.variance_percent > winery.loss_alert_percent
        {
            alerts.push(json!({
                "level": "warn",
                "message": format!("{}: {} gal loss ({:.1}%) on {}", e.vessels.join(", "), e.variance, e.variance_percent, e.row.entry.date),
                "entry_id": e.row.entry.id
            }));
        }
    }
    let next = next_report(book)?;
    match next["status"].as_str() {
        Some("overdue") => alerts.insert(0, json!({"level": "error", "message": format!("The {} report was due {}", next["period"]["label"].as_str().unwrap_or(""), next["period"]["due"].as_str().unwrap_or(""))})),
        Some("due") => alerts.insert(0, json!({"level": "warn", "message": format!("The {} report is due {}", next["period"]["label"].as_str().unwrap_or(""), next["period"]["due"].as_str().unwrap_or(""))})),
        _ => {}
    }
    let in_use = vessels.iter().filter(|v| v.status != "empty").count();
    let fermenting = vessels.iter().filter(|v| v.status == "fermenting").count();
    let (suggested, peak) = book.suggested_frequency(today().year())?;
    Ok(json!({
        "winery": winery,
        "initialized": book.is_initialized()?,
        "summary": summary,
        "vessels": {"total": vessels.len(), "in_use": in_use, "fermenting": fermenting},
        "alerts": alerts,
        "next_report": next,
        "recent": recent,
        "losses_14d": recent_loss,
        "frequency": {"current": winery.report_frequency, "suggested": suggested, "peak": peak},
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EntriesParam {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    kind: Option<String>,
    vessel_id: Option<String>,
    lot_id: Option<String>,
    include_voided: bool,
    limit: Option<usize>,
}

/// Dispatch one API call.
pub fn call(book: &mut Book, method: &str, p: Value) -> Result<Value> {
    Ok(match method {
        "app.info" => {
            let (events, unpushed) = book.event_count()?;
            json!({
                "build": build_info::get(),
                "version": build_info::long_version(),
                "device_id": book.device_id(),
                "path": book.path().map(|p| p.display().to_string()),
                "events": events,
                "unpushed": unpushed,
                "initialized": book.is_initialized()?,
                "methods": METHODS,
            })
        }
        "winery.get" => json!({"winery": book.winery()?, "initialized": book.is_initialized()?}),
        "winery.save" => json!(book.save_winery(params(p)?)?),
        "vessels.list" => json!(vessel_views(book, &Names::load(book)?)?),
        "vessels.save" => {
            #[derive(Deserialize)]
            struct V {
                #[serde(default)]
                id: String,
                code: String,
                #[serde(default)]
                name: String,
                #[serde(default)]
                kind: VesselKind,
                capacity: Gallons,
                #[serde(default)]
                location: String,
                #[serde(default = "yes")]
                active: bool,
            }
            fn yes() -> bool {
                true
            }
            let v: V = params(p)?;
            json!(book.save_vessel(Vessel {
                id: v.id,
                code: v.code,
                name: v.name,
                kind: v.kind,
                capacity: v.capacity,
                location: v.location,
                active: v.active,
            })?)
        }
        "blocks.list" => json!(book.blocks()?),
        "blocks.save" => {
            let mut v: Value = if p.is_null() { json!({}) } else { p };
            if v.get("id").is_none() {
                v["id"] = json!("");
            }
            json!(book.save_block(params(v)?)?)
        }
        "blocks.trace" => {
            let IdParam { id } = params(p)?;
            block_trace(book, &Names::load(book)?, &id)?
        }
        "lots.list" => json!(lot_views(book, &Names::load(book)?)?),
        "lots.get" => {
            let IdParam { id } = params(p)?;
            lot_detail(book, &Names::load(book)?, &id)?
        }
        "entries.list" => {
            let f: EntriesParam = params(p)?;
            let n = Names::load(book)?;
            let rows = book.entries(&EntryFilter {
                from: f.from,
                to: f.to,
                kind: f.kind,
                vessel_id: f.vessel_id,
                lot_id: f.lot_id,
                include_voided: f.include_voided,
                limit: Some(f.limit.unwrap_or(500).min(5000)),
                ids: None,
            })?;
            json!(
                rows.into_iter()
                    .map(|r| entry_view(book, &n, r))
                    .collect::<Result<Vec<_>>>()?
            )
        }
        "entries.get" => {
            let IdParam { id } = params(p)?;
            let n = Names::load(book)?;
            let row = book.entry(&id)?;
            let postings = if row.voided {
                crate::ledger::postings(&row.entry)
            } else {
                book.entry_postings(&id)?
            };
            let view = entry_view(book, &n, row)?;
            json!({
                "entry": view,
                "postings": postings.into_iter().map(|p| posting_view(&n, p)).collect::<Vec<_>>(),
            })
        }
        "entries.record" => {
            let intent: Intent = params(p)?;
            let recorded = book.record(intent)?;
            let n = Names::load(book)?;
            json!({
                "entry": recorded.entry,
                "summary": describe(&recorded.entry, &n.vessels, &n.lots),
                "postings": recorded.postings.into_iter().map(|p| posting_view(&n, p)).collect::<Vec<_>>(),
                "variance": recorded.variance,
                "variance_percent": recorded.variance_percent,
                "warnings": recorded.warnings,
            })
        }
        "entries.void" => {
            #[derive(Deserialize)]
            struct V {
                id: String,
                reason: String,
            }
            let v: V = params(p)?;
            book.void(&v.id, &v.reason)?;
            json!({"ok": true})
        }
        "ledger.summary" => {
            #[derive(Deserialize, Default)]
            #[serde(default)]
            struct A {
                as_of: Option<NaiveDate>,
            }
            let a: A = params(p)?;
            ledger_summary(book, a.as_of)?
        }
        "ledger.series" => ledger_series(book, params(p)?)?,
        "dashboard.get" => dashboard(book, &Names::load(book)?)?,
        "report.periods" => {
            #[derive(Deserialize, Default)]
            #[serde(default)]
            struct A {
                year: Option<i32>,
                frequency: Option<Frequency>,
            }
            let a: A = params(p)?;
            let w = book.winery()?;
            let year = a.year.unwrap_or_else(|| today().year());
            let freq = a.frequency.unwrap_or(w.report_frequency);
            let periods: Vec<Value> = Period::in_year(year, freq)
                .iter()
                .map(|p| period_status(book, p))
                .collect::<Result<_>>()?;
            let (suggested, peak) = book.suggested_frequency(year)?;
            let first_year = book.first_entry_date()?.map(|d| d.year()).unwrap_or(year);
            json!({
                "year": year,
                "frequency": freq,
                "suggested": suggested,
                "peak": peak,
                "periods": periods,
                "years": (first_year.min(year)..=today().year().max(year)).rev().collect::<Vec<_>>(),
                "next": next_report(book)?,
            })
        }
        "report.get" => {
            let a: PeriodParam = params(p)?;
            let period = resolve_period(book, a.period)?;
            json!(book.report(&period)?)
        }
        "report.cell" => {
            #[derive(Deserialize)]
            struct A {
                period: String,
                section: String,
                line: u8,
                column: usize,
            }
            let a: A = params(p)?;
            json!(book.report_cell(&Period::parse(&a.period)?, &a.section, a.line, a.column)?)
        }
        "report.file" => {
            #[derive(Deserialize)]
            struct A {
                period: String,
                #[serde(default)]
                filed_on: Option<NaiveDate>,
                #[serde(default)]
                note: String,
            }
            let a: A = params(p)?;
            let period = Period::parse(&a.period)?;
            if today() <= period.end {
                return invalid("the period has not ended yet");
            }
            json!(book.file_report(&period, a.filed_on.unwrap_or_else(today), &a.note)?)
        }
        "report.pdf" => {
            let a: PeriodParam = params(p)?;
            let period = resolve_period(book, a.period)?;
            let report = book.report(&period)?;
            let bytes = crate::pdf::render(&report);
            json!({
                "filename": pdf_filename(&report),
                "base64": base64::engine::general_purpose::STANDARD.encode(bytes),
            })
        }
        "report.pdf_save" => {
            #[derive(Deserialize)]
            struct A {
                period: String,
                path: String,
            }
            let a: A = params(p)?;
            let report = book.report(&Period::parse(&a.period)?)?;
            std::fs::write(&a.path, crate::pdf::render(&report))?;
            json!({"path": a.path})
        }
        "sync.status" => json!(sync::status(book)?),
        "sync.configure" => json!(sync::configure(book, &params(p)?)?),
        "sync.run" => json!(sync::run(book)?),
        "demo.seed" => {
            if book.is_initialized()? || book.event_count()?.0 > 0 {
                return invalid("the demo can only be loaded into an empty book");
            }
            let year = crate::demo::seed(book)?;
            json!({"year": year})
        }
        _ => return Err(Error::NotFound(format!("method {method}"))),
    })
}

fn resolve_period(book: &Book, key: Option<String>) -> Result<Period> {
    match key {
        Some(k) if !k.is_empty() => Period::parse(&k),
        _ => Ok(Period::containing(today(), book.winery()?.report_frequency)),
    }
}

pub fn pdf_filename(r: &crate::report::Report) -> String {
    let name: String = r
        .winery
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!(
        "5120-17-{}-{}.pdf",
        if name.is_empty() { "winery" } else { &name },
        r.period.key
    )
}

/// Turn an error into the JSON body front ends display.
pub fn error_json(e: &Error) -> Value {
    json!({"error": e.to_string(), "code": e.code()})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        let mut b = Book::open_in_memory().unwrap();
        crate::demo::seed_for(&mut b, 2026).unwrap();
        b
    }

    #[test]
    fn every_read_method_answers() {
        let mut b = book();
        for m in [
            "app.info",
            "winery.get",
            "vessels.list",
            "blocks.list",
            "lots.list",
            "entries.list",
            "ledger.summary",
            "ledger.series",
            "dashboard.get",
            "report.periods",
            "sync.status",
        ] {
            call(&mut b, m, Value::Null).unwrap_or_else(|e| panic!("{m}: {e}"));
        }
        let r = call(&mut b, "report.get", json!({"period": "2026"})).unwrap();
        assert_eq!(r["period"]["key"], "2026");
        let pdf = call(&mut b, "report.pdf", json!({"period": "2026"})).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(pdf["base64"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(
            pdf["filename"],
            "5120-17-juniper-ridge-cellars-demo-2026.pdf"
        );
    }

    #[test]
    fn report_cell_lists_entries() {
        let mut b = book();
        // Section A line 14 (removed taxpaid), column (a): the bulk sale.
        let cell = call(
            &mut b,
            "report.cell",
            json!({"period": "2026", "section": "A", "line": 14, "column": 0}),
        )
        .unwrap();
        assert_eq!(cell["value"], 50);
        assert_eq!(cell["sources"].as_array().unwrap().len(), 1);
        // Section B line 8 (removed taxpaid): many sales.
        let cell = call(
            &mut b,
            "report.cell",
            json!({"period": "2026", "section": "B", "line": 8, "column": 0}),
        )
        .unwrap();
        let sum: f64 = cell["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["gallons"].as_f64().unwrap())
            .sum();
        assert_eq!(sum.round() as i64, cell["value"].as_i64().unwrap());
    }

    #[test]
    fn lot_detail_and_trace() {
        let mut b = book();
        let lots = call(&mut b, "lots.list", Value::Null).unwrap();
        let cab = lots
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["code"] == "25CAB-B")
            .unwrap()
            .clone();
        let d = call(&mut b, "lots.get", json!({"id": cab["id"]})).unwrap();
        assert!(d["composition"].as_array().unwrap().len() >= 3);
        assert_eq!(d["family"]["children"].as_array().unwrap().len(), 1);
        let blocks = call(&mut b, "blocks.list", Value::Null).unwrap();
        let hr3 = blocks
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["code"] == "HR-3")
            .unwrap();
        let t = call(&mut b, "blocks.trace", json!({"id": hr3["id"]})).unwrap();
        let codes: Vec<&str> = t["lots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["code"].as_str().unwrap())
            .collect();
        assert!(codes.contains(&"25CAB-B"));
        assert!(codes.contains(&"25ME"));
    }

    #[test]
    fn record_and_void_round_trip() {
        let mut b = book();
        let vessels = call(&mut b, "vessels.list", Value::Null).unwrap();
        let t3 = vessels
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["code"] == "T3")
            .unwrap()["id"]
            .clone();
        let r = call(
            &mut b,
            "entries.record",
            json!({"kind": "gauge", "date": "2026-12-05", "vessel_id": t3, "measured_gallons": 196}),
        )
        .unwrap();
        assert_eq!(r["variance"], 4.0);
        let id = r["entry"]["id"].clone();
        let e = call(&mut b, "entries.get", json!({"id": id})).unwrap();
        assert!(
            e["postings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["form_line"] == "A29")
        );
        call(
            &mut b,
            "entries.void",
            json!({"id": id, "reason": "misread dipstick"}),
        )
        .unwrap();
        let err = call(&mut b, "entries.void", json!({"id": id, "reason": "again"})).unwrap_err();
        assert!(err.to_string().contains("already voided"));
    }

    #[test]
    fn rejects_overdraw_and_bad_methods() {
        let mut b = book();
        let vessels = call(&mut b, "vessels.list", Value::Null).unwrap();
        let t3 = vessels
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["code"] == "T3")
            .unwrap()["id"]
            .clone();
        let err = call(
            &mut b,
            "entries.record",
            json!({"kind": "removal", "date": "2026-12-05", "vessel_id": t3, "reason": "taxpaid", "gallons": 5000}),
        )
        .unwrap_err();
        assert!(err.to_string().contains("on the book"));
        assert!(call(&mut b, "nope", Value::Null).is_err());
    }
}
