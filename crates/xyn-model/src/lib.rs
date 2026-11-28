//! Canonical project model for XynOS.
//!
//! This crate is the single source of truth for project state shapes. It must not depend on UI,
//! engine or transport crates (docs/13-rust-tui.md). Only the first validated value types exist
//! so far; the full model is designed with the control contract in December (D03).

use std::fmt;

/// Track gain in decibels, limited to the range a mixer fader exposes.
///
/// Values are validated on construction so that invalid gain never reaches the engine.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct GainDb(f32);

impl GainDb {
    /// Lowest settable gain. Lower values should be expressed as mute.
    pub const MIN: f32 = -144.0;
    /// Highest settable gain.
    pub const MAX: f32 = 24.0;
    /// Unity gain.
    pub const UNITY: Self = Self(0.0);

    /// Validates and wraps a gain in dB.
    pub fn new(db: f32) -> Result<Self, GainError> {
        if db.is_finite() && (Self::MIN..=Self::MAX).contains(&db) {
            Ok(Self(db))
        } else {
            Err(GainError(db))
        }
    }

    /// Gain in dB.
    pub fn db(self) -> f32 {
        self.0
    }

    /// Linear amplitude factor, `10^(dB/20)`.
    pub fn linear(self) -> f32 {
        10f32.powf(self.0 / 20.0)
    }
}

/// Returned when a gain is out of range or not a finite number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainError(pub f32);

impl fmt::Display for GainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "gain {} dB is outside {}..={} dB",
            self.0,
            GainDb::MIN,
            GainDb::MAX
        )
    }
}

impl std::error::Error for GainError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_is_linear_one() {
        assert_eq!(GainDb::UNITY.linear(), 1.0);
    }

    #[test]
    fn minus_six_db_is_about_half() {
        let g = GainDb::new(-6.0).unwrap().linear();
        assert!((g - 0.501_187).abs() < 1e-5, "{g}");
    }

    #[test]
    fn rejects_out_of_range_and_nan() {
        assert!(GainDb::new(GainDb::MAX + 0.1).is_err());
        assert!(GainDb::new(GainDb::MIN - 0.1).is_err());
        assert!(GainDb::new(f32::NAN).is_err());
        assert!(GainDb::new(f32::INFINITY).is_err());
    }

    #[test]
    fn accepts_bounds() {
        assert!(GainDb::new(GainDb::MIN).is_ok());
        assert!(GainDb::new(GainDb::MAX).is_ok());
    }
}
