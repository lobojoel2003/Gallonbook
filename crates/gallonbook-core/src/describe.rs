//! One-line, human-readable summaries of cellar entries.

use crate::model::{Entry, Holding, Op, ReceiptReason, Section};
use crate::units::Gallons;
use std::collections::HashMap;

/// Gallons for prose: at most one decimal.
fn g(v: Gallons) -> String {
    v.short()
}

fn code<'a>(map: &'a HashMap<String, String>, id: &'a str) -> &'a str {
    map.get(id).map(String::as_str).unwrap_or("?")
}

fn holding(
    h: &Holding,
    vessels: &HashMap<String, String>,
    lots: &HashMap<String, String>,
) -> String {
    match h {
        Holding::Bulk { vessel_id, lot_id } => {
            format!("{} (lot {})", code(vessels, vessel_id), code(lots, lot_id))
        }
        Holding::Bottled { lot_id } => format!("bottled lot {}", code(lots, lot_id)),
    }
}

pub fn describe(
    e: &Entry,
    vessels: &HashMap<String, String>,
    lots: &HashMap<String, String>,
) -> String {
    match &e.op {
        Op::Crush {
            lot_code,
            vessel_id,
            gallons,
            blocks,
            ..
        } => {
            let tons: f64 = blocks.iter().map(|b| b.tons).sum();
            format!(
                "Crushed {tons:.2} t into {} as lot {lot_code} — {} gal juice",
                code(vessels, vessel_id),
                g(*gallons)
            )
        }
        Op::Press(t) | Op::Rack(t) => {
            let verb = if matches!(e.op, Op::Press(_)) {
                "Pressed"
            } else {
                "Racked"
            };
            let dests: Vec<String> =
                t.to.iter()
                    .map(|d| format!("{} {} gal", code(vessels, &d.vessel_id), g(d.gallons)))
                    .collect();
            format!(
                "{verb} lot {} from {} ({} gal out) → {}",
                code(lots, &t.lot_id),
                code(vessels, &t.from_vessel_id),
                g(t.gallons_out),
                dests.join(", ")
            )
        }
        Op::FermentComplete {
            vessel_id,
            lot_id,
            juice_gallons,
            wine_gallons,
            class,
            abv,
        } => format!(
            "Fermentation complete in {}: lot {} {} gal juice → {} gal wine, column ({}){}",
            code(vessels, vessel_id),
            code(lots, lot_id),
            g(*juice_gallons),
            g(*wine_gallons),
            class.letter(),
            abv.map(|a| format!(" at {a}%")).unwrap_or_default()
        ),
        Op::Blend {
            to_vessel_id,
            sources,
            result_lot_code,
            new_lot,
            result_gallons,
            ..
        } => {
            let parts: Vec<String> = sources
                .iter()
                .map(|s| format!("{} {} gal", code(vessels, &s.vessel_id), g(s.gallons)))
                .collect();
            if *new_lot {
                format!(
                    "Blended {} into {} as lot {result_lot_code} — {} gal",
                    parts.join(" + "),
                    code(vessels, to_vessel_id),
                    g(*result_gallons)
                )
            } else {
                format!(
                    "Topped {} (lot {result_lot_code}) with {} — {} gal added",
                    code(vessels, to_vessel_id),
                    parts.join(" + "),
                    g(*result_gallons)
                )
            }
        }
        Op::Treatment {
            treatment,
            vessel_id,
            lot_id,
            gallons_before,
            gallons_after,
            class_before,
            class_after,
            ..
        } => format!(
            "{} in {} (lot {}): {} gal ({}) → {} gal ({})",
            treatment.label(),
            code(vessels, vessel_id),
            code(lots, lot_id),
            g(*gallons_before),
            class_before.letter(),
            g(*gallons_after),
            class_after.letter()
        ),
        Op::Bottle {
            vessel_id,
            bulk_gallons,
            bottled_lot_code,
            bottle_ml,
            bottles,
            bottled_gallons,
            ..
        } => format!(
            "Bottled {} × {bottle_ml} mL ({} gal) as {bottled_lot_code} from {} ({} gal drawn)",
            Gallons(*bottles * 1000).short(),
            g(*bottled_gallons),
            code(vessels, vessel_id),
            g(*bulk_gallons)
        ),
        Op::Removal {
            holding: h,
            reason,
            gallons,
            bottles,
            ..
        } => format!(
            "{}: {}{} gal from {}",
            reason.label(),
            bottles
                .map(|b| format!("{} bottles, ", Gallons(b * 1000).short()))
                .unwrap_or_default(),
            g(*gallons),
            holding(h, vessels, lots)
        ),
        Op::Receipt {
            holding: h,
            lot_code,
            reason,
            gallons,
            from_name,
            ..
        } => {
            let what = match reason {
                ReceiptReason::InBond => "Received in bond",
                ReceiptReason::TaxpaidReturned => "Taxpaid wine returned to bond",
            };
            let from = if from_name.is_empty() {
                String::new()
            } else {
                format!(" from {from_name}")
            };
            let into = match h {
                Holding::Bulk { vessel_id, .. } => format!("into {}", code(vessels, vessel_id)),
                Holding::Bottled { .. } => "as bottled stock".to_string(),
            };
            format!("{what}{from}: {} gal lot {lot_code} {into}", g(*gallons))
        }
        Op::Dump {
            lot_id,
            bottles,
            gallons,
            to_vessel_id,
            ..
        } => format!(
            "Dumped {bottles} bottles ({} gal) of {} to bulk in {}",
            g(*gallons),
            code(lots, lot_id),
            code(vessels, to_vessel_id)
        ),
        Op::Gauge {
            vessel_id,
            book_gallons,
            measured_gallons,
            inventory,
            ..
        } => {
            let diff = *measured_gallons - *book_gallons;
            format!(
                "{} {}: book {} gal, measured {} gal ({}{})",
                if *inventory {
                    "Physical inventory of"
                } else {
                    "Gauged"
                },
                code(vessels, vessel_id),
                g(*book_gallons),
                g(*measured_gallons),
                if diff.is_positive() { "+" } else { "" },
                g(diff)
            )
        }
        Op::BottledCount {
            lot_id,
            book_gallons,
            counted_bottles,
            counted_gallons,
            ..
        } => format!(
            "Counted {counted_bottles} bottles of {} ({} gal; book {} gal)",
            code(lots, lot_id),
            g(*counted_gallons),
            g(*book_gallons)
        ),
        Op::WriteIn {
            section,
            increase,
            label,
            holding: h,
            gallons,
            ..
        } => format!(
            "Write-in, Section {}: {label} — {}{} gal, {}",
            match section {
                Section::A => "A",
                Section::B => "B",
            },
            if *increase { "+" } else { "−" },
            g(*gallons),
            holding(h, vessels, lots)
        ),
    }
}
