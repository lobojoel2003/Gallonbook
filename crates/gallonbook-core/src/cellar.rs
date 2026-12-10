//! Cellar commands. The UI sends short "intents" (rack 480 gallons from T4
//! into T6); this module checks them against the book, fills in the lot,
//! tax class and book volumes, and records a fully explicit entry.

use crate::class::TaxClass;
use crate::error::{Error, Result, invalid};
use crate::ledger::{self, Account};
use crate::model::*;
use crate::store::{Balance, Book};
use crate::units::Gallons;
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub struct Common {
    pub date: NaiveDate,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub author: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BlockTons {
    pub block_id: Id,
    pub tons: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SourceIntent {
    pub vessel_id: Id,
    /// Omit to take everything in the vessel.
    #[serde(default)]
    pub gallons: Option<Gallons>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    Crush {
        #[serde(flatten)]
        common: Common,
        vessel_id: Id,
        gallons: Gallons,
        lot_code: String,
        #[serde(default)]
        vintage: Option<i32>,
        blocks: Vec<BlockTons>,
    },
    Press {
        #[serde(flatten)]
        common: Common,
        from_vessel_id: Id,
        #[serde(default)]
        gallons_out: Option<Gallons>,
        to: Vec<Dest>,
    },
    Rack {
        #[serde(flatten)]
        common: Common,
        from_vessel_id: Id,
        #[serde(default)]
        gallons_out: Option<Gallons>,
        to: Vec<Dest>,
    },
    FermentComplete {
        #[serde(flatten)]
        common: Common,
        vessel_id: Id,
        wine_gallons: Gallons,
        #[serde(default)]
        abv: Option<f64>,
        #[serde(default)]
        class: Option<TaxClass>,
    },
    Blend {
        #[serde(flatten)]
        common: Common,
        to_vessel_id: Id,
        sources: Vec<SourceIntent>,
        /// Measured volume in the destination after blending.
        gallons_after: Gallons,
        /// New lot code; omit to fold the sources into the lot already in
        /// the destination (topping).
        #[serde(default)]
        lot_code: Option<String>,
        #[serde(default)]
        class: Option<TaxClass>,
    },
    Treatment {
        #[serde(flatten)]
        common: Common,
        treatment: TreatmentKind,
        vessel_id: Id,
        gallons_after: Gallons,
        #[serde(default)]
        class_after: Option<TaxClass>,
        #[serde(default)]
        material: Option<Material>,
    },
    Bottle {
        #[serde(flatten)]
        common: Common,
        vessel_id: Id,
        /// Bulk volume drawn; omit to empty the vessel.
        #[serde(default)]
        bulk_gallons: Option<Gallons>,
        bottle_ml: u32,
        bottles: i64,
        lot_code: String,
    },
    Removal {
        #[serde(flatten)]
        common: Common,
        #[serde(default)]
        vessel_id: Option<Id>,
        /// Bottled lot, when removing bottled wine.
        #[serde(default)]
        lot_id: Option<Id>,
        reason: RemovalReason,
        #[serde(default)]
        gallons: Option<Gallons>,
        #[serde(default)]
        bottles: Option<i64>,
    },
    Receipt {
        #[serde(flatten)]
        common: Common,
        #[serde(default)]
        vessel_id: Option<Id>,
        /// Existing lot to add to (bottled returns); omit for a new lot.
        #[serde(default)]
        lot_id: Option<Id>,
        #[serde(default)]
        lot_code: Option<String>,
        #[serde(default)]
        class: Option<TaxClass>,
        reason: ReceiptReason,
        #[serde(default)]
        gallons: Option<Gallons>,
        #[serde(default)]
        bottles: Option<i64>,
        #[serde(default)]
        bottle_ml: Option<u32>,
        #[serde(default)]
        from_name: String,
    },
    Dump {
        #[serde(flatten)]
        common: Common,
        lot_id: Id,
        bottles: i64,
        to_vessel_id: Id,
    },
    Gauge {
        #[serde(flatten)]
        common: Common,
        vessel_id: Id,
        measured_gallons: Gallons,
        #[serde(default)]
        inventory: bool,
    },
    BottledCount {
        #[serde(flatten)]
        common: Common,
        lot_id: Id,
        counted_bottles: i64,
    },
    WriteIn {
        #[serde(flatten)]
        common: Common,
        section: Section,
        increase: bool,
        label: String,
        #[serde(default)]
        vessel_id: Option<Id>,
        #[serde(default)]
        lot_id: Option<Id>,
        gallons: Gallons,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Recorded {
    pub entry: Entry,
    pub postings: Vec<ledger::Posting>,
    /// Loss (positive) or gain (negative) booked by the entry, for the
    /// same-day reconciliation banner.
    pub variance: Gallons,
    pub variance_percent: f64,
    pub warnings: Vec<String>,
}

struct Content {
    lot_id: Id,
    class: TaxClass,
    gallons: Gallons,
}

impl Book {
    fn vessel_label(&self, id: &str) -> String {
        self.vessel(id)
            .map(|v| v.code)
            .unwrap_or_else(|_| id.to_string())
    }

    /// Balances in one vessel as of the end of `date`.
    pub fn vessel_contents(
        &self,
        vessel_id: &str,
        date: Option<NaiveDate>,
    ) -> Result<Vec<Balance>> {
        Ok(self
            .balances(date)?
            .into_iter()
            .filter(|b| b.account == "bulk" && b.vessel_id.as_deref() == Some(vessel_id))
            .collect())
    }

    fn single_content(&self, vessel_id: &str, date: NaiveDate) -> Result<Option<Content>> {
        let contents = self.vessel_contents(vessel_id, Some(date))?;
        match contents.len() {
            0 => Ok(None),
            1 => {
                let b = &contents[0];
                if b.gallons.is_negative() {
                    return invalid(format!(
                        "{} shows a negative book volume ({} gal); record a gauge to correct it",
                        self.vessel_label(vessel_id),
                        b.gallons
                    ));
                }
                Ok(Some(Content {
                    lot_id: b.lot_id.clone(),
                    class: b.class,
                    gallons: b.gallons,
                }))
            }
            _ => invalid(format!(
                "{} holds more than one lot or tax class; gauge or blend it first",
                self.vessel_label(vessel_id)
            )),
        }
    }

    fn require_content(&self, vessel_id: &str, date: NaiveDate) -> Result<Content> {
        self.vessel(vessel_id)?;
        self.single_content(vessel_id, date)?.ok_or_else(|| {
            Error::Invalid(format!(
                "{} is empty on {date}",
                self.vessel_label(vessel_id)
            ))
        })
    }

    fn check_withdraw(
        &self,
        vessel_id: Option<&str>,
        lot_id: &str,
        class: TaxClass,
        date: NaiveDate,
        gallons: Gallons,
    ) -> Result<()> {
        let account = if vessel_id.is_some() {
            "bulk"
        } else {
            "bottled"
        };
        let available = self.available(account, vessel_id, lot_id, class, date)?;
        if gallons > available {
            let what = match vessel_id {
                Some(v) => self.vessel_label(v),
                None => self.lot(lot_id).map(|l| l.code).unwrap_or_default(),
            };
            return invalid(format!(
                "{what} has {available} gal on the book for {date} (after later entries); \
                 {gallons} gal is more than that. Record a gauge if the tank holds more."
            ));
        }
        Ok(())
    }

    fn check_destination(
        &self,
        vessel_id: &str,
        lot_id: &str,
        class: TaxClass,
        date: NaiveDate,
        adding: Gallons,
        warnings: &mut Vec<String>,
    ) -> Result<()> {
        let vessel = self.vessel(vessel_id)?;
        let contents = self.vessel_contents(vessel_id, Some(date))?;
        let mut current = Gallons::ZERO;
        for b in &contents {
            if b.lot_id != lot_id || b.class != class {
                let code = self.lot(&b.lot_id).map(|l| l.code).unwrap_or_default();
                return invalid(format!(
                    "{} already holds lot {code}; use Blend to combine different lots",
                    vessel.code
                ));
            }
            current += b.gallons;
        }
        if vessel.capacity.is_positive() {
            let after = current + adding;
            if after > vessel.capacity.scale(1.02) {
                return invalid(format!(
                    "{} holds {} gal; {after} gal would overfill it",
                    vessel.code, vessel.capacity
                ));
            }
            if after > vessel.capacity {
                warnings.push(format!("{} is above its rated capacity", vessel.code));
            }
        }
        if !vessel.active {
            warnings.push(format!("{} is marked inactive", vessel.code));
        }
        Ok(())
    }

    fn check_new_lot_code(&self, code: &str) -> Result<String> {
        let code = code.trim();
        if code.is_empty() {
            return invalid("lot code is required");
        }
        if self.lot_by_code(code)?.is_some() {
            return invalid(format!("lot code {code} is already used"));
        }
        Ok(code.to_string())
    }

    fn check_date(&self, date: NaiveDate, warnings: &mut Vec<String>) -> Result<()> {
        let today = Local::now().date_naive();
        if date > today + chrono::Duration::days(1) {
            return invalid(format!("{date} is in the future"));
        }
        for f in self.filings()? {
            if date >= f.start && date <= f.end {
                warnings.push(format!(
                    "This entry falls in {} which was already filed on {}; an amended report may be needed",
                    f.period_key, f.filed_on
                ));
            }
        }
        Ok(())
    }

    /// Validate an intent and record it as an entry.
    pub fn record(&mut self, intent: Intent) -> Result<Recorded> {
        let mut warnings = Vec::new();
        let (common, op) = self.resolve(intent, &mut warnings)?;
        self.check_date(common.date, &mut warnings)?;
        let entry = Entry {
            id: new_id(),
            date: common.date,
            note: common.note.trim().to_string(),
            author: common.author.trim().to_string(),
            op,
        };
        let postings = ledger::postings(&entry);
        debug_assert!(ledger::imbalance(&postings).is_empty());
        let (variance, moved) = variance_of(&entry, &postings);
        let variance_percent = if moved.is_positive() {
            variance.as_f64() / moved.as_f64() * 100.0
        } else {
            0.0
        };
        let alert = self.winery()?.loss_alert_percent;
        if variance.is_positive() && alert > 0.0 && variance_percent > alert {
            warnings.push(format!(
                "Loss of {variance} gal is {variance_percent:.1}% of the volume moved (alert above {alert}%)"
            ));
        }
        self.append(EventBody::EntryRecorded(entry.clone()))?;
        Ok(Recorded {
            entry,
            postings,
            variance,
            variance_percent,
            warnings,
        })
    }

    fn resolve(&self, intent: Intent, warnings: &mut Vec<String>) -> Result<(Common, Op)> {
        Ok(match intent {
            Intent::Crush {
                common,
                vessel_id,
                gallons,
                lot_code,
                vintage,
                blocks,
            } => {
                if !gallons.is_positive() {
                    return invalid("juice volume must be positive");
                }
                if blocks.is_empty() {
                    return invalid("pick at least one vineyard block");
                }
                let total_tons: f64 = blocks.iter().map(|b| b.tons.max(0.0)).sum();
                if total_tons <= 0.0 {
                    return invalid("enter the tons crushed for each block");
                }
                let known = self.block_map()?;
                for b in &blocks {
                    if !known.contains_key(&b.block_id) {
                        return Err(Error::NotFound(format!("block {}", b.block_id)));
                    }
                }
                let code = self.check_new_lot_code(&lot_code)?;
                let lot_id = new_id();
                self.vessel(&vessel_id)?;
                if self.single_content(&vessel_id, common.date)?.is_some() {
                    return invalid(format!("{} is not empty", self.vessel_label(&vessel_id)));
                }
                self.check_destination(
                    &vessel_id,
                    &lot_id,
                    TaxClass::Juice,
                    common.date,
                    gallons,
                    warnings,
                )?;
                // Credit juice to blocks pro rata by weight; the last block
                // absorbs rounding so shares sum exactly.
                let mut shares = Vec::new();
                let mut assigned = Gallons::ZERO;
                for (i, b) in blocks.iter().enumerate() {
                    let g = if i + 1 == blocks.len() {
                        gallons - assigned
                    } else {
                        gallons.scale(b.tons.max(0.0) / total_tons)
                    };
                    assigned += g;
                    shares.push(BlockShare {
                        block_id: b.block_id.clone(),
                        tons: b.tons,
                        gallons: g,
                    });
                }
                let vintage = vintage.unwrap_or_else(|| {
                    use chrono::Datelike;
                    common.date.year()
                });
                (
                    common,
                    Op::Crush {
                        lot_id,
                        lot_code: code,
                        vintage,
                        vessel_id,
                        gallons,
                        blocks: shares,
                    },
                )
            }
            Intent::Press {
                common,
                from_vessel_id,
                gallons_out,
                to,
            } => {
                let t = self.transfer(&common, from_vessel_id, gallons_out, to, warnings)?;
                (common, Op::Press(t))
            }
            Intent::Rack {
                common,
                from_vessel_id,
                gallons_out,
                to,
            } => {
                let t = self.transfer(&common, from_vessel_id, gallons_out, to, warnings)?;
                (common, Op::Rack(t))
            }
            Intent::FermentComplete {
                common,
                vessel_id,
                wine_gallons,
                abv,
                class,
            } => {
                let c = self.require_content(&vessel_id, common.date)?;
                if c.class != TaxClass::Juice {
                    return invalid(format!(
                        "{} already holds wine; fermentation can only be completed on juice",
                        self.vessel_label(&vessel_id)
                    ));
                }
                if !wine_gallons.is_positive() {
                    return invalid("wine volume must be positive");
                }
                let class = match (class, abv) {
                    (Some(c), _) if c.is_wine() => c,
                    (Some(_), _) => return invalid("pick a wine tax class"),
                    (None, Some(a)) => TaxClass::still_wine_for_abv(a).ok_or_else(|| {
                        Error::Invalid(format!("{a}% alcohol is outside the wine tax classes"))
                    })?,
                    (None, None) => return invalid("enter the alcohol content or a tax class"),
                };
                if let (Some(a), true) = (abv, class == TaxClass::NotOver16)
                    && a > 16.0
                {
                    warnings.push(format!("{a}% alcohol is above 16% for class (a)"));
                }
                let juice = self
                    .available(
                        "bulk",
                        Some(&vessel_id),
                        &c.lot_id,
                        TaxClass::Juice,
                        common.date,
                    )?
                    .min(c.gallons);
                if juice < c.gallons {
                    return invalid(
                        "later entries already move this juice; complete fermentation on the date it happened",
                    );
                }
                if wine_gallons > juice.scale(1.05) {
                    return invalid(format!(
                        "{wine_gallons} gal of wine from {juice} gal of juice looks wrong; check the volumes"
                    ));
                }
                (
                    common,
                    Op::FermentComplete {
                        vessel_id,
                        lot_id: c.lot_id,
                        juice_gallons: c.gallons,
                        wine_gallons,
                        class,
                        abv,
                    },
                )
            }
            Intent::Blend {
                common,
                to_vessel_id,
                sources,
                gallons_after,
                lot_code,
                class,
            } => self.blend(
                common,
                to_vessel_id,
                sources,
                gallons_after,
                lot_code,
                class,
                warnings,
            )?,
            Intent::Treatment {
                common,
                treatment,
                vessel_id,
                gallons_after,
                class_after,
                material,
            } => {
                let c = self.require_content(&vessel_id, common.date)?;
                self.check_withdraw(Some(&vessel_id), &c.lot_id, c.class, common.date, c.gallons)?;
                if !gallons_after.is_positive() {
                    return invalid("volume after treatment must be positive");
                }
                let class_after = class_after.unwrap_or(c.class);
                match treatment {
                    TreatmentKind::Effervescent => {
                        if !matches!(
                            class_after,
                            TaxClass::Sparkling | TaxClass::ArtificiallyCarbonated
                        ) {
                            return invalid(
                                "effervescent wine must end as sparkling or artificially carbonated",
                            );
                        }
                        if !c.class.is_wine() {
                            return invalid("only wine can be made effervescent");
                        }
                    }
                    TreatmentKind::WineSpirits | TreatmentKind::Sweetening => {
                        if !c.class.is_wine() {
                            return invalid("this treatment applies to wine, not juice");
                        }
                    }
                    TreatmentKind::Amelioration => {}
                }
                if c.class.is_wine() != class_after.is_wine() {
                    return invalid(
                        "a treatment cannot turn juice into wine; use Fermentation complete",
                    );
                }
                let vessel = self.vessel(&vessel_id)?;
                if vessel.capacity.is_positive() && gallons_after > vessel.capacity.scale(1.02) {
                    return invalid(format!("{} would overflow", vessel.code));
                }
                (
                    common,
                    Op::Treatment {
                        treatment,
                        vessel_id,
                        lot_id: c.lot_id,
                        class_before: c.class,
                        gallons_before: c.gallons,
                        class_after,
                        gallons_after,
                        material,
                    },
                )
            }
            Intent::Bottle {
                common,
                vessel_id,
                bulk_gallons,
                bottle_ml,
                bottles,
                lot_code,
            } => {
                let c = self.require_content(&vessel_id, common.date)?;
                if !c.class.is_wine() {
                    return invalid("juice cannot be bottled in bond; complete fermentation first");
                }
                if bottles <= 0 || bottle_ml == 0 {
                    return invalid("enter the bottle size and number of bottles");
                }
                let bulk = bulk_gallons.unwrap_or(c.gallons);
                if !bulk.is_positive() {
                    return invalid("bulk volume must be positive");
                }
                self.check_withdraw(Some(&vessel_id), &c.lot_id, c.class, common.date, bulk)?;
                let bottled = Gallons::from_bottles(bottles, bottle_ml);
                if bottled > bulk.scale(1.01) {
                    return invalid(format!(
                        "{bottles} bottles hold {bottled} gal, more than the {bulk} gal drawn; gauge the tank first"
                    ));
                }
                let code = self.check_new_lot_code(&lot_code)?;
                (
                    common,
                    Op::Bottle {
                        vessel_id,
                        lot_id: c.lot_id,
                        class: c.class,
                        bulk_gallons: bulk,
                        bottled_lot_id: new_id(),
                        bottled_lot_code: code,
                        bottle_ml,
                        bottles,
                        bottled_gallons: bottled,
                    },
                )
            }
            Intent::Removal {
                common,
                vessel_id,
                lot_id,
                reason,
                gallons,
                bottles,
            } => {
                let (holding, class, amount) = match (vessel_id, lot_id) {
                    (Some(v), _) => {
                        let c = self.require_content(&v, common.date)?;
                        let amount =
                            gallons.ok_or_else(|| Error::Invalid("enter gallons".into()))?;
                        (
                            Holding::Bulk {
                                vessel_id: v,
                                lot_id: c.lot_id,
                            },
                            c.class,
                            amount,
                        )
                    }
                    (None, Some(l)) => {
                        let lot = self.lot(&l)?;
                        if !lot.bottled {
                            return invalid("pick a vessel to remove bulk wine");
                        }
                        let amount = match (bottles, lot.bottle_ml, gallons) {
                            (Some(n), Some(ml), _) => Gallons::from_bottles(n, ml),
                            (_, _, Some(g)) => g,
                            _ => return invalid("enter bottles or gallons"),
                        };
                        let class = self.lot_class(&l)?;
                        (Holding::Bottled { lot_id: l }, class, amount)
                    }
                    (None, None) => return invalid("pick a vessel or a bottled lot"),
                };
                if !amount.is_positive() {
                    return invalid("volume must be positive");
                }
                if !ledger::removal_allowed(holding.is_bottled(), reason) {
                    warnings.push(format!(
                        "{} is not a standard line for {} wine; it will be reported as a write-in",
                        reason.label(),
                        if holding.is_bottled() {
                            "bottled"
                        } else {
                            "bulk"
                        }
                    ));
                }
                let vessel = match &holding {
                    Holding::Bulk { vessel_id, .. } => Some(vessel_id.as_str()),
                    _ => None,
                };
                self.check_withdraw(vessel, holding.lot_id(), class, common.date, amount)?;
                (
                    common,
                    Op::Removal {
                        holding,
                        class,
                        reason,
                        gallons: amount,
                        bottles,
                    },
                )
            }
            Intent::Receipt {
                common,
                vessel_id,
                lot_id,
                lot_code,
                class,
                reason,
                gallons,
                bottles,
                bottle_ml,
                from_name,
            } => {
                let (new_lot, lot_id, code, class, ml) = match lot_id {
                    Some(l) => {
                        let lot = self.lot(&l)?;
                        let class = self.lot_class(&l)?;
                        (false, l, lot.code, class, lot.bottle_ml)
                    }
                    None => {
                        let code = self.check_new_lot_code(lot_code.as_deref().unwrap_or(""))?;
                        let class =
                            class.ok_or_else(|| Error::Invalid("pick a tax class".into()))?;
                        (true, new_id(), code, class, bottle_ml)
                    }
                };
                let amount = match (bottles, ml, gallons) {
                    (Some(n), Some(m), _) if vessel_id.is_none() => Gallons::from_bottles(n, m),
                    (_, _, Some(g)) => g,
                    _ => return invalid("enter gallons, or bottles and bottle size"),
                };
                if !amount.is_positive() {
                    return invalid("volume must be positive");
                }
                let holding = match vessel_id {
                    Some(v) => {
                        if reason == ReceiptReason::TaxpaidReturned {
                            return invalid("taxpaid returns are bottled wine");
                        }
                        self.check_destination(&v, &lot_id, class, common.date, amount, warnings)?;
                        Holding::Bulk {
                            vessel_id: v,
                            lot_id,
                        }
                    }
                    None => {
                        if ml.is_none() {
                            return invalid("enter the bottle size for bottled wine");
                        }
                        if !class.is_wine() {
                            return invalid("bottled juice is not reported");
                        }
                        Holding::Bottled { lot_id }
                    }
                };
                (
                    common,
                    Op::Receipt {
                        holding,
                        new_lot,
                        lot_code: code,
                        class,
                        reason,
                        gallons: amount,
                        bottles,
                        bottle_ml: ml,
                        from_name,
                    },
                )
            }
            Intent::Dump {
                common,
                lot_id,
                bottles,
                to_vessel_id,
            } => {
                let lot = self.lot(&lot_id)?;
                let ml = match (lot.bottled, lot.bottle_ml) {
                    (true, Some(ml)) => ml,
                    _ => return invalid("pick a bottled lot"),
                };
                if bottles <= 0 {
                    return invalid("enter the number of bottles");
                }
                let class = self.lot_class(&lot_id)?;
                let gallons = Gallons::from_bottles(bottles, ml);
                self.check_withdraw(None, &lot_id, class, common.date, gallons)?;
                self.check_destination(
                    &to_vessel_id,
                    &lot_id,
                    class,
                    common.date,
                    gallons,
                    warnings,
                )?;
                (
                    common,
                    Op::Dump {
                        lot_id,
                        class,
                        bottles,
                        gallons,
                        to_vessel_id,
                    },
                )
            }
            Intent::Gauge {
                common,
                vessel_id,
                measured_gallons,
                inventory,
            } => {
                if measured_gallons.is_negative() {
                    return invalid("measured volume cannot be negative");
                }
                let c = match self.single_content(&vessel_id, common.date)? {
                    Some(c) => c,
                    None => {
                        self.vessel(&vessel_id)?;
                        return invalid(format!(
                            "{} is empty on the book; record a receipt or write-in to add wine",
                            self.vessel_label(&vessel_id)
                        ));
                    }
                };
                (
                    common,
                    Op::Gauge {
                        vessel_id,
                        lot_id: c.lot_id,
                        class: c.class,
                        book_gallons: c.gallons,
                        measured_gallons,
                        inventory,
                    },
                )
            }
            Intent::BottledCount {
                common,
                lot_id,
                counted_bottles,
            } => {
                let lot = self.lot(&lot_id)?;
                let ml = match (lot.bottled, lot.bottle_ml) {
                    (true, Some(ml)) => ml,
                    _ => return invalid("pick a bottled lot"),
                };
                if counted_bottles < 0 {
                    return invalid("count cannot be negative");
                }
                let class = self.lot_class(&lot_id)?;
                let book: Gallons = self
                    .balances(Some(common.date))?
                    .into_iter()
                    .filter(|b| b.account == "bottled" && b.lot_id == lot_id && b.class == class)
                    .map(|b| b.gallons)
                    .sum();
                (
                    common,
                    Op::BottledCount {
                        lot_id,
                        class,
                        book_gallons: book,
                        counted_bottles,
                        counted_gallons: Gallons::from_bottles(counted_bottles, ml),
                    },
                )
            }
            Intent::WriteIn {
                common,
                section,
                increase,
                label,
                vessel_id,
                lot_id,
                gallons,
            } => {
                let label = label.trim().to_string();
                if label.is_empty() {
                    return invalid("describe the write-in");
                }
                if !gallons.is_positive() {
                    return invalid("volume must be positive");
                }
                let (holding, class) = match (section, vessel_id, lot_id) {
                    (Section::A, Some(v), _) => {
                        let c = self.require_content(&v, common.date)?;
                        if !increase {
                            self.check_withdraw(
                                Some(&v),
                                &c.lot_id,
                                c.class,
                                common.date,
                                gallons,
                            )?;
                        } else {
                            self.check_destination(
                                &v,
                                &c.lot_id,
                                c.class,
                                common.date,
                                gallons,
                                warnings,
                            )?;
                        }
                        (
                            Holding::Bulk {
                                vessel_id: v,
                                lot_id: c.lot_id,
                            },
                            c.class,
                        )
                    }
                    (Section::B, _, Some(l)) => {
                        let lot = self.lot(&l)?;
                        if !lot.bottled {
                            return invalid("section B write-ins need a bottled lot");
                        }
                        let class = self.lot_class(&l)?;
                        if !increase {
                            self.check_withdraw(None, &l, class, common.date, gallons)?;
                        }
                        (Holding::Bottled { lot_id: l }, class)
                    }
                    (Section::A, None, _) => return invalid("pick a vessel"),
                    (Section::B, _, None) => return invalid("pick a bottled lot"),
                };
                if !class.is_wine() {
                    warnings.push(
                        "juice is not reported on Part I; this write-in only adjusts the tank"
                            .into(),
                    );
                }
                (
                    common,
                    Op::WriteIn {
                        section,
                        increase,
                        label,
                        holding,
                        class,
                        gallons,
                    },
                )
            }
        })
    }

    fn transfer(
        &self,
        common: &Common,
        from_vessel_id: Id,
        gallons_out: Option<Gallons>,
        to: Vec<Dest>,
        warnings: &mut Vec<String>,
    ) -> Result<Transfer> {
        let c = self.require_content(&from_vessel_id, common.date)?;
        let out = gallons_out.unwrap_or(c.gallons);
        if !out.is_positive() {
            return invalid("volume out must be positive");
        }
        if to.is_empty() {
            return invalid("pick at least one destination");
        }
        self.check_withdraw(Some(&from_vessel_id), &c.lot_id, c.class, common.date, out)?;
        let mut seen = std::collections::HashSet::new();
        let mut arrived = Gallons::ZERO;
        for d in &to {
            if d.vessel_id == from_vessel_id {
                return invalid("a vessel cannot be racked into itself");
            }
            if !seen.insert(d.vessel_id.clone()) {
                return invalid("each destination may appear once");
            }
            if d.gallons.is_negative() || d.gallons.is_zero() {
                return invalid("destination volumes must be positive");
            }
            self.check_destination(
                &d.vessel_id,
                &c.lot_id,
                c.class,
                common.date,
                d.gallons,
                warnings,
            )?;
            arrived += d.gallons;
        }
        if arrived > out.scale(1.02) {
            return invalid(format!(
                "{arrived} gal arrived but only {out} gal left; check the volumes or gauge the source"
            ));
        }
        Ok(Transfer {
            lot_id: c.lot_id,
            class: c.class,
            from_vessel_id,
            gallons_out: out,
            to,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn blend(
        &self,
        common: Common,
        to_vessel_id: Id,
        sources: Vec<SourceIntent>,
        gallons_after: Gallons,
        lot_code: Option<String>,
        class: Option<TaxClass>,
        warnings: &mut Vec<String>,
    ) -> Result<(Common, Op)> {
        if sources.is_empty() {
            return invalid("pick at least one source");
        }
        if !gallons_after.is_positive() {
            return invalid("enter the volume in the destination after blending");
        }
        let target = self.vessel(&to_vessel_id)?;
        let existing = self.single_content(&to_vessel_id, common.date)?;
        let mut resolved: Vec<BlendSource> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for s in &sources {
            if !seen.insert(s.vessel_id.clone()) {
                return invalid("each source vessel may appear once");
            }
            if s.vessel_id == to_vessel_id {
                return invalid("the destination's own wine is included automatically");
            }
            let c = self.require_content(&s.vessel_id, common.date)?;
            let g = s.gallons.unwrap_or(c.gallons);
            if !g.is_positive() {
                return invalid("source volumes must be positive");
            }
            self.check_withdraw(Some(&s.vessel_id), &c.lot_id, c.class, common.date, g)?;
            resolved.push(BlendSource {
                vessel_id: s.vessel_id.clone(),
                lot_id: c.lot_id,
                class: c.class,
                gallons: g,
            });
        }
        let any_juice = resolved.iter().any(|s| !s.class.is_wine())
            || existing.as_ref().is_some_and(|e| !e.class.is_wine());
        let any_wine = resolved.iter().any(|s| s.class.is_wine())
            || existing.as_ref().is_some_and(|e| e.class.is_wine());
        if any_juice && any_wine {
            return invalid("juice and wine cannot be blended; complete fermentation first");
        }

        let added: Gallons = resolved.iter().map(|s| s.gallons).sum();
        match lot_code
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
        {
            Some(code) => {
                let code = self.check_new_lot_code(&code)?;
                let mut all = resolved;
                if let Some(e) = existing {
                    self.check_withdraw(
                        Some(&to_vessel_id),
                        &e.lot_id,
                        e.class,
                        common.date,
                        e.gallons,
                    )?;
                    all.push(BlendSource {
                        vessel_id: to_vessel_id.clone(),
                        lot_id: e.lot_id,
                        class: e.class,
                        gallons: e.gallons,
                    });
                }
                let total_in: Gallons = all.iter().map(|s| s.gallons).sum();
                let result_class = match class {
                    Some(c) => c,
                    None => {
                        let first = all[0].class;
                        if all.iter().all(|s| s.class == first) {
                            first
                        } else {
                            return invalid(
                                "the sources are in different tax classes; pick the class of the blend",
                            );
                        }
                    }
                };
                if gallons_after > total_in.scale(1.02) {
                    return invalid(format!(
                        "{gallons_after} gal after blending is more than the {total_in} gal that went in"
                    ));
                }
                if target.capacity.is_positive() && gallons_after > target.capacity.scale(1.02) {
                    return invalid(format!("{} would overflow", target.code));
                }
                Ok((
                    common,
                    Op::Blend {
                        to_vessel_id,
                        sources: all,
                        result_lot_id: new_id(),
                        result_lot_code: code,
                        new_lot: true,
                        result_class,
                        result_gallons: gallons_after,
                    },
                ))
            }
            None => {
                let e = existing.ok_or_else(|| {
                    Error::Invalid(format!(
                        "{} is empty; give the blend a new lot code",
                        target.code
                    ))
                })?;
                if let Some(c) = class
                    && c != e.class
                {
                    return invalid(
                        "topping keeps the destination's tax class; give the blend a new lot code to change it",
                    );
                }
                let arrived = gallons_after - e.gallons;
                if !arrived.is_positive() {
                    return invalid(format!(
                        "{} held {} gal before; the volume after must be larger",
                        target.code, e.gallons
                    ));
                }
                if arrived > added.scale(1.02) {
                    return invalid(format!(
                        "{arrived} gal arrived but only {added} gal left the sources"
                    ));
                }
                self.check_destination(
                    &to_vessel_id,
                    &e.lot_id,
                    e.class,
                    common.date,
                    arrived,
                    warnings,
                )?;
                let code = self.lot(&e.lot_id)?.code;
                Ok((
                    common,
                    Op::Blend {
                        to_vessel_id,
                        sources: resolved,
                        result_lot_id: e.lot_id,
                        result_lot_code: code,
                        new_lot: false,
                        result_class: e.class,
                        result_gallons: arrived,
                    },
                ))
            }
        }
    }

    /// Current tax class of a lot: the class holding the most wine, or the
    /// class it was created with.
    pub fn lot_class(&self, lot_id: &str) -> Result<TaxClass> {
        let lot = self.lot(lot_id)?;
        let mut best: Option<(TaxClass, Gallons)> = None;
        for b in self.balances(None)? {
            if b.lot_id == lot_id && b.gallons.is_positive() {
                match best {
                    Some((_, g)) if g >= b.gallons => {}
                    _ => best = Some((b.class, b.gallons)),
                }
            }
        }
        Ok(best.map(|(c, _)| c).unwrap_or(lot.class))
    }

    /// Void an entry. Refused when later entries depend on the wine it added.
    pub fn void(&mut self, entry_id: &str, reason: &str) -> Result<()> {
        let row = self.entry(entry_id)?;
        if row.voided {
            return invalid("entry is already voided");
        }
        if reason.trim().is_empty() {
            return invalid("give a reason for voiding");
        }
        for p in self.entry_postings(entry_id)? {
            if !p.amount.is_positive() {
                continue;
            }
            let (account, vessel, lot) = match &p.account {
                Account::Bulk { vessel_id, lot_id } => {
                    ("bulk", Some(vessel_id.as_str()), lot_id.as_str())
                }
                Account::Bottled { lot_id } => ("bottled", None, lot_id.as_str()),
                Account::Flow { .. } => continue,
            };
            let available = self.available(account, vessel, lot, p.class, row.entry.date)?;
            if available < p.amount {
                return invalid(
                    "later entries move wine this entry added; void those first (newest first)",
                );
            }
        }
        self.append(EventBody::EntryVoided {
            entry_id: entry_id.to_string(),
            reason: reason.trim().to_string(),
        })?;
        Ok(())
    }

    pub fn save_vessel(&mut self, mut v: Vessel) -> Result<Vessel> {
        v.code = v.code.trim().to_string();
        if v.code.is_empty() {
            return invalid("vessel code is required");
        }
        if v.capacity.is_negative() {
            return invalid("capacity cannot be negative");
        }
        if v.id.is_empty() {
            v.id = new_id();
        }
        for other in self.vessels()? {
            if other.id != v.id && other.code.eq_ignore_ascii_case(&v.code) {
                return invalid(format!("vessel code {} is already used", v.code));
            }
        }
        self.append(EventBody::VesselUpserted(v.clone()))?;
        Ok(v)
    }

    pub fn save_block(&mut self, mut b: Block) -> Result<Block> {
        b.code = b.code.trim().to_string();
        if b.code.is_empty() || b.variety.trim().is_empty() {
            return invalid("block code and variety are required");
        }
        if b.id.is_empty() {
            b.id = new_id();
        }
        for other in self.blocks()? {
            if other.id != b.id && other.code.eq_ignore_ascii_case(&b.code) {
                return invalid(format!("block code {} is already used", b.code));
            }
        }
        self.append(EventBody::BlockUpserted(b.clone()))?;
        Ok(b)
    }

    pub fn save_winery(&mut self, w: Winery) -> Result<Winery> {
        if w.name.trim().is_empty() {
            return invalid("winery name is required");
        }
        if !(0.0..=100.0).contains(&w.loss_alert_percent) {
            return invalid("loss alert must be between 0 and 100 percent");
        }
        self.append(EventBody::WineryUpdated(w.clone()))?;
        Ok(w)
    }
}

/// Loss (+) or gain (−) booked by an entry and the volume it moved.
pub fn variance_of(entry: &Entry, postings: &[ledger::Posting]) -> (Gallons, Gallons) {
    use crate::ledger::Flow::*;
    let mut variance = Gallons::ZERO;
    for p in postings {
        if let Account::Flow { flow, .. } = &p.account {
            match flow {
                ALosses | AInventoryLosses | JuiceLoss | BInventoryShortage => variance += p.amount,
                AInventoryGains | JuiceGain => variance += p.amount,
                _ => {}
            }
        }
    }
    let moved = match &entry.op {
        Op::Press(t) | Op::Rack(t) => t.gallons_out,
        Op::Blend { sources, .. } => sources.iter().map(|s| s.gallons).sum(),
        Op::Bottle { bulk_gallons, .. } => *bulk_gallons,
        Op::Gauge { book_gallons, .. } | Op::BottledCount { book_gallons, .. } => *book_gallons,
        Op::Treatment { gallons_before, .. } => *gallons_before,
        _ => Gallons::ZERO,
    };
    (variance, moved)
}
