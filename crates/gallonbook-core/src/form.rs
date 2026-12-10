//! The line layout of TTB F 5120.17, Part I. This is data on purpose: if TTB
//! revises the form, only this table changes. Line numbers follow the revision
//! for activity on or after January 1, 2018 (columns (a) through (f), hard
//! cider in (f)). Check `docs/FORM-5120-17.md` for the mapping rationale.

use crate::ledger::Flow;
use crate::ledger::Flow as F;
use crate::model::Section;

pub const FORM_NAME: &str = "TTB F 5120.17";
pub const FORM_TITLE: &str = "Report of Wine Premises Operations";
pub const FORM_REVISION: &str = "Part I layout for activity on or after 1/1/2018";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// On hand beginning of period.
    Opening,
    /// A fixed line fed by one flow.
    Flow(Flow),
    /// A write-in slot fed by labelled postings of a write-in flow.
    WriteIn(Flow),
    /// Total of the increase side (line 12 / line 7).
    Subtotal,
    /// On hand end of period.
    Closing,
    /// Total of the decrease side including closing (line 32 / line 21).
    Total,
}

impl LineKind {
    pub fn key(self) -> &'static str {
        match self {
            LineKind::Opening => "opening",
            LineKind::Flow(_) => "flow",
            LineKind::WriteIn(_) => "write_in",
            LineKind::Subtotal => "subtotal",
            LineKind::Closing => "closing",
            LineKind::Total => "total",
        }
    }

    pub fn flow(self) -> Option<Flow> {
        match self {
            LineKind::Flow(f) | LineKind::WriteIn(f) => Some(f),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LineDef {
    pub number: u8,
    pub label: &'static str,
    pub kind: LineKind,
}

const fn l(number: u8, label: &'static str, kind: LineKind) -> LineDef {
    LineDef {
        number,
        label,
        kind,
    }
}

use LineKind::{Closing, Opening, Subtotal, Total, WriteIn};

pub const SECTION_A: &[LineDef] = &[
    l(1, "On hand beginning of period", Opening),
    l(
        2,
        "Produced by fermentation",
        LineKind::Flow(F::AProducedFermentation),
    ),
    l(
        3,
        "Produced by sweetening",
        LineKind::Flow(F::AProducedSweetening),
    ),
    l(
        4,
        "Produced by addition of wine spirits",
        LineKind::Flow(F::AProducedWineSpirits),
    ),
    l(
        5,
        "Produced by blending",
        LineKind::Flow(F::AProducedBlending),
    ),
    l(
        6,
        "Produced by amelioration",
        LineKind::Flow(F::AProducedAmelioration),
    ),
    l(7, "Received in bond", LineKind::Flow(F::AReceivedInBond)),
    l(
        8,
        "Bottled wine dumped to bulk",
        LineKind::Flow(F::ADumpedToBulk),
    ),
    l(9, "Inventory gains", LineKind::Flow(F::AInventoryGains)),
    l(10, "", WriteIn(F::AWriteInIncrease)),
    l(11, "", WriteIn(F::AWriteInIncrease)),
    l(12, "TOTAL (Lines 1 through 11)", Subtotal),
    l(13, "Bottled", LineKind::Flow(F::ABottled)),
    l(14, "Removed taxpaid", LineKind::Flow(F::ARemovedTaxpaid)),
    l(15, "Transfers in bond", LineKind::Flow(F::ATransfersInBond)),
    l(
        16,
        "Removed for distilling material",
        LineKind::Flow(F::ADistillingMaterial),
    ),
    l(
        17,
        "Removed to vinegar plant",
        LineKind::Flow(F::AVinegarPlant),
    ),
    l(
        18,
        "Used for sweetening",
        LineKind::Flow(F::AUsedSweetening),
    ),
    l(
        19,
        "Used for addition of wine spirits",
        LineKind::Flow(F::AUsedWineSpirits),
    ),
    l(20, "Used for blending", LineKind::Flow(F::AUsedBlending)),
    l(
        21,
        "Used for amelioration",
        LineKind::Flow(F::AUsedAmelioration),
    ),
    l(
        22,
        "Used for effervescent wine",
        LineKind::Flow(F::AUsedEffervescent),
    ),
    l(23, "Used for testing", LineKind::Flow(F::AUsedTesting)),
    l(24, "", WriteIn(F::AWriteInDecrease)),
    l(25, "", WriteIn(F::AWriteInDecrease)),
    l(26, "", WriteIn(F::AWriteInDecrease)),
    l(27, "", WriteIn(F::AWriteInDecrease)),
    l(28, "", WriteIn(F::AWriteInDecrease)),
    l(
        29,
        "Losses (other than inventory)",
        LineKind::Flow(F::ALosses),
    ),
    l(30, "Inventory losses", LineKind::Flow(F::AInventoryLosses)),
    l(31, "On hand end of period", Closing),
    l(32, "TOTAL (Lines 13 through 31)", Total),
];

pub const SECTION_B: &[LineDef] = &[
    l(1, "On hand beginning of period", Opening),
    l(2, "Bottled", LineKind::Flow(F::BBottled)),
    l(3, "Received in bond", LineKind::Flow(F::BReceivedInBond)),
    l(
        4,
        "Taxpaid wine returned to bond",
        LineKind::Flow(F::BTaxpaidReturned),
    ),
    l(5, "", WriteIn(F::BWriteInIncrease)),
    l(6, "", WriteIn(F::BWriteInIncrease)),
    l(7, "TOTAL (Lines 1 through 6)", Subtotal),
    l(8, "Removed taxpaid", LineKind::Flow(F::BRemovedTaxpaid)),
    l(
        9,
        "Transferred in bond",
        LineKind::Flow(F::BTransferredInBond),
    ),
    l(10, "Dumped to bulk", LineKind::Flow(F::BDumpedToBulk)),
    l(11, "Used for tasting", LineKind::Flow(F::BTasting)),
    l(12, "Removed for export", LineKind::Flow(F::BExport)),
    l(13, "Removed for family use", LineKind::Flow(F::BFamilyUse)),
    l(14, "Used for testing", LineKind::Flow(F::BTesting)),
    l(15, "", WriteIn(F::BWriteInDecrease)),
    l(16, "", WriteIn(F::BWriteInDecrease)),
    l(17, "", WriteIn(F::BWriteInDecrease)),
    l(18, "Breakage", LineKind::Flow(F::BBreakage)),
    l(
        19,
        "Inventory shortage",
        LineKind::Flow(F::BInventoryShortage),
    ),
    l(20, "On hand end of period", Closing),
    l(21, "TOTAL (Lines 8 through 20)", Total),
];

pub fn lines(section: Section) -> &'static [LineDef] {
    match section {
        Section::A => SECTION_A,
        Section::B => SECTION_B,
    }
}

pub fn section_title(section: Section) -> &'static str {
    match section {
        Section::A => "Part I — Section A: Bulk Wines",
        Section::B => "Part I — Section B: Bottled Wines",
    }
}

pub fn section_key(section: Section) -> &'static str {
    match section {
        Section::A => "A",
        Section::B => "B",
    }
}

pub fn closing_line(section: Section) -> u8 {
    lines(section)
        .iter()
        .find(|l| l.kind == Closing)
        .map(|l| l.number)
        .unwrap_or(0)
}

/// Line number a fixed flow lands on, for documentation and drill-down.
pub fn line_for_flow(flow: Flow) -> Option<(Section, u8)> {
    for section in [Section::A, Section::B] {
        for l in lines(section) {
            if l.kind == LineKind::Flow(flow) {
                return Some((section, l.number));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbering_is_contiguous() {
        for section in [Section::A, Section::B] {
            for (i, l) in lines(section).iter().enumerate() {
                assert_eq!(l.number as usize, i + 1);
            }
        }
        assert_eq!(SECTION_A.len(), 32);
        assert_eq!(SECTION_B.len(), 21);
        assert_eq!(closing_line(Section::A), 31);
        assert_eq!(closing_line(Section::B), 20);
    }

    #[test]
    fn every_part_i_flow_has_a_line() {
        for f in Flow::ALL {
            if f.section().is_none() {
                continue;
            }
            let found = [Section::A, Section::B].iter().any(|s| {
                lines(*s)
                    .iter()
                    .any(|l| l.kind.flow() == Some(f) && Some(*s) == f.section())
            });
            assert!(found, "{f:?} has no line");
        }
    }
}
