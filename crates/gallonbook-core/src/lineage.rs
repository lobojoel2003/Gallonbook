//! Lot history: which lots and vineyard blocks went into a wine, and what
//! that means for label statements (variety, appellation, vintage).

use crate::class::TaxClass;
use crate::model::{Block, Entry, Holding, Id, Op};
use crate::units::Gallons;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum LotSource {
    Block { block_id: Id, vintage: i32 },
    Lot { lot_id: Id },
    External { name: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LotInput {
    #[serde(flatten)]
    pub source: LotSource,
    pub gallons: Gallons,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LotEffect {
    Create {
        lot_id: Id,
        code: String,
        vintage: Option<i32>,
        bottled: bool,
        bottle_ml: Option<u32>,
        origin: String,
        class: TaxClass,
        inputs: Vec<LotInput>,
    },
    AddInputs {
        lot_id: Id,
        inputs: Vec<LotInput>,
    },
}

/// Lots created or extended by an entry.
pub fn lot_effects(entry: &Entry) -> Vec<LotEffect> {
    match &entry.op {
        Op::Crush {
            lot_id,
            lot_code,
            vintage,
            blocks,
            ..
        } => vec![LotEffect::Create {
            lot_id: lot_id.clone(),
            code: lot_code.clone(),
            vintage: Some(*vintage),
            bottled: false,
            bottle_ml: None,
            origin: "crush".into(),
            class: TaxClass::Juice,
            inputs: blocks
                .iter()
                .map(|b| LotInput {
                    source: LotSource::Block {
                        block_id: b.block_id.clone(),
                        vintage: *vintage,
                    },
                    gallons: b.gallons,
                })
                .collect(),
        }],
        Op::Blend {
            sources,
            result_lot_id,
            result_lot_code,
            new_lot,
            result_class,
            ..
        } => {
            let mut by_lot: BTreeMap<&str, Gallons> = BTreeMap::new();
            for s in sources {
                if s.lot_id != *result_lot_id {
                    *by_lot.entry(s.lot_id.as_str()).or_default() += s.gallons;
                }
            }
            let inputs: Vec<LotInput> = by_lot
                .into_iter()
                .map(|(lot, gallons)| LotInput {
                    source: LotSource::Lot {
                        lot_id: lot.to_string(),
                    },
                    gallons,
                })
                .collect();
            if *new_lot {
                vec![LotEffect::Create {
                    lot_id: result_lot_id.clone(),
                    code: result_lot_code.clone(),
                    vintage: None,
                    bottled: false,
                    bottle_ml: None,
                    origin: "blend".into(),
                    class: *result_class,
                    inputs,
                }]
            } else if inputs.is_empty() {
                vec![]
            } else {
                vec![LotEffect::AddInputs {
                    lot_id: result_lot_id.clone(),
                    inputs,
                }]
            }
        }
        Op::Bottle {
            lot_id,
            class,
            bottled_lot_id,
            bottled_lot_code,
            bottle_ml,
            bottled_gallons,
            ..
        } => vec![LotEffect::Create {
            lot_id: bottled_lot_id.clone(),
            code: bottled_lot_code.clone(),
            vintage: None,
            bottled: true,
            bottle_ml: Some(*bottle_ml),
            origin: "bottling".into(),
            class: *class,
            inputs: vec![LotInput {
                source: LotSource::Lot {
                    lot_id: lot_id.clone(),
                },
                gallons: *bottled_gallons,
            }],
        }],
        Op::Receipt {
            holding,
            new_lot: true,
            lot_code,
            class,
            gallons,
            bottle_ml,
            from_name,
            ..
        } => vec![LotEffect::Create {
            lot_id: holding.lot_id().to_string(),
            code: lot_code.clone(),
            vintage: None,
            bottled: matches!(holding, Holding::Bottled { .. }),
            bottle_ml: *bottle_ml,
            origin: "receipt".into(),
            class: *class,
            inputs: vec![LotInput {
                source: LotSource::External {
                    name: if from_name.trim().is_empty() {
                        "Received in bond".into()
                    } else {
                        from_name.trim().to_string()
                    },
                },
                gallons: *gallons,
            }],
        }],
        _ => vec![],
    }
}

/// A leaf of a lot's family tree with its share of the wine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Share {
    #[serde(flatten)]
    pub leaf: Leaf,
    /// Fraction of the lot, 0..=1.
    pub fraction: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "leaf", rename_all = "snake_case")]
pub enum Leaf {
    Block {
        block_id: Id,
        vintage: i32,
    },
    External {
        name: String,
    },
    /// A lot with no recorded inputs (opening inventory, or a cycle).
    Lot {
        lot_id: Id,
    },
}

/// Resolve a lot into vineyard blocks and outside sources, weighting every
/// input by the gallons it contributed.
pub fn composition(lot_id: &str, inputs: &HashMap<Id, Vec<LotInput>>) -> Vec<Share> {
    let mut acc: HashMap<Leaf, f64> = HashMap::new();
    let mut stack: Vec<String> = Vec::new();
    walk(lot_id, 1.0, inputs, &mut stack, &mut acc);
    let mut out: Vec<Share> = acc
        .into_iter()
        .filter(|(_, f)| *f > 1e-12)
        .map(|(leaf, fraction)| Share { leaf, fraction })
        .collect();
    out.sort_by(|a, b| {
        b.fraction
            .partial_cmp(&a.fraction)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.leaf.cmp(&b.leaf))
    });
    out
}

fn walk(
    lot_id: &str,
    weight: f64,
    inputs: &HashMap<Id, Vec<LotInput>>,
    stack: &mut Vec<String>,
    acc: &mut HashMap<Leaf, f64>,
) {
    let leaf_self = || Leaf::Lot {
        lot_id: lot_id.to_string(),
    };
    if stack.iter().any(|s| s == lot_id) || stack.len() > 64 {
        *acc.entry(leaf_self()).or_default() += weight;
        return;
    }
    let ins = match inputs.get(lot_id) {
        Some(v) if !v.is_empty() => v,
        _ => {
            *acc.entry(leaf_self()).or_default() += weight;
            return;
        }
    };
    let total: i64 = ins.iter().map(|i| i.gallons.milli().max(0)).sum();
    if total <= 0 {
        *acc.entry(leaf_self()).or_default() += weight;
        return;
    }
    stack.push(lot_id.to_string());
    for input in ins {
        let w = weight * (input.gallons.milli().max(0) as f64) / (total as f64);
        if w <= 0.0 {
            continue;
        }
        match &input.source {
            LotSource::Block { block_id, vintage } => {
                *acc.entry(Leaf::Block {
                    block_id: block_id.clone(),
                    vintage: *vintage,
                })
                .or_default() += w;
            }
            LotSource::External { name } => {
                *acc.entry(Leaf::External { name: name.clone() })
                    .or_default() += w;
            }
            LotSource::Lot { lot_id: child } => walk(child, w, inputs, stack, acc),
        }
    }
    stack.pop();
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LabelRule {
    /// What the label would say, e.g. `Cabernet Sauvignon`.
    pub statement: String,
    /// `varietal`, `appellation` or `vintage`.
    pub rule: String,
    pub percent: f64,
    pub required: f64,
    pub pass: bool,
    pub basis: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LabelCheck {
    pub rules: Vec<LabelRule>,
    pub by_variety: Vec<(String, f64)>,
    pub by_appellation: Vec<(String, f64)>,
    pub by_vintage: Vec<(String, f64)>,
    /// Share of the wine whose origin is not a recorded vineyard block.
    pub unknown_percent: f64,
}

fn ranked(map: HashMap<String, f64>) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = map.into_iter().map(|(k, f)| (k, f * 100.0)).collect();
    v.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    v
}

/// Check the composition against the federal labeling minimums for varietal
/// (75%), appellation (AVA 85%, county or state 75%) and vintage (95% with an
/// AVA, otherwise 85%) statements. This is guidance for the label approval
/// (COLA) workflow; 27 CFR part 4 has exceptions this does not model.
pub fn label_check(shares: &[Share], blocks: &HashMap<Id, Block>) -> LabelCheck {
    let mut variety: HashMap<String, f64> = HashMap::new();
    let mut ava: HashMap<String, f64> = HashMap::new();
    let mut county: HashMap<String, f64> = HashMap::new();
    let mut state: HashMap<String, f64> = HashMap::new();
    let mut vintage: HashMap<String, f64> = HashMap::new();
    let mut unknown = 0.0;

    for s in shares {
        match &s.leaf {
            Leaf::Block {
                block_id,
                vintage: v,
            } => {
                *vintage.entry(v.to_string()).or_default() += s.fraction;
                match blocks.get(block_id) {
                    Some(b) => {
                        let var = b.variety.trim();
                        if !var.is_empty() {
                            *variety.entry(var.to_string()).or_default() += s.fraction;
                        }
                        if !b.ava.trim().is_empty() {
                            *ava.entry(b.ava.trim().to_string()).or_default() += s.fraction;
                        }
                        if !b.county.trim().is_empty() {
                            let key = if b.state.trim().is_empty() {
                                b.county.trim().to_string()
                            } else {
                                format!("{} County, {}", b.county.trim(), b.state.trim())
                            };
                            *county.entry(key).or_default() += s.fraction;
                        }
                        if !b.state.trim().is_empty() {
                            *state.entry(b.state.trim().to_string()).or_default() += s.fraction;
                        }
                    }
                    None => unknown += s.fraction,
                }
            }
            _ => unknown += s.fraction,
        }
    }

    let by_variety = ranked(variety);
    let by_ava = ranked(ava);
    let by_county = ranked(county);
    let by_state = ranked(state);
    let by_vintage = ranked(vintage);

    let mut rules = Vec::new();
    if let Some((name, pct)) = by_variety.first() {
        rules.push(LabelRule {
            statement: name.clone(),
            rule: "varietal".into(),
            percent: *pct,
            required: 75.0,
            pass: *pct + 1e-9 >= 75.0,
            basis: "27 CFR 4.23: at least 75% of the named grape variety".into(),
        });
    }
    // Best appellation the wine qualifies for, most specific first.
    let mut uses_ava = false;
    let appellation = if let Some((name, pct)) = by_ava.first().filter(|(_, p)| *p + 1e-9 >= 85.0) {
        uses_ava = true;
        Some((
            name.clone(),
            *pct,
            85.0,
            "27 CFR 4.25: at least 85% from the named AVA",
        ))
    } else if let Some((name, pct)) = by_county.first().filter(|(_, p)| *p + 1e-9 >= 75.0) {
        Some((
            name.clone(),
            *pct,
            75.0,
            "27 CFR 4.25: at least 75% from the named county",
        ))
    } else if let Some((name, pct)) = by_state.first() {
        Some((
            name.clone(),
            *pct,
            75.0,
            "27 CFR 4.25: at least 75% from the named state",
        ))
    } else {
        by_ava.first().map(|(n, p)| {
            (
                n.clone(),
                *p,
                85.0,
                "27 CFR 4.25: at least 85% from the named AVA",
            )
        })
    };
    if let Some((name, pct, req, basis)) = appellation {
        rules.push(LabelRule {
            statement: name,
            rule: "appellation".into(),
            percent: pct,
            required: req,
            pass: pct + 1e-9 >= req,
            basis: basis.into(),
        });
    }
    if let Some((year, pct)) = by_vintage.first() {
        let req = if uses_ava { 95.0 } else { 85.0 };
        rules.push(LabelRule {
            statement: year.clone(),
            rule: "vintage".into(),
            percent: *pct,
            required: req,
            pass: *pct + 1e-9 >= req,
            basis: if uses_ava {
                "27 CFR 4.27: at least 95% harvested in the year when labeled with an AVA".into()
            } else {
                "27 CFR 4.27: at least 85% harvested in the year".into()
            },
        });
    }

    let mut by_appellation = by_ava;
    if by_appellation.is_empty() {
        by_appellation = if by_county.is_empty() {
            by_state
        } else {
            by_county
        };
    }

    LabelCheck {
        rules,
        by_variety,
        by_appellation,
        by_vintage,
        unknown_percent: unknown * 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_block(id: &str, vintage: i32, gal: i64) -> LotInput {
        LotInput {
            source: LotSource::Block {
                block_id: id.into(),
                vintage,
            },
            gallons: Gallons::whole(gal),
        }
    }

    fn input_lot(id: &str, gal: i64) -> LotInput {
        LotInput {
            source: LotSource::Lot { lot_id: id.into() },
            gallons: Gallons::whole(gal),
        }
    }

    fn block(id: &str, variety: &str, ava: &str) -> Block {
        Block {
            id: id.into(),
            code: id.into(),
            vineyard: "Home".into(),
            variety: variety.into(),
            ava: ava.into(),
            county: "Sonoma".into(),
            state: "California".into(),
            acres: None,
            grower: String::new(),
            active: true,
        }
    }

    #[test]
    fn blend_traces_to_blocks() {
        let mut inputs = HashMap::new();
        inputs.insert(
            "cab".to_string(),
            vec![input_block("b1", 2025, 800), input_block("b2", 2025, 200)],
        );
        inputs.insert("mer".to_string(), vec![input_block("b3", 2025, 500)]);
        inputs.insert(
            "blend".to_string(),
            vec![input_lot("cab", 900), input_lot("mer", 100)],
        );
        inputs.insert("bottled".to_string(), vec![input_lot("blend", 950)]);
        let comp = composition("bottled", &inputs);
        let get = |id: &str| {
            comp.iter()
                .find(|s| matches!(&s.leaf, Leaf::Block { block_id, .. } if block_id == id))
                .map(|s| s.fraction)
                .unwrap()
        };
        assert!((get("b1") - 0.72).abs() < 1e-9);
        assert!((get("b2") - 0.18).abs() < 1e-9);
        assert!((get("b3") - 0.10).abs() < 1e-9);

        let mut blocks = HashMap::new();
        blocks.insert(
            "b1".to_string(),
            block("b1", "Cabernet Sauvignon", "Alexander Valley"),
        );
        blocks.insert(
            "b2".to_string(),
            block("b2", "Cabernet Sauvignon", "Alexander Valley"),
        );
        blocks.insert("b3".to_string(), block("b3", "Merlot", "Dry Creek Valley"));
        let check = label_check(&comp, &blocks);
        let varietal = check.rules.iter().find(|r| r.rule == "varietal").unwrap();
        assert_eq!(varietal.statement, "Cabernet Sauvignon");
        assert!(varietal.pass);
        let app = check
            .rules
            .iter()
            .find(|r| r.rule == "appellation")
            .unwrap();
        // 90% Alexander Valley clears the 85% AVA rule.
        assert_eq!(app.statement, "Alexander Valley");
        assert!(app.pass);
        let vint = check.rules.iter().find(|r| r.rule == "vintage").unwrap();
        assert_eq!(vint.required, 95.0);
        assert!(vint.pass);
    }

    #[test]
    fn falls_back_to_county_when_ava_short() {
        let mut inputs = HashMap::new();
        inputs.insert(
            "l".to_string(),
            vec![input_block("b1", 2025, 80), input_block("b3", 2024, 20)],
        );
        let comp = composition("l", &inputs);
        let mut blocks = HashMap::new();
        blocks.insert(
            "b1".to_string(),
            block("b1", "Zinfandel", "Dry Creek Valley"),
        );
        blocks.insert(
            "b3".to_string(),
            block("b3", "Petite Sirah", "Russian River Valley"),
        );
        let check = label_check(&comp, &blocks);
        let app = check
            .rules
            .iter()
            .find(|r| r.rule == "appellation")
            .unwrap();
        assert_eq!(app.statement, "Sonoma County, California");
        let vint = check.rules.iter().find(|r| r.rule == "vintage").unwrap();
        assert_eq!(vint.required, 85.0);
        assert!(!vint.pass); // 80% 2025
    }

    #[test]
    fn cycles_do_not_hang() {
        let mut inputs = HashMap::new();
        inputs.insert(
            "a".to_string(),
            vec![input_lot("b", 10), input_block("x", 2025, 90)],
        );
        inputs.insert("b".to_string(), vec![input_lot("a", 10)]);
        let comp = composition("a", &inputs);
        let total: f64 = comp.iter().map(|s| s.fraction).sum();
        assert!((total - 1.0).abs() < 1e-9);
    }
}
