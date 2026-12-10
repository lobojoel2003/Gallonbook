//! Tax classes, which are the columns of Form 5120.17.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The wine tax classes reported on Form 5120.17, plus `Juice` for juice and
/// must that has not finished fermenting. Juice is tracked through the same
/// ledger so tanks reconcile, but it is not wine and does not appear in Part I.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaxClass {
    Juice,
    #[serde(rename = "not_over_16")]
    NotOver16,
    #[serde(rename = "over_16_to_21")]
    Over16To21,
    #[serde(rename = "over_21_to_24")]
    Over21To24,
    ArtificiallyCarbonated,
    Sparkling,
    HardCider,
}

impl TaxClass {
    /// The six wine columns of Part I, in form order.
    pub const FORM: [TaxClass; 6] = [
        TaxClass::NotOver16,
        TaxClass::Over16To21,
        TaxClass::Over21To24,
        TaxClass::ArtificiallyCarbonated,
        TaxClass::Sparkling,
        TaxClass::HardCider,
    ];

    pub const ALL: [TaxClass; 7] = [
        TaxClass::Juice,
        TaxClass::NotOver16,
        TaxClass::Over16To21,
        TaxClass::Over21To24,
        TaxClass::ArtificiallyCarbonated,
        TaxClass::Sparkling,
        TaxClass::HardCider,
    ];

    pub fn is_wine(self) -> bool {
        self != TaxClass::Juice
    }

    /// Column index (0..6) on the form, `None` for juice.
    pub fn column(self) -> Option<usize> {
        TaxClass::FORM.iter().position(|c| *c == self)
    }

    /// Column letter as printed on the form.
    pub fn letter(self) -> &'static str {
        match self {
            TaxClass::Juice => "-",
            TaxClass::NotOver16 => "a",
            TaxClass::Over16To21 => "b",
            TaxClass::Over21To24 => "c",
            TaxClass::ArtificiallyCarbonated => "d",
            TaxClass::Sparkling => "e",
            TaxClass::HardCider => "f",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TaxClass::Juice => "Juice / must",
            TaxClass::NotOver16 => "Not over 16 percent",
            TaxClass::Over16To21 => "Over 16 to 21 percent",
            TaxClass::Over21To24 => "Over 21 to 24 percent",
            TaxClass::ArtificiallyCarbonated => "Artificially carbonated wine",
            TaxClass::Sparkling => "Sparkling wine",
            TaxClass::HardCider => "Hard cider",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            TaxClass::Juice => "Juice",
            TaxClass::NotOver16 => "≤16%",
            TaxClass::Over16To21 => "16–21%",
            TaxClass::Over21To24 => "21–24%",
            TaxClass::ArtificiallyCarbonated => "Carbonated",
            TaxClass::Sparkling => "Sparkling",
            TaxClass::HardCider => "Hard cider",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TaxClass::Juice => "juice",
            TaxClass::NotOver16 => "not_over_16",
            TaxClass::Over16To21 => "over_16_to_21",
            TaxClass::Over21To24 => "over_21_to_24",
            TaxClass::ArtificiallyCarbonated => "artificially_carbonated",
            TaxClass::Sparkling => "sparkling",
            TaxClass::HardCider => "hard_cider",
        }
    }

    /// Still-wine class for a measured alcohol content (percent by volume).
    /// Returns `None` above 24 percent, which is not wine for tax purposes.
    pub fn still_wine_for_abv(abv: f64) -> Option<TaxClass> {
        if !abv.is_finite() || abv < 0.0 {
            None
        } else if abv <= 16.0 {
            Some(TaxClass::NotOver16)
        } else if abv <= 21.0 {
            Some(TaxClass::Over16To21)
        } else if abv <= 24.0 {
            Some(TaxClass::Over21To24)
        } else {
            None
        }
    }
}

impl fmt::Display for TaxClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl FromStr for TaxClass {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        TaxClass::ALL
            .iter()
            .copied()
            .find(|c| c.key() == s)
            .ok_or_else(|| format!("unknown tax class `{s}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abv_to_class() {
        assert_eq!(
            TaxClass::still_wine_for_abv(13.5),
            Some(TaxClass::NotOver16)
        );
        assert_eq!(
            TaxClass::still_wine_for_abv(16.0),
            Some(TaxClass::NotOver16)
        );
        assert_eq!(
            TaxClass::still_wine_for_abv(16.1),
            Some(TaxClass::Over16To21)
        );
        assert_eq!(
            TaxClass::still_wine_for_abv(19.5),
            Some(TaxClass::Over16To21)
        );
        assert_eq!(
            TaxClass::still_wine_for_abv(22.0),
            Some(TaxClass::Over21To24)
        );
        assert_eq!(TaxClass::still_wine_for_abv(25.0), None);
    }

    #[test]
    fn keys_round_trip() {
        for c in TaxClass::ALL {
            assert_eq!(c.key().parse::<TaxClass>().unwrap(), c);
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.key()));
        }
        assert_eq!(TaxClass::Juice.column(), None);
        assert_eq!(TaxClass::HardCider.column(), Some(5));
    }
}
