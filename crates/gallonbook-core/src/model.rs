//! Domain types: the winery, its vessels and vineyard blocks, cellar entries
//! and the events that record every change to the book.

use crate::class::TaxClass;
use crate::units::{Gallons, Precision};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub type Id = String;

pub fn new_id() -> Id {
    uuid::Uuid::now_v7().to_string()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    Monthly,
    Quarterly,
    #[default]
    Annual,
}

impl Frequency {
    pub fn label(self) -> &'static str {
        match self {
            Frequency::Monthly => "Monthly",
            Frequency::Quarterly => "Quarterly",
            Frequency::Annual => "Annual",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address {
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
}

/// Proprietor details printed in the report header, plus book preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Winery {
    /// Operating name of the bonded winery.
    pub name: String,
    /// Proprietor (legal entity) if different from the operating name.
    pub proprietor: String,
    /// TTB registry number, e.g. `BW-CA-21345`.
    pub registry_number: String,
    /// Employer identification number.
    pub ein: String,
    pub address: Address,
    pub phone: String,
    pub email: String,
    pub report_frequency: Frequency,
    pub precision: Precision,
    /// Highlight transfer losses above this percentage of the volume moved.
    pub loss_alert_percent: f64,
    /// Name of the person who usually signs the report.
    pub signer: String,
}

impl Default for Winery {
    fn default() -> Self {
        Winery {
            name: String::new(),
            proprietor: String::new(),
            registry_number: String::new(),
            ein: String::new(),
            address: Address::default(),
            phone: String::new(),
            email: String::new(),
            report_frequency: Frequency::Annual,
            precision: Precision::Whole,
            loss_alert_percent: 2.0,
            signer: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VesselKind {
    #[default]
    Tank,
    Fermenter,
    Barrel,
    Tote,
    Keg,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vessel {
    pub id: Id,
    /// Short code painted on the vessel, e.g. `T4` or `B-112`.
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: VesselKind,
    pub capacity: Gallons,
    #[serde(default)]
    pub location: String,
    #[serde(default = "yes")]
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: Id,
    /// Block code, e.g. `HS-3`.
    pub code: String,
    pub vineyard: String,
    pub variety: String,
    /// American Viticultural Area, if the block lies in one.
    #[serde(default)]
    pub ava: String,
    #[serde(default)]
    pub county: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub acres: Option<f64>,
    /// Grower if the fruit is purchased; empty for estate fruit.
    #[serde(default)]
    pub grower: String,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

/// Where a quantity of wine sits: in a vessel (bulk) or as bottled stock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Holding {
    Bulk { vessel_id: Id, lot_id: Id },
    Bottled { lot_id: Id },
}

impl Holding {
    pub fn lot_id(&self) -> &str {
        match self {
            Holding::Bulk { lot_id, .. } | Holding::Bottled { lot_id } => lot_id,
        }
    }

    pub fn is_bottled(&self) -> bool {
        matches!(self, Holding::Bottled { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockShare {
    pub block_id: Id,
    pub tons: f64,
    /// Juice credited to this block (pro rata by weight).
    pub gallons: Gallons,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dest {
    pub vessel_id: Id,
    pub gallons: Gallons,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transfer {
    pub lot_id: Id,
    pub class: TaxClass,
    pub from_vessel_id: Id,
    /// Volume that left the source vessel.
    pub gallons_out: Gallons,
    /// Volume that arrived in each destination.
    pub to: Vec<Dest>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlendSource {
    pub vessel_id: Id,
    pub lot_id: Id,
    pub class: TaxClass,
    pub gallons: Gallons,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreatmentKind {
    Sweetening,
    WineSpirits,
    Amelioration,
    /// Still wine made into sparkling or artificially carbonated wine.
    Effervescent,
}

impl TreatmentKind {
    pub fn label(self) -> &'static str {
        match self {
            TreatmentKind::Sweetening => "Sweetening",
            TreatmentKind::WineSpirits => "Addition of wine spirits",
            TreatmentKind::Amelioration => "Amelioration",
            TreatmentKind::Effervescent => "Made effervescent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub quantity: f64,
    pub unit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalReason {
    Taxpaid,
    TransferInBond,
    DistillingMaterial,
    Vinegar,
    Testing,
    Tasting,
    Export,
    FamilyUse,
    Breakage,
    /// Spill, equipment failure or other casualty loss.
    Casualty,
}

impl RemovalReason {
    pub fn label(self) -> &'static str {
        match self {
            RemovalReason::Taxpaid => "Removed taxpaid",
            RemovalReason::TransferInBond => "Transferred in bond",
            RemovalReason::DistillingMaterial => "Removed for distilling material",
            RemovalReason::Vinegar => "Removed to vinegar plant",
            RemovalReason::Testing => "Used for testing",
            RemovalReason::Tasting => "Used for tasting",
            RemovalReason::Export => "Removed for export",
            RemovalReason::FamilyUse => "Removed for family use",
            RemovalReason::Breakage => "Breakage",
            RemovalReason::Casualty => "Casualty loss",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptReason {
    InBond,
    TaxpaidReturned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    A,
    B,
}

/// One cellar operation. Every variant records explicit volumes, lots and
/// tax classes, so turning it into ledger postings needs no other state and
/// two devices replaying the same entries always reach the same ledger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Op {
    /// Fruit crushed (or pressed whole-cluster) into juice or must.
    Crush {
        lot_id: Id,
        lot_code: String,
        vintage: i32,
        vessel_id: Id,
        gallons: Gallons,
        blocks: Vec<BlockShare>,
    },
    Press(Transfer),
    Rack(Transfer),
    /// Fermentation finished: juice becomes wine of a tax class.
    FermentComplete {
        vessel_id: Id,
        lot_id: Id,
        juice_gallons: Gallons,
        wine_gallons: Gallons,
        class: TaxClass,
        abv: Option<f64>,
    },
    Blend {
        to_vessel_id: Id,
        sources: Vec<BlendSource>,
        result_lot_id: Id,
        result_lot_code: String,
        new_lot: bool,
        result_class: TaxClass,
        result_gallons: Gallons,
    },
    Treatment {
        treatment: TreatmentKind,
        vessel_id: Id,
        lot_id: Id,
        class_before: TaxClass,
        gallons_before: Gallons,
        class_after: TaxClass,
        gallons_after: Gallons,
        material: Option<Material>,
    },
    Bottle {
        vessel_id: Id,
        lot_id: Id,
        class: TaxClass,
        bulk_gallons: Gallons,
        bottled_lot_id: Id,
        bottled_lot_code: String,
        bottle_ml: u32,
        bottles: i64,
        bottled_gallons: Gallons,
    },
    Removal {
        holding: Holding,
        class: TaxClass,
        reason: RemovalReason,
        gallons: Gallons,
        bottles: Option<i64>,
    },
    Receipt {
        holding: Holding,
        new_lot: bool,
        lot_code: String,
        class: TaxClass,
        reason: ReceiptReason,
        gallons: Gallons,
        bottles: Option<i64>,
        bottle_ml: Option<u32>,
        from_name: String,
    },
    /// Bottled wine emptied back into a vessel.
    Dump {
        lot_id: Id,
        class: TaxClass,
        bottles: i64,
        gallons: Gallons,
        to_vessel_id: Id,
    },
    /// Measured volume of a vessel against the book volume.
    Gauge {
        vessel_id: Id,
        lot_id: Id,
        class: TaxClass,
        book_gallons: Gallons,
        measured_gallons: Gallons,
        /// Physical inventory (reported as inventory loss) rather than a
        /// routine dip (reported as an operating loss).
        inventory: bool,
    },
    /// Physical count of bottled stock against the book.
    BottledCount {
        lot_id: Id,
        class: TaxClass,
        book_gallons: Gallons,
        counted_bottles: i64,
        counted_gallons: Gallons,
    },
    /// Anything that belongs on a write-in line of the form.
    WriteIn {
        section: Section,
        increase: bool,
        label: String,
        holding: Holding,
        class: TaxClass,
        gallons: Gallons,
    },
}

impl Op {
    pub fn kind(&self) -> &'static str {
        match self {
            Op::Crush { .. } => "crush",
            Op::Press(_) => "press",
            Op::Rack(_) => "rack",
            Op::FermentComplete { .. } => "ferment_complete",
            Op::Blend { .. } => "blend",
            Op::Treatment { .. } => "treatment",
            Op::Bottle { .. } => "bottle",
            Op::Removal { .. } => "removal",
            Op::Receipt { .. } => "receipt",
            Op::Dump { .. } => "dump",
            Op::Gauge { .. } => "gauge",
            Op::BottledCount { .. } => "bottled_count",
            Op::WriteIn { .. } => "write_in",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Id,
    pub date: NaiveDate,
    #[serde(default)]
    pub note: String,
    /// Who logged it (free text; cellar hand initials are fine).
    #[serde(default)]
    pub author: String,
    #[serde(flatten)]
    pub op: Op,
}

/// A report marked as filed, with the values as filed. Later corrections to
/// the cellar log are compared against this snapshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filing {
    pub period_key: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub filed_on: NaiveDate,
    #[serde(default)]
    pub note: String,
    /// `section -> line number -> six column values` in reporting units.
    #[serde(deserialize_with = "line_values")]
    pub values: LineValues,
    pub precision: Precision,
}

pub type LineValues = std::collections::BTreeMap<String, std::collections::BTreeMap<u8, [i64; 6]>>;

/// JSON object keys are strings. Read line numbers from them explicitly so
/// filings also decode when serde buffers the event (adjacently tagged enums
/// whose `data` arrives before `type`, as in sync payloads).
fn line_values<'de, D: serde::Deserializer<'de>>(d: D) -> Result<LineValues, D::Error> {
    use serde::de::Error;
    let raw: std::collections::BTreeMap<String, std::collections::BTreeMap<String, [i64; 6]>> =
        Deserialize::deserialize(d)?;
    raw.into_iter()
        .map(|(section, lines)| {
            let lines = lines
                .into_iter()
                .map(|(k, v)| k.parse::<u8>().map(|k| (k, v)).map_err(D::Error::custom))
                .collect::<Result<_, _>>()?;
            Ok((section, lines))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum EventBody {
    WineryUpdated(Winery),
    VesselUpserted(Vessel),
    BlockUpserted(Block),
    EntryRecorded(Entry),
    EntryVoided { entry_id: Id, reason: String },
    ReportFiled(Filing),
}

impl EventBody {
    pub fn type_name(&self) -> &'static str {
        match self {
            EventBody::WineryUpdated(_) => "winery_updated",
            EventBody::VesselUpserted(_) => "vessel_upserted",
            EventBody::BlockUpserted(_) => "block_upserted",
            EventBody::EntryRecorded(_) => "entry_recorded",
            EventBody::EntryVoided { .. } => "entry_voided",
            EventBody::ReportFiled(_) => "report_filed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Id,
    pub hlc: String,
    pub device: String,
    pub body: EventBody,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_json_shape() {
        let e = Entry {
            id: "e1".into(),
            date: NaiveDate::from_ymd_opt(2026, 9, 14).unwrap(),
            note: "lees".into(),
            author: "MR".into(),
            op: Op::Rack(Transfer {
                lot_id: "l1".into(),
                class: TaxClass::NotOver16,
                from_vessel_id: "t1".into(),
                gallons_out: Gallons::whole(500),
                to: vec![Dest {
                    vessel_id: "t2".into(),
                    gallons: Gallons::whole(490),
                }],
            }),
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["kind"], "rack");
        assert_eq!(v["date"], "2026-09-14");
        assert_eq!(v["gallons_out"], 500.0);
        let back: Entry = serde_json::from_value(v).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn event_body_tagging() {
        let b = EventBody::EntryVoided {
            entry_id: "e1".into(),
            reason: "typo".into(),
        };
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["type"], "entry_voided");
        assert_eq!(v["data"]["entry_id"], "e1");
    }
}
