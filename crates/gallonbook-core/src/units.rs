//! Volumes. Everything is stored as integer thousandths of a US wine gallon so
//! that the ledger sums exactly; floating point only appears at the edges
//! (JSON, user input, display).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Liters in one US gallon (exact by definition).
pub const LITERS_PER_GALLON: f64 = 3.785_411_784;

/// A volume in thousandths of a US wine gallon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gallons(pub i64);

impl Gallons {
    pub const ZERO: Gallons = Gallons(0);

    pub fn from_f64(gallons: f64) -> Self {
        if !gallons.is_finite() {
            return Self::ZERO;
        }
        Self((gallons * 1000.0).round() as i64)
    }

    pub fn whole(gallons: i64) -> Self {
        Self(gallons * 1000)
    }

    pub fn from_liters(liters: f64) -> Self {
        Self::from_f64(liters / LITERS_PER_GALLON)
    }

    /// Volume of `bottles` containers of `ml` milliliters each.
    pub fn from_bottles(bottles: i64, ml: u32) -> Self {
        let milli = (bottles as f64) * (ml as f64) / LITERS_PER_GALLON;
        Self(milli.round() as i64)
    }

    /// How many whole bottles of `ml` fit in this volume (rounded to nearest).
    pub fn to_bottles(self, ml: u32) -> i64 {
        if ml == 0 {
            return 0;
        }
        ((self.0 as f64) * LITERS_PER_GALLON / (ml as f64)).round() as i64
    }

    pub fn as_f64(self) -> f64 {
        self.0 as f64 / 1000.0
    }

    pub fn milli(self) -> i64 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    /// Round to the reporting precision, returning the value in reporting
    /// units (whole gallons or tenths). Rounds half away from zero.
    pub fn round_to(self, precision: Precision) -> i64 {
        let unit = precision.unit_milli();
        let q = self.0 / unit;
        let r = self.0 % unit;
        if r.abs() * 2 >= unit {
            q + self.0.signum()
        } else {
            q
        }
    }

    /// Human-friendly: one decimal at most, with thousands separators:
    /// `1,640.5`, `12`, `0.2`.
    pub fn short(self) -> String {
        let tenths = (self.0 as f64 / 100.0).round() as i64;
        let p = Precision::Tenths;
        let s = p.format_units(tenths);
        s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
    }

    /// Fraction of `total`, or 0 when total is zero.
    pub fn ratio(self, total: Gallons) -> f64 {
        if total.0 == 0 {
            0.0
        } else {
            self.0 as f64 / total.0 as f64
        }
    }

    /// Scale by a fraction, rounding to the nearest thousandth.
    pub fn scale(self, factor: f64) -> Self {
        Self(((self.0 as f64) * factor).round() as i64)
    }
}

impl Add for Gallons {
    type Output = Gallons;
    fn add(self, rhs: Self) -> Self {
        Gallons(self.0 + rhs.0)
    }
}
impl Sub for Gallons {
    type Output = Gallons;
    fn sub(self, rhs: Self) -> Self {
        Gallons(self.0 - rhs.0)
    }
}
impl Neg for Gallons {
    type Output = Gallons;
    fn neg(self) -> Self {
        Gallons(-self.0)
    }
}
impl AddAssign for Gallons {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}
impl SubAssign for Gallons {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}
impl Sum for Gallons {
    fn sum<I: Iterator<Item = Gallons>>(iter: I) -> Self {
        Gallons(iter.map(|g| g.0).sum())
    }
}
impl<'a> Sum<&'a Gallons> for Gallons {
    fn sum<I: Iterator<Item = &'a Gallons>>(iter: I) -> Self {
        Gallons(iter.map(|g| g.0).sum())
    }
}

impl fmt::Display for Gallons {
    /// Up to three decimals, trailing zeros trimmed: `12`, `12.5`, `0.198`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let a = self.0.unsigned_abs();
        let whole = a / 1000;
        let frac = a % 1000;
        if frac == 0 {
            write!(f, "{sign}{whole}")
        } else {
            let s = format!("{frac:03}");
            write!(f, "{sign}{whole}.{}", s.trim_end_matches('0'))
        }
    }
}

impl Serialize for Gallons {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.as_f64())
    }
}

impl<'de> Deserialize<'de> for Gallons {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = f64::deserialize(d)?;
        if !v.is_finite() {
            return Err(serde::de::Error::custom("gallons must be a finite number"));
        }
        Ok(Gallons::from_f64(v))
    }
}

/// Precision used on the report. TTB accepts whole wine gallons; some
/// wineries keep tenths in their records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Precision {
    #[default]
    Whole,
    Tenths,
}

impl Precision {
    pub fn unit_milli(self) -> i64 {
        match self {
            Precision::Whole => 1000,
            Precision::Tenths => 100,
        }
    }

    pub fn decimals(self) -> usize {
        match self {
            Precision::Whole => 0,
            Precision::Tenths => 1,
        }
    }

    /// Format a value already in reporting units, with thousands separators.
    pub fn format_units(self, units: i64) -> String {
        let neg = units < 0;
        let a = units.unsigned_abs();
        let (whole, frac) = match self {
            Precision::Whole => (a, None),
            Precision::Tenths => (a / 10, Some(a % 10)),
        };
        let digits = whole.to_string();
        let mut grouped = String::new();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(ch);
        }
        let mut out = String::new();
        if neg {
            out.push('-');
        }
        out.push_str(&grouped);
        if let Some(f) = frac {
            out.push('.');
            out.push_str(&f.to_string());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottles_round_trip() {
        // 12 x 750 mL = 9 L = 2.378 gal
        let g = Gallons::from_bottles(12, 750);
        assert_eq!(g, Gallons(2378));
        assert_eq!(g.to_bottles(750), 12);
        // 1,200 cases of 750 mL
        let g = Gallons::from_bottles(14_400, 750);
        assert_eq!(g.round_to(Precision::Whole), 2853);
    }

    #[test]
    fn rounding_half_away_from_zero() {
        assert_eq!(Gallons(1500).round_to(Precision::Whole), 2);
        assert_eq!(Gallons(1499).round_to(Precision::Whole), 1);
        assert_eq!(Gallons(-1500).round_to(Precision::Whole), -2);
        assert_eq!(Gallons(1250).round_to(Precision::Tenths), 13);
        assert_eq!(Gallons(1249).round_to(Precision::Tenths), 12);
    }

    #[test]
    fn display_and_format() {
        assert_eq!(Gallons(12_000).to_string(), "12");
        assert_eq!(Gallons(12_500).to_string(), "12.5");
        assert_eq!(Gallons(-198).to_string(), "-0.198");
        assert_eq!(Precision::Whole.format_units(1_234_567), "1,234,567");
        assert_eq!(Precision::Tenths.format_units(12_345), "1,234.5");
        assert_eq!(Precision::Whole.format_units(-950), "-950");
        assert_eq!(Gallons(1_640_508).short(), "1,640.5");
        assert_eq!(Gallons(12_000).short(), "12");
        assert_eq!(Gallons(-4_000).short(), "-4");
    }

    #[test]
    fn serde_as_number() {
        let g: Gallons = serde_json::from_str("123.4567").unwrap();
        assert_eq!(g, Gallons(123_457));
        assert_eq!(serde_json::to_string(&Gallons(500)).unwrap(), "0.5");
    }
}
