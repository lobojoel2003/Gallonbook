//! The double-entry gallon ledger.
//!
//! Every cellar entry becomes a set of postings. A posting moves gallons of one
//! tax class into or out of an account:
//!
//! * **bulk** accounts are a lot in a vessel,
//! * **bottled** accounts are a bottled lot,
//! * **flow** accounts are the lines of Form 5120.17 (produced by
//!   fermentation, removed taxpaid, losses, ...) plus a few juice-only flows.
//!
//! Positive amounts increase an inventory account. The postings of one entry
//! always sum to zero within each tax class, so every gallon that appears in
//! a tank came from a form line and every gallon that leaves goes to one. That
//! invariant is what makes the report reconcile by construction.

use crate::class::TaxClass;
use crate::model::{Entry, Holding, Id, Op, ReceiptReason, RemovalReason, Section, TreatmentKind};
use crate::units::Gallons;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Semantic flow keys. The form template maps them to line numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    // Part I Section A (bulk) increases
    AProducedFermentation,
    AProducedSweetening,
    AProducedWineSpirits,
    AProducedBlending,
    AProducedAmelioration,
    AReceivedInBond,
    ADumpedToBulk,
    AInventoryGains,
    AWriteInIncrease,
    // Section A decreases
    ABottled,
    ARemovedTaxpaid,
    ATransfersInBond,
    ADistillingMaterial,
    AVinegarPlant,
    AUsedSweetening,
    AUsedWineSpirits,
    AUsedBlending,
    AUsedAmelioration,
    AUsedEffervescent,
    AUsedTesting,
    AWriteInDecrease,
    ALosses,
    AInventoryLosses,
    // Section B (bottled) increases
    BBottled,
    BReceivedInBond,
    BTaxpaidReturned,
    BWriteInIncrease,
    // Section B decreases
    BRemovedTaxpaid,
    BTransferredInBond,
    BDumpedToBulk,
    BTasting,
    BExport,
    BFamilyUse,
    BTesting,
    BWriteInDecrease,
    BBreakage,
    BInventoryShortage,
    // Juice and must (supporting schedule, not Part I)
    JuiceProduced,
    JuiceReceived,
    JuiceGain,
    JuiceFermented,
    JuiceRemoved,
    JuiceLoss,
}

impl Flow {
    pub const ALL: [Flow; 43] = [
        Flow::AProducedFermentation,
        Flow::AProducedSweetening,
        Flow::AProducedWineSpirits,
        Flow::AProducedBlending,
        Flow::AProducedAmelioration,
        Flow::AReceivedInBond,
        Flow::ADumpedToBulk,
        Flow::AInventoryGains,
        Flow::AWriteInIncrease,
        Flow::ABottled,
        Flow::ARemovedTaxpaid,
        Flow::ATransfersInBond,
        Flow::ADistillingMaterial,
        Flow::AVinegarPlant,
        Flow::AUsedSweetening,
        Flow::AUsedWineSpirits,
        Flow::AUsedBlending,
        Flow::AUsedAmelioration,
        Flow::AUsedEffervescent,
        Flow::AUsedTesting,
        Flow::AWriteInDecrease,
        Flow::ALosses,
        Flow::AInventoryLosses,
        Flow::BBottled,
        Flow::BReceivedInBond,
        Flow::BTaxpaidReturned,
        Flow::BWriteInIncrease,
        Flow::BRemovedTaxpaid,
        Flow::BTransferredInBond,
        Flow::BDumpedToBulk,
        Flow::BTasting,
        Flow::BExport,
        Flow::BFamilyUse,
        Flow::BTesting,
        Flow::BWriteInDecrease,
        Flow::BBreakage,
        Flow::BInventoryShortage,
        Flow::JuiceProduced,
        Flow::JuiceReceived,
        Flow::JuiceGain,
        Flow::JuiceFermented,
        Flow::JuiceRemoved,
        Flow::JuiceLoss,
    ];

    pub fn key(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default()
    }

    pub fn from_key(key: &str) -> Option<Flow> {
        serde_json::from_value(serde_json::Value::String(key.to_string())).ok()
    }

    /// Which section of Part I the flow belongs to; `None` for juice flows.
    pub fn section(self) -> Option<Section> {
        use Flow::*;
        match self {
            AProducedFermentation
            | AProducedSweetening
            | AProducedWineSpirits
            | AProducedBlending
            | AProducedAmelioration
            | AReceivedInBond
            | ADumpedToBulk
            | AInventoryGains
            | AWriteInIncrease
            | ABottled
            | ARemovedTaxpaid
            | ATransfersInBond
            | ADistillingMaterial
            | AVinegarPlant
            | AUsedSweetening
            | AUsedWineSpirits
            | AUsedBlending
            | AUsedAmelioration
            | AUsedEffervescent
            | AUsedTesting
            | AWriteInDecrease
            | ALosses
            | AInventoryLosses => Some(Section::A),
            BBottled | BReceivedInBond | BTaxpaidReturned | BWriteInIncrease | BRemovedTaxpaid
            | BTransferredInBond | BDumpedToBulk | BTasting | BExport | BFamilyUse | BTesting
            | BWriteInDecrease | BBreakage | BInventoryShortage => Some(Section::B),
            JuiceProduced | JuiceReceived | JuiceGain | JuiceFermented | JuiceRemoved
            | JuiceLoss => None,
        }
    }

    /// True when wine enters inventory through this flow (the flow side of
    /// the posting is negative).
    pub fn is_increase(self) -> bool {
        use Flow::*;
        matches!(
            self,
            AProducedFermentation
                | AProducedSweetening
                | AProducedWineSpirits
                | AProducedBlending
                | AProducedAmelioration
                | AReceivedInBond
                | ADumpedToBulk
                | AInventoryGains
                | AWriteInIncrease
                | BBottled
                | BReceivedInBond
                | BTaxpaidReturned
                | BWriteInIncrease
                | JuiceProduced
                | JuiceReceived
                | JuiceGain
        )
    }

    pub fn is_write_in(self) -> bool {
        matches!(
            self,
            Flow::AWriteInIncrease
                | Flow::AWriteInDecrease
                | Flow::BWriteInIncrease
                | Flow::BWriteInDecrease
        )
    }

    pub fn label(self) -> &'static str {
        use Flow::*;
        match self {
            AProducedFermentation => "Produced by fermentation",
            AProducedSweetening => "Produced by sweetening",
            AProducedWineSpirits => "Produced by addition of wine spirits",
            AProducedBlending => "Produced by blending",
            AProducedAmelioration => "Produced by amelioration",
            AReceivedInBond => "Received in bond",
            ADumpedToBulk => "Bottled wine dumped to bulk",
            AInventoryGains => "Inventory gains",
            AWriteInIncrease => "Write-in (bulk increase)",
            ABottled => "Bottled",
            ARemovedTaxpaid => "Removed taxpaid",
            ATransfersInBond => "Transfers in bond",
            ADistillingMaterial => "Removed for distilling material",
            AVinegarPlant => "Removed to vinegar plant",
            AUsedSweetening => "Used for sweetening",
            AUsedWineSpirits => "Used for addition of wine spirits",
            AUsedBlending => "Used for blending",
            AUsedAmelioration => "Used for amelioration",
            AUsedEffervescent => "Used for effervescent wine",
            AUsedTesting => "Used for testing",
            AWriteInDecrease => "Write-in (bulk decrease)",
            ALosses => "Losses (other than inventory)",
            AInventoryLosses => "Inventory losses",
            BBottled => "Bottled",
            BReceivedInBond => "Received in bond",
            BTaxpaidReturned => "Taxpaid wine returned to bond",
            BWriteInIncrease => "Write-in (bottled increase)",
            BRemovedTaxpaid => "Removed taxpaid",
            BTransferredInBond => "Transferred in bond",
            BDumpedToBulk => "Dumped to bulk",
            BTasting => "Used for tasting",
            BExport => "Removed for export",
            BFamilyUse => "Removed for family use",
            BTesting => "Used for testing",
            BWriteInDecrease => "Write-in (bottled decrease)",
            BBreakage => "Breakage",
            BInventoryShortage => "Inventory shortage",
            JuiceProduced => "Juice produced (crush/press)",
            JuiceReceived => "Juice received",
            JuiceGain => "Juice measurement gain",
            JuiceFermented => "Juice fermented into wine",
            JuiceRemoved => "Juice removed",
            JuiceLoss => "Juice losses (lees, pomace)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "account", rename_all = "snake_case")]
pub enum Account {
    Bulk {
        vessel_id: Id,
        lot_id: Id,
    },
    Bottled {
        lot_id: Id,
    },
    Flow {
        flow: Flow,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
}

impl Account {
    pub fn kind(&self) -> &'static str {
        match self {
            Account::Bulk { .. } => "bulk",
            Account::Bottled { .. } => "bottled",
            Account::Flow { .. } => "flow",
        }
    }

    fn flow(flow: Flow) -> Account {
        Account::Flow { flow, label: None }
    }

    fn write_in(flow: Flow, label: &str) -> Account {
        Account::Flow {
            flow,
            label: Some(label.trim().to_string()),
        }
    }

    fn holding(h: &Holding) -> Account {
        match h {
            Holding::Bulk { vessel_id, lot_id } => Account::Bulk {
                vessel_id: vessel_id.clone(),
                lot_id: lot_id.clone(),
            },
            Holding::Bottled { lot_id } => Account::Bottled {
                lot_id: lot_id.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posting {
    #[serde(flatten)]
    pub account: Account,
    pub class: TaxClass,
    pub amount: Gallons,
}

/// Label used when bulk wine is exported (the form has no fixed line for it).
pub const WRITE_IN_BULK_EXPORT: &str = "Removed for export";
/// Label used when a bottled count finds more wine than the book.
pub const WRITE_IN_BOTTLED_GAIN: &str = "Inventory gain (bottled)";

struct Builder {
    out: Vec<Posting>,
}

impl Builder {
    fn new() -> Self {
        Builder { out: Vec::new() }
    }

    fn post(&mut self, account: Account, class: TaxClass, amount: Gallons) {
        if !amount.is_zero() {
            self.out.push(Posting {
                account,
                class,
                amount,
            });
        }
    }

    fn bulk(&mut self, vessel_id: &str, lot_id: &str, class: TaxClass, amount: Gallons) {
        self.post(
            Account::Bulk {
                vessel_id: vessel_id.to_string(),
                lot_id: lot_id.to_string(),
            },
            class,
            amount,
        );
    }

    /// Wine entering inventory through `flow` (flow side is negative).
    fn source(&mut self, flow: Flow, class: TaxClass, amount: Gallons) {
        self.post(Account::flow(flow), class, -amount);
    }

    /// Wine leaving inventory through `flow` (flow side is positive).
    fn sink(&mut self, flow: Flow, class: TaxClass, amount: Gallons) {
        self.post(Account::flow(flow), class, amount);
    }

    /// Book the difference between what left and what arrived. A shortfall is
    /// a loss; a surplus is a measurement gain.
    fn shrink(&mut self, class: TaxClass, out: Gallons, arrived: Gallons) {
        let diff = out - arrived;
        if diff.is_positive() {
            let flow = if class.is_wine() {
                Flow::ALosses
            } else {
                Flow::JuiceLoss
            };
            self.sink(flow, class, diff);
        } else if diff.is_negative() {
            let flow = if class.is_wine() {
                Flow::AInventoryGains
            } else {
                Flow::JuiceGain
            };
            self.source(flow, class, -diff);
        }
    }
}

/// Wine flow for wine classes, juice flow for juice.
fn pick(class: TaxClass, wine: Flow, juice: Flow) -> Flow {
    if class.is_wine() { wine } else { juice }
}

/// The postings for one entry. Total: every op maps to balanced postings.
pub fn postings(entry: &Entry) -> Vec<Posting> {
    let mut b = Builder::new();
    match &entry.op {
        Op::Crush {
            lot_id,
            vessel_id,
            gallons,
            ..
        } => {
            b.bulk(vessel_id, lot_id, TaxClass::Juice, *gallons);
            b.source(Flow::JuiceProduced, TaxClass::Juice, *gallons);
        }
        Op::Press(t) | Op::Rack(t) => {
            b.bulk(&t.from_vessel_id, &t.lot_id, t.class, -t.gallons_out);
            let mut arrived = Gallons::ZERO;
            for d in &t.to {
                b.bulk(&d.vessel_id, &t.lot_id, t.class, d.gallons);
                arrived += d.gallons;
            }
            b.shrink(t.class, t.gallons_out, arrived);
        }
        Op::FermentComplete {
            vessel_id,
            lot_id,
            juice_gallons,
            wine_gallons,
            class,
            ..
        } => {
            b.bulk(vessel_id, lot_id, TaxClass::Juice, -*juice_gallons);
            b.sink(Flow::JuiceFermented, TaxClass::Juice, *juice_gallons);
            b.bulk(vessel_id, lot_id, *class, *wine_gallons);
            b.source(Flow::AProducedFermentation, *class, *wine_gallons);
        }
        Op::Blend {
            to_vessel_id,
            sources,
            result_lot_id,
            result_class,
            result_gallons,
            ..
        } => {
            let mut used_same_class = Gallons::ZERO;
            let mut produced_from_other = Gallons::ZERO;
            for s in sources {
                b.bulk(&s.vessel_id, &s.lot_id, s.class, -s.gallons);
                if s.class == *result_class {
                    used_same_class += s.gallons;
                } else {
                    // Crossing tax classes is what the blending lines report.
                    b.sink(
                        pick(s.class, Flow::AUsedBlending, Flow::JuiceFermented),
                        s.class,
                        s.gallons,
                    );
                    produced_from_other += s.gallons;
                }
            }
            b.bulk(to_vessel_id, result_lot_id, *result_class, *result_gallons);
            if !produced_from_other.is_zero() {
                b.source(
                    pick(*result_class, Flow::AProducedBlending, Flow::JuiceProduced),
                    *result_class,
                    produced_from_other,
                );
            }
            b.shrink(
                *result_class,
                used_same_class + produced_from_other,
                *result_gallons,
            );
        }
        Op::Treatment {
            treatment,
            vessel_id,
            lot_id,
            class_before,
            gallons_before,
            class_after,
            gallons_after,
            ..
        } => {
            let (used, produced) = match treatment {
                TreatmentKind::Sweetening => (Flow::AUsedSweetening, Flow::AProducedSweetening),
                TreatmentKind::WineSpirits => (Flow::AUsedWineSpirits, Flow::AProducedWineSpirits),
                TreatmentKind::Amelioration => {
                    (Flow::AUsedAmelioration, Flow::AProducedAmelioration)
                }
                TreatmentKind::Effervescent => {
                    (Flow::AUsedEffervescent, Flow::AProducedFermentation)
                }
            };
            if class_before.is_wine() && class_after.is_wine() {
                b.bulk(vessel_id, lot_id, *class_before, -*gallons_before);
                b.sink(used, *class_before, *gallons_before);
                b.bulk(vessel_id, lot_id, *class_after, *gallons_after);
                b.source(produced, *class_after, *gallons_after);
            } else {
                // Juice amelioration or chaptalization: the juice volume
                // changes but nothing is reported until it becomes wine.
                b.bulk(vessel_id, lot_id, *class_before, -*gallons_before);
                b.sink(Flow::JuiceRemoved, *class_before, *gallons_before);
                b.bulk(vessel_id, lot_id, *class_after, *gallons_after);
                b.source(Flow::JuiceReceived, *class_after, *gallons_after);
            }
        }
        Op::Bottle {
            vessel_id,
            lot_id,
            class,
            bulk_gallons,
            bottled_lot_id,
            bottled_gallons,
            ..
        } => {
            b.bulk(vessel_id, lot_id, *class, -*bulk_gallons);
            b.sink(Flow::ABottled, *class, *bottled_gallons);
            b.source(Flow::BBottled, *class, *bottled_gallons);
            b.post(
                Account::Bottled {
                    lot_id: bottled_lot_id.clone(),
                },
                *class,
                *bottled_gallons,
            );
            b.shrink(*class, *bulk_gallons, *bottled_gallons);
        }
        Op::Removal {
            holding,
            class,
            reason,
            gallons,
            ..
        } => {
            b.post(Account::holding(holding), *class, -*gallons);
            let account = removal_account(holding.is_bottled(), *class, *reason);
            b.post(account, *class, *gallons);
        }
        Op::Receipt {
            holding,
            class,
            reason,
            gallons,
            ..
        } => {
            b.post(Account::holding(holding), *class, *gallons);
            let flow = match (holding.is_bottled(), class.is_wine(), reason) {
                (_, false, _) => Flow::JuiceReceived,
                (false, true, _) => Flow::AReceivedInBond,
                (true, true, ReceiptReason::InBond) => Flow::BReceivedInBond,
                (true, true, ReceiptReason::TaxpaidReturned) => Flow::BTaxpaidReturned,
            };
            b.source(flow, *class, *gallons);
        }
        Op::Dump {
            lot_id,
            class,
            gallons,
            to_vessel_id,
            ..
        } => {
            b.post(
                Account::Bottled {
                    lot_id: lot_id.clone(),
                },
                *class,
                -*gallons,
            );
            b.sink(Flow::BDumpedToBulk, *class, *gallons);
            b.source(Flow::ADumpedToBulk, *class, *gallons);
            b.bulk(to_vessel_id, lot_id, *class, *gallons);
        }
        Op::Gauge {
            vessel_id,
            lot_id,
            class,
            book_gallons,
            measured_gallons,
            inventory,
        } => {
            let variance = *measured_gallons - *book_gallons;
            b.bulk(vessel_id, lot_id, *class, variance);
            if variance.is_positive() {
                b.source(
                    pick(*class, Flow::AInventoryGains, Flow::JuiceGain),
                    *class,
                    variance,
                );
            } else if variance.is_negative() {
                let flow = match (class.is_wine(), inventory) {
                    (false, _) => Flow::JuiceLoss,
                    (true, true) => Flow::AInventoryLosses,
                    (true, false) => Flow::ALosses,
                };
                b.sink(flow, *class, -variance);
            }
        }
        Op::BottledCount {
            lot_id,
            class,
            book_gallons,
            counted_gallons,
            ..
        } => {
            let variance = *counted_gallons - *book_gallons;
            b.post(
                Account::Bottled {
                    lot_id: lot_id.clone(),
                },
                *class,
                variance,
            );
            if variance.is_positive() {
                b.post(
                    Account::write_in(Flow::BWriteInIncrease, WRITE_IN_BOTTLED_GAIN),
                    *class,
                    -variance,
                );
            } else if variance.is_negative() {
                b.sink(Flow::BInventoryShortage, *class, -variance);
            }
        }
        Op::WriteIn {
            section,
            increase,
            label,
            holding,
            class,
            gallons,
        } => {
            let flow = match (section, increase) {
                (Section::A, true) => Flow::AWriteInIncrease,
                (Section::A, false) => Flow::AWriteInDecrease,
                (Section::B, true) => Flow::BWriteInIncrease,
                (Section::B, false) => Flow::BWriteInDecrease,
            };
            let signed = if *increase { *gallons } else { -*gallons };
            b.post(Account::holding(holding), *class, signed);
            if class.is_wine() {
                b.post(Account::write_in(flow, label), *class, -signed);
            } else {
                let jf = if *increase {
                    Flow::JuiceReceived
                } else {
                    Flow::JuiceRemoved
                };
                b.post(Account::flow(jf), *class, -signed);
            }
        }
    }
    b.out
}

/// Where a removal goes on the form. Combinations the form has no line for
/// become a write-in carrying the reason as its label.
pub fn removal_account(bottled: bool, class: TaxClass, reason: RemovalReason) -> Account {
    use RemovalReason::*;
    if !class.is_wine() {
        return match reason {
            Casualty => Account::flow(Flow::JuiceLoss),
            _ => Account::flow(Flow::JuiceRemoved),
        };
    }
    let flow = if bottled {
        match reason {
            Taxpaid => Some(Flow::BRemovedTaxpaid),
            TransferInBond => Some(Flow::BTransferredInBond),
            Tasting => Some(Flow::BTasting),
            Export => Some(Flow::BExport),
            FamilyUse => Some(Flow::BFamilyUse),
            Testing => Some(Flow::BTesting),
            Breakage | Casualty => Some(Flow::BBreakage),
            DistillingMaterial | Vinegar => None,
        }
    } else {
        match reason {
            Taxpaid => Some(Flow::ARemovedTaxpaid),
            TransferInBond => Some(Flow::ATransfersInBond),
            DistillingMaterial => Some(Flow::ADistillingMaterial),
            Vinegar => Some(Flow::AVinegarPlant),
            Testing => Some(Flow::AUsedTesting),
            Casualty => Some(Flow::ALosses),
            Export => None,
            Tasting | FamilyUse | Breakage => None,
        }
    };
    match flow {
        Some(f) => Account::flow(f),
        None if !bottled && reason == Export => {
            Account::write_in(Flow::AWriteInDecrease, WRITE_IN_BULK_EXPORT)
        }
        None => Account::write_in(
            if bottled {
                Flow::BWriteInDecrease
            } else {
                Flow::AWriteInDecrease
            },
            reason.label(),
        ),
    }
}

/// Is this removal reason meaningful for the holding? Used by the UI and the
/// command layer to offer the right choices.
pub fn removal_allowed(bottled: bool, reason: RemovalReason) -> bool {
    use RemovalReason::*;
    if bottled {
        !matches!(reason, DistillingMaterial | Vinegar)
    } else {
        !matches!(reason, Tasting | FamilyUse | Breakage)
    }
}

/// Sum of postings per tax class; all zero for a balanced entry.
pub fn imbalance(postings: &[Posting]) -> BTreeMap<TaxClass, Gallons> {
    let mut sums: BTreeMap<TaxClass, Gallons> = BTreeMap::new();
    for p in postings {
        *sums.entry(p.class).or_default() += p.amount;
    }
    sums.retain(|_, v| !v.is_zero());
    sums
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use chrono::NaiveDate;

    fn g(x: i64) -> Gallons {
        Gallons::whole(x)
    }

    fn entry(op: Op) -> Entry {
        Entry {
            id: "e".into(),
            date: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            note: String::new(),
            author: String::new(),
            op,
        }
    }

    fn flow_total(ps: &[Posting], flow: Flow) -> Gallons {
        ps.iter()
            .filter(|p| matches!(&p.account, Account::Flow { flow: f, .. } if *f == flow))
            .map(|p| p.amount)
            .sum()
    }

    fn all_ops() -> Vec<Op> {
        let c = TaxClass::NotOver16;
        vec![
            Op::Crush {
                lot_id: "L".into(),
                lot_code: "25CS".into(),
                vintage: 2025,
                vessel_id: "F1".into(),
                gallons: g(800),
                blocks: vec![],
            },
            Op::Rack(Transfer {
                lot_id: "L".into(),
                class: c,
                from_vessel_id: "T1".into(),
                gallons_out: g(1000),
                to: vec![
                    Dest {
                        vessel_id: "T2".into(),
                        gallons: g(600),
                    },
                    Dest {
                        vessel_id: "T3".into(),
                        gallons: g(385),
                    },
                ],
            }),
            Op::FermentComplete {
                vessel_id: "F1".into(),
                lot_id: "L".into(),
                juice_gallons: g(800),
                wine_gallons: g(760),
                class: c,
                abv: Some(13.8),
            },
            Op::Blend {
                to_vessel_id: "T9".into(),
                sources: vec![
                    BlendSource {
                        vessel_id: "T1".into(),
                        lot_id: "A".into(),
                        class: c,
                        gallons: g(500),
                    },
                    BlendSource {
                        vessel_id: "T2".into(),
                        lot_id: "B".into(),
                        class: TaxClass::Over16To21,
                        gallons: g(100),
                    },
                ],
                result_lot_id: "AB".into(),
                result_lot_code: "AB".into(),
                new_lot: true,
                result_class: TaxClass::Over16To21,
                result_gallons: g(598),
            },
            Op::Treatment {
                treatment: TreatmentKind::WineSpirits,
                vessel_id: "T4".into(),
                lot_id: "P".into(),
                class_before: c,
                gallons_before: g(200),
                class_after: TaxClass::Over16To21,
                gallons_after: g(230),
                material: None,
            },
            Op::Bottle {
                vessel_id: "T2".into(),
                lot_id: "L".into(),
                class: c,
                bulk_gallons: g(300),
                bottled_lot_id: "BL".into(),
                bottled_lot_code: "BL".into(),
                bottle_ml: 750,
                bottles: 1500,
                bottled_gallons: Gallons::from_bottles(1500, 750),
            },
            Op::Removal {
                holding: Holding::Bottled {
                    lot_id: "BL".into(),
                },
                class: c,
                reason: RemovalReason::Taxpaid,
                gallons: g(50),
                bottles: None,
            },
            Op::Removal {
                holding: Holding::Bulk {
                    vessel_id: "T3".into(),
                    lot_id: "L".into(),
                },
                class: c,
                reason: RemovalReason::Export,
                gallons: g(20),
                bottles: None,
            },
            Op::Receipt {
                holding: Holding::Bulk {
                    vessel_id: "T7".into(),
                    lot_id: "R".into(),
                },
                new_lot: true,
                lot_code: "R".into(),
                class: c,
                reason: ReceiptReason::InBond,
                gallons: g(400),
                bottles: None,
                bottle_ml: None,
                from_name: "Valley Custom Crush".into(),
            },
            Op::Dump {
                lot_id: "BL".into(),
                class: c,
                bottles: 24,
                gallons: Gallons::from_bottles(24, 750),
                to_vessel_id: "T8".into(),
            },
            Op::Gauge {
                vessel_id: "T3".into(),
                lot_id: "L".into(),
                class: c,
                book_gallons: g(365),
                measured_gallons: g(361),
                inventory: false,
            },
            Op::BottledCount {
                lot_id: "BL".into(),
                class: c,
                book_gallons: g(200),
                counted_bottles: 760,
                counted_gallons: Gallons::from_bottles(760, 750),
            },
            Op::WriteIn {
                section: Section::A,
                increase: false,
                label: "Returned to fermenter".into(),
                holding: Holding::Bulk {
                    vessel_id: "T3".into(),
                    lot_id: "L".into(),
                },
                class: c,
                gallons: g(10),
            },
        ]
    }

    #[test]
    fn every_op_balances_per_class() {
        for op in all_ops() {
            let ps = postings(&entry(op.clone()));
            assert!(imbalance(&ps).is_empty(), "{op:?} unbalanced: {ps:?}");
            assert!(!ps.is_empty());
        }
    }

    #[test]
    fn rack_books_lees_as_loss() {
        let ps = postings(&entry(all_ops()[1].clone()));
        assert_eq!(flow_total(&ps, Flow::ALosses), g(15));
    }

    #[test]
    fn blend_across_classes_uses_blending_lines() {
        let ps = postings(&entry(all_ops()[3].clone()));
        assert_eq!(flow_total(&ps, Flow::AUsedBlending), g(500));
        assert_eq!(flow_total(&ps, Flow::AProducedBlending), -g(500));
        // 100 gal of the result class blended + 500 produced, 598 in tank.
        assert_eq!(flow_total(&ps, Flow::ALosses), g(2));
    }

    #[test]
    fn same_class_blend_reports_only_losses() {
        let op = Op::Blend {
            to_vessel_id: "T9".into(),
            sources: vec![
                BlendSource {
                    vessel_id: "T1".into(),
                    lot_id: "A".into(),
                    class: TaxClass::NotOver16,
                    gallons: g(300),
                },
                BlendSource {
                    vessel_id: "T2".into(),
                    lot_id: "B".into(),
                    class: TaxClass::NotOver16,
                    gallons: g(200),
                },
            ],
            result_lot_id: "AB".into(),
            result_lot_code: "AB".into(),
            new_lot: true,
            result_class: TaxClass::NotOver16,
            result_gallons: g(497),
        };
        let ps = postings(&entry(op));
        assert_eq!(flow_total(&ps, Flow::AUsedBlending), Gallons::ZERO);
        assert_eq!(flow_total(&ps, Flow::ALosses), g(3));
        assert!(imbalance(&ps).is_empty());
    }

    #[test]
    fn bottling_moves_wine_between_sections() {
        let ps = postings(&entry(all_ops()[5].clone()));
        let bottled = Gallons::from_bottles(1500, 750);
        assert_eq!(flow_total(&ps, Flow::ABottled), bottled);
        assert_eq!(flow_total(&ps, Flow::BBottled), -bottled);
        assert_eq!(flow_total(&ps, Flow::ALosses), g(300) - bottled);
    }

    #[test]
    fn bulk_export_is_a_write_in() {
        let acct = removal_account(false, TaxClass::NotOver16, RemovalReason::Export);
        assert_eq!(
            acct,
            Account::Flow {
                flow: Flow::AWriteInDecrease,
                label: Some(WRITE_IN_BULK_EXPORT.into())
            }
        );
        assert!(!removal_allowed(false, RemovalReason::Tasting));
        assert!(removal_allowed(true, RemovalReason::Tasting));
    }

    #[test]
    fn flow_keys_round_trip() {
        for f in Flow::ALL {
            assert_eq!(Flow::from_key(&f.key()), Some(f));
        }
        assert_eq!(Flow::from_key("juice_loss"), Some(Flow::JuiceLoss));
    }
}
