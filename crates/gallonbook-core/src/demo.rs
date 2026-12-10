//! A realistic, entirely fictional demo winery: two vintages of cellar work
//! through the same validated commands the app uses. Used by `gallonbook
//! demo`, the screenshots and the integration tests.

use crate::cellar::Intent;
use crate::error::Result;
use crate::model::*;
use crate::report::Period;
use crate::store::Book;
use crate::units::{Gallons, Precision};
use chrono::{Datelike, Local, NaiveDate};
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Demo<'a> {
    book: &'a mut Book,
    vessels: HashMap<String, String>,
    blocks: HashMap<String, String>,
    /// The second (current) harvest year.
    year: i32,
}

/// Latest year whose December 5 has passed, so no demo entry is in the future.
pub fn demo_year(today: NaiveDate) -> i32 {
    let y = today.year();
    if today >= NaiveDate::from_ymd_opt(y, 12, 5).expect("date") {
        y
    } else {
        y - 1
    }
}

impl<'a> Demo<'a> {
    fn d(&self, offset: i32, m: u32, day: u32) -> String {
        format!("{:04}-{m:02}-{day:02}", self.year + offset)
    }

    fn v(&self, code: &str) -> String {
        self.vessels[code].clone()
    }

    fn lot(&self, code: &str) -> Result<String> {
        Ok(self
            .book
            .lot_by_code(code)?
            .ok_or_else(|| crate::error::Error::NotFound(format!("lot {code}")))?
            .id)
    }

    fn rec(&mut self, intent: Value) -> Result<()> {
        let intent: Intent = serde_json::from_value(intent)?;
        self.book.record(intent)?;
        Ok(())
    }

    fn crush(
        &mut self,
        date: String,
        vessel: &str,
        gallons: f64,
        code: &str,
        blocks: &[(&str, f64)],
        vintage: i32,
    ) -> Result<()> {
        let blocks: Vec<Value> = blocks
            .iter()
            .map(|(b, t)| json!({"block_id": self.blocks[*b], "tons": t}))
            .collect();
        self.rec(json!({
            "kind": "crush", "date": date, "vessel_id": self.v(vessel), "gallons": gallons,
            "lot_code": code, "vintage": vintage, "blocks": blocks, "author": "MR"
        }))
    }

    fn ferment(&mut self, date: String, vessel: &str, wine: f64, abv: f64) -> Result<()> {
        self.rec(json!({
            "kind": "ferment_complete", "date": date, "vessel_id": self.v(vessel),
            "wine_gallons": wine, "abv": abv, "author": "MR"
        }))
    }

    fn transfer(
        &mut self,
        kind: &str,
        date: String,
        from: &str,
        out: Option<f64>,
        to: &[(&str, f64)],
        note: &str,
    ) -> Result<()> {
        let to: Vec<Value> = to
            .iter()
            .map(|(v, g)| json!({"vessel_id": self.v(v), "gallons": g}))
            .collect();
        let mut j = json!({
            "kind": kind, "date": date, "from_vessel_id": self.v(from), "to": to,
            "note": note, "author": "JS"
        });
        if let Some(o) = out {
            j["gallons_out"] = json!(o);
        }
        self.rec(j)
    }

    fn gauge(&mut self, date: String, vessel: &str, measured: f64, inventory: bool) -> Result<()> {
        self.rec(json!({
            "kind": "gauge", "date": date, "vessel_id": self.v(vessel),
            "measured_gallons": measured, "inventory": inventory, "author": "JS"
        }))
    }

    fn bottle(&mut self, date: String, vessel: &str, bottles: i64, code: &str) -> Result<()> {
        self.rec(json!({
            "kind": "bottle", "date": date, "vessel_id": self.v(vessel), "bottle_ml": 750,
            "bottles": bottles, "lot_code": code, "author": "MR",
            "note": "Mobile bottling line"
        }))
    }

    fn sell(&mut self, date: String, lot: &str, bottles: i64, reason: &str) -> Result<()> {
        let lot_id = self.lot(lot)?;
        self.rec(json!({
            "kind": "removal", "date": date, "lot_id": lot_id, "reason": reason,
            "bottles": bottles, "author": "AL"
        }))
    }
}

/// Fill an empty book with the demo winery. Returns the demo harvest year.
pub fn seed(book: &mut Book) -> Result<i32> {
    seed_for(book, demo_year(Local::now().date_naive()))
}

pub fn seed_for(book: &mut Book, year: i32) -> Result<i32> {
    book.save_winery(Winery {
        name: "Juniper Ridge Cellars (demo)".into(),
        proprietor: "Juniper Ridge Wine Co. LLC (fictional)".into(),
        registry_number: "BW-CA-00000".into(),
        ein: "00-0000000".into(),
        address: Address {
            street: "100 Demo Vineyard Road".into(),
            city: "Healdsburg".into(),
            state: "CA".into(),
            zip: "95448".into(),
        },
        phone: String::new(),
        email: String::new(),
        report_frequency: Frequency::Annual,
        precision: Precision::Whole,
        loss_alert_percent: 2.0,
        signer: "Maya Ruiz, Winemaker".into(),
    })?;

    let mut vessels = HashMap::new();
    let mut add_vessel = |book: &mut Book,
                          code: &str,
                          kind: VesselKind,
                          cap: i64,
                          name: &str,
                          loc: &str|
     -> Result<()> {
        let v = book.save_vessel(Vessel {
            id: String::new(),
            code: code.into(),
            name: name.into(),
            kind,
            capacity: Gallons::whole(cap),
            location: loc.into(),
            active: true,
        })?;
        vessels.insert(code.to_string(), v.id);
        Ok(())
    };
    for (code, cap) in [("F1", 2000), ("F2", 1200), ("F3", 1200), ("F4", 1200)] {
        add_vessel(
            book,
            code,
            VesselKind::Fermenter,
            cap,
            "Open-top fermenter",
            "Crush pad",
        )?;
    }
    for (code, cap, name) in [
        ("T1", 2500, "Jacketed stainless"),
        ("T2", 2000, "Jacketed stainless"),
        ("T3", 1000, "Stainless"),
        ("T4", 1000, "Stainless"),
        ("T5", 1200, "Stainless"),
        ("T6", 1000, "Stainless"),
        ("T7", 2500, "Blending tank"),
        ("T8", 300, "Port program"),
    ] {
        add_vessel(book, code, VesselKind::Tank, cap, name, "Cellar")?;
    }
    for i in 1..=12 {
        add_vessel(
            book,
            &format!("B-{i:02}"),
            VesselKind::Barrel,
            60,
            "French oak, 225 L",
            "Barrel room",
        )?;
    }
    add_vessel(
        book,
        "TT-1",
        VesselKind::Tote,
        275,
        "Utility tote",
        "Cellar",
    )?;

    let mut blocks = HashMap::new();
    for (code, vineyard, variety, ava, acres, grower) in [
        (
            "HR-1",
            "Hawk Ridge",
            "Cabernet Sauvignon",
            "Alexander Valley",
            4.2,
            "",
        ),
        (
            "HR-2",
            "Hawk Ridge",
            "Cabernet Sauvignon",
            "Alexander Valley",
            1.6,
            "",
        ),
        ("HR-3", "Hawk Ridge", "Merlot", "Alexander Valley", 2.1, ""),
        (
            "DC-1",
            "Dry Creek Bench",
            "Zinfandel",
            "Dry Creek Valley",
            3.4,
            "",
        ),
        (
            "RR-1",
            "Laguna Flat",
            "Chardonnay",
            "Russian River Valley",
            5.0,
            "",
        ),
        (
            "RR-2",
            "Laguna Flat",
            "Pinot Noir",
            "Russian River Valley",
            2.8,
            "",
        ),
        (
            "PS-1",
            "Oakley Farm",
            "Petite Sirah",
            "Dry Creek Valley",
            1.5,
            "Oakley Farm (grower, fictional)",
        ),
    ] {
        let b = book.save_block(Block {
            id: String::new(),
            code: code.into(),
            vineyard: vineyard.into(),
            variety: variety.into(),
            ava: ava.into(),
            county: "Sonoma".into(),
            state: "California".into(),
            acres: Some(acres),
            grower: grower.into(),
            active: true,
        })?;
        blocks.insert(code.to_string(), b.id);
    }

    let mut d = Demo {
        book,
        vessels,
        blocks,
        year,
    };
    let y1 = year - 1;
    let p = -1; // offset for the first harvest year

    // ---- Harvest of the previous year -----------------------------------
    d.crush(
        d.d(p, 9, 8),
        "T1",
        1920.0,
        &format!("{}CH", y1 % 100),
        &[("RR-1", 12.0)],
        y1,
    )?;
    d.crush(
        d.d(p, 9, 22),
        "F4",
        830.0,
        &format!("{}PN", y1 % 100),
        &[("RR-2", 5.0)],
        y1,
    )?;
    d.crush(
        d.d(p, 9, 29),
        "F3",
        1020.0,
        &format!("{}ZI", y1 % 100),
        &[("DC-1", 6.2)],
        y1,
    )?;
    d.crush(
        d.d(p, 10, 3),
        "F1",
        1650.0,
        &format!("{}CS", y1 % 100),
        &[("HR-1", 7.5), ("HR-2", 2.5)],
        y1,
    )?;
    d.crush(
        d.d(p, 10, 6),
        "F2",
        660.0,
        &format!("{}ME", y1 % 100),
        &[("HR-3", 4.0)],
        y1,
    )?;
    d.ferment(d.d(p, 10, 10), "F4", 800.0, 13.4)?;
    d.transfer(
        "press",
        d.d(p, 10, 12),
        "F4",
        None,
        &[("T6", 768.0)],
        "Basket press",
    )?;
    d.ferment(d.d(p, 10, 14), "F3", 985.0, 15.6)?;
    d.transfer("press", d.d(p, 10, 16), "F3", None, &[("T5", 945.0)], "")?;
    d.ferment(d.d(p, 10, 20), "T1", 1880.0, 13.1)?;
    d.ferment(d.d(p, 10, 24), "F1", 1600.0, 14.4)?;
    d.transfer("press", d.d(p, 10, 26), "F1", None, &[("T2", 1532.0)], "")?;
    d.ferment(d.d(p, 10, 27), "F2", 640.0, 14.1)?;
    d.transfer("press", d.d(p, 10, 28), "F2", None, &[("T4", 612.0)], "")?;
    d.transfer(
        "rack",
        d.d(p, 11, 15),
        "T1",
        None,
        &[("T7", 1852.0)],
        "Off gross lees",
    )?;
    let barrels: Vec<(String, f64)> = (1..=12).map(|i| (format!("B-{i:02}"), 59.0)).collect();
    let refs: Vec<(&str, f64)> = barrels.iter().map(|(c, g)| (c.as_str(), *g)).collect();
    d.transfer(
        "rack",
        d.d(p, 12, 1),
        "T2",
        Some(712.0),
        &refs,
        "Barrel down for élevage",
    )?;
    d.gauge(d.d(p, 12, 15), "T6", 765.0, false)?;

    // The previous year's annual report was filed in January.
    let prev = Period::parse(&y1.to_string())?;
    d.book.file_report(
        &prev,
        NaiveDate::parse_from_str(&d.d(0, 1, 12), "%Y-%m-%d").expect("date"),
        "Filed on Pay.gov",
    )?;

    // ---- Current year ------------------------------------------------------
    let zi = format!("{}ZI", y1 % 100);
    d.gauge(d.d(0, 1, 20), "T7", 1849.0, false)?;
    let sb_vessel = d.v("T3");
    d.rec(json!({
        "kind": "receipt", "date": d.d(0, 2, 10), "vessel_id": sb_vessel,
        "lot_code": format!("{}SB-R", y1 % 100), "class": "not_over_16", "reason": "in_bond",
        "gallons": 400, "from_name": "Valley Custom Crush (fictional)", "author": "AL",
        "note": "Bulk Sauvignon Blanc, bill of lading 1182"
    }))?;
    let chb = format!("{}CH-B", y1 % 100);
    d.bottle(d.d(0, 3, 4), "T7", 9240, &chb)?;
    // Physical inventory of the barrel room.
    for i in 1..=12 {
        d.gauge(d.d(0, 3, 31), &format!("B-{i:02}"), 58.0, true)?;
    }
    // Cabernet blend with a little Merlot.
    let mut sources: Vec<Value> = (1..=12)
        .map(|i| json!({"vessel_id": d.v(&format!("B-{i:02}"))}))
        .collect();
    sources.push(json!({"vessel_id": d.v("T2")}));
    sources.push(json!({"vessel_id": d.v("T4"), "gallons": 150}));
    let cab_blend = format!("{}CAB", y1 % 100);
    let to = d.v("T7");
    d.rec(json!({
        "kind": "blend", "date": d.d(0, 4, 8), "to_vessel_id": to, "sources": sources,
        "gallons_after": 1660, "lot_code": cab_blend, "author": "MR",
        "note": "Reserve Cabernet blend, 91% Cab / 9% Merlot"
    }))?;
    d.bottle(d.d(0, 5, 12), "T6", 3780, &format!("{}PN-B", y1 % 100))?;
    d.transfer(
        "rack",
        d.d(0, 5, 20),
        "T5",
        Some(121.0),
        &[("T8", 120.0)],
        "Port program",
    )?;
    let t8 = d.v("T8");
    d.rec(json!({
        "kind": "treatment", "date": d.d(0, 5, 21), "treatment": "wine_spirits",
        "vessel_id": t8, "gallons_after": 141, "class_after": "over_16_to_21",
        "material": {"name": "Wine spirits, 190 proof", "quantity": 21, "unit": "gal"},
        "author": "MR", "note": "Fortified to 19.5%"
    }))?;
    d.gauge(d.d(0, 7, 10), "T5", 819.0, false)?;
    d.bottle(d.d(0, 7, 14), "T5", 4080, &format!("{zi}-B"))?;
    d.bottle(d.d(0, 8, 5), "T7", 8280, &format!("{cab_blend}-B"))?;
    let t3 = d.v("T3");
    d.rec(json!({
        "kind": "removal", "date": d.d(0, 8, 20), "vessel_id": t3, "reason": "transfer_in_bond",
        "gallons": 150, "author": "AL", "note": "To Valley Custom Crush for sparkling base"
    }))?;

    // Sales, tasting room and the odd broken case.
    let pnb = format!("{}PN-B", y1 % 100);
    let zib = format!("{zi}-B");
    let cabb = format!("{cab_blend}-B");
    for (m, bottles) in [
        (3, 900),
        (4, 840),
        (5, 960),
        (6, 1200),
        (7, 1320),
        (8, 1080),
        (9, 840),
        (10, 720),
        (11, 600),
    ] {
        d.sell(d.d(0, m, 15), &chb, bottles, "taxpaid")?;
    }
    for (m, bottles) in [(6, 600), (7, 540), (8, 720), (9, 480), (10, 660), (11, 300)] {
        d.sell(d.d(0, m, 2), &pnb, bottles, "taxpaid")?;
    }
    for (m, bottles) in [(8, 720), (9, 600), (10, 540), (11, 480)] {
        d.sell(d.d(0, m, 22), &zib, bottles, "taxpaid")?;
    }
    for (m, bottles) in [(9, 1440), (10, 1200), (11, 960)] {
        d.sell(d.d(0, m, 25), &cabb, bottles, "taxpaid")?;
    }
    d.sell(d.d(0, 6, 18), &chb, 96, "tasting")?;
    d.sell(d.d(0, 7, 18), &pnb, 48, "tasting")?;
    d.sell(d.d(0, 8, 25), &chb, 6, "breakage")?;
    let chb_id = d.lot(&chb)?;
    d.rec(json!({
        "kind": "receipt", "date": d.d(0, 9, 2), "lot_id": chb_id, "reason": "taxpaid_returned",
        "bottles": 24, "from_name": "North Bay Distributing (fictional)", "author": "AL",
        "note": "Two cases returned, TCA"
    }))?;
    let tt1 = d.v("TT-1");
    d.rec(json!({
        "kind": "dump", "date": d.d(0, 9, 8), "lot_id": chb_id, "bottles": 24,
        "to_vessel_id": tt1, "author": "JS", "note": "Corked; to distilling material"
    }))?;
    let gallons_tt1 = Gallons::from_bottles(24, 750).as_f64();
    d.rec(json!({
        "kind": "removal", "date": d.d(0, 9, 10), "vessel_id": tt1, "reason": "distilling_material",
        "gallons": gallons_tt1, "author": "JS"
    }))?;

    // ---- Current harvest ----------------------------------------------------
    let y = year % 100;
    d.crush(
        d.d(0, 9, 9),
        "T1",
        1790.0,
        &format!("{y}CH"),
        &[("RR-1", 11.2)],
        year,
    )?;
    d.crush(
        d.d(0, 9, 24),
        "F4",
        890.0,
        &format!("{y}PN"),
        &[("RR-2", 5.4)],
        year,
    )?;
    d.crush(
        d.d(0, 10, 2),
        "F1",
        1660.0,
        &format!("{y}CS"),
        &[("HR-1", 8.0), ("HR-2", 2.0)],
        year,
    )?;
    d.crush(
        d.d(0, 10, 8),
        "F2",
        580.0,
        &format!("{y}PS"),
        &[("PS-1", 3.5)],
        year,
    )?;
    d.crush(
        d.d(0, 10, 12),
        "F3",
        990.0,
        &format!("{y}ZI"),
        &[("DC-1", 6.0)],
        year,
    )?;
    d.ferment(d.d(0, 10, 18), "T1", 1755.0, 13.2)?;
    d.ferment(d.d(0, 10, 20), "F4", 868.0, 13.6)?;
    d.transfer("press", d.d(0, 10, 21), "F4", None, &[("T6", 840.0)], "")?;
    d.ferment(d.d(0, 10, 28), "F1", 1610.0, 14.6)?;
    d.transfer("press", d.d(0, 10, 30), "F1", None, &[("T2", 1545.0)], "")?;
    d.ferment(d.d(0, 11, 4), "F3", 960.0, 15.8)?;
    d.transfer("press", d.d(0, 11, 5), "F3", None, &[("T5", 925.0)], "")?;
    let t6 = d.v("T6");
    d.rec(json!({
        "kind": "removal", "date": d.d(0, 11, 10), "vessel_id": t6, "reason": "testing",
        "gallons": 2, "author": "JS", "note": "Lab panel"
    }))?;
    d.transfer(
        "rack",
        d.d(0, 11, 16),
        "T1",
        None,
        &[("T7", 1731.0)],
        "Off lees",
    )?;
    d.gauge(d.d(0, 12, 1), "T2", 1541.0, false)?;
    d.rec(json!({
        "kind": "removal", "date": d.d(0, 12, 3), "vessel_id": t3, "reason": "taxpaid",
        "gallons": 50, "author": "AL", "note": "Bulk sale, taxpaid"
    }))?;
    d.sell(d.d(0, 12, 4), &zib, 12, "family_use")?;
    Ok(year)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::TaxClass;

    fn demo() -> (Book, i32) {
        let mut book = Book::open_in_memory().unwrap();
        let year = seed_for(&mut book, 2026).unwrap();
        (book, year)
    }

    #[test]
    fn demo_year_never_in_future() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(demo_year(d(2026, 12, 10)), 2026);
        assert_eq!(demo_year(d(2026, 12, 4)), 2025);
        assert_eq!(demo_year(d(2027, 3, 1)), 2026);
    }

    #[test]
    fn demo_reports_balance_for_both_years() {
        let (book, year) = demo();
        for key in [(year - 1).to_string(), year.to_string()] {
            let r = book.report(&Period::parse(&key).unwrap()).unwrap();
            let errors: Vec<_> = r.checks.iter().filter(|c| c.level != "ok").collect();
            assert!(errors.is_empty(), "{key}: {errors:?}");
            for s in &r.sections {
                let sub = s.lines.iter().find(|l| l.kind == "subtotal").unwrap();
                let tot = s.lines.iter().find(|l| l.kind == "total").unwrap();
                assert_eq!(sub.values, tot.values);
            }
        }
    }

    #[test]
    fn demo_current_year_lines() {
        let (book, year) = demo();
        let r = book
            .report(&Period::parse(&year.to_string()).unwrap())
            .unwrap();
        let a = |n: u8| r.line("A", n).unwrap().values;
        let b = |n: u8| r.line("B", n).unwrap().values;
        // Opening carried from the filed prior-year report.
        assert_eq!(
            r.opening_from_filing.as_deref(),
            Some((year - 1).to_string().as_str())
        );
        // Fortification moved wine from column (a) to (b).
        assert_eq!(a(19)[0], 120);
        assert_eq!(a(4)[1], 141);
        assert_eq!(a(31)[1], 141);
        // Barrel physical inventory: 12 barrels × 1 gal.
        assert_eq!(a(30)[0], 12);
        // Bottling ties the sections together.
        assert_eq!(a(13), b(2));
        assert!(a(13)[0] > 4000);
        // Received in bond, transfers in bond, dump and distilling material.
        assert_eq!(a(7)[0], 400);
        assert_eq!(a(15)[0], 150);
        assert_eq!(a(8)[0], 5);
        assert_eq!(b(10)[0], 5);
        assert_eq!(a(16)[0], 5);
        assert_eq!(b(4)[0], 5);
        // Juice still fermenting at year end.
        assert!(r.juice.closing.is_positive());
        assert_eq!(r.juice.in_fermenters.len(), 1);
    }

    #[test]
    fn bottled_cab_traces_to_blocks_and_passes_label_rules() {
        let (book, year) = demo();
        let code = format!("{}CAB-B", (year - 1) % 100);
        let lot = book.lot_by_code(&code).unwrap().unwrap();
        let comp = crate::lineage::composition(&lot.id, &book.lot_inputs().unwrap());
        let check = crate::lineage::label_check(&comp, &book.block_map().unwrap());
        let varietal = check.rules.iter().find(|r| r.rule == "varietal").unwrap();
        assert_eq!(varietal.statement, "Cabernet Sauvignon");
        assert!(varietal.percent > 85.0 && varietal.percent < 95.0);
        assert!(check.rules.iter().all(|r| r.pass));
        assert_eq!(book.lot_class(&lot.id).unwrap(), TaxClass::NotOver16);
    }

    #[test]
    fn rebuild_is_deterministic() {
        let (mut book, year) = demo();
        let before = serde_json::to_string(
            &book
                .report(&Period::parse(&year.to_string()).unwrap())
                .unwrap()
                .snapshot(),
        )
        .unwrap();
        book.rebuild().unwrap();
        let after = serde_json::to_string(
            &book
                .report(&Period::parse(&year.to_string()).unwrap())
                .unwrap()
                .snapshot(),
        )
        .unwrap();
        assert_eq!(before, after);
    }
}
