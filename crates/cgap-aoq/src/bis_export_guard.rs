//! BIS export-control guard (`cgap-aoq`, `#![no_std]`, zero-dep, no `unsafe`).
//!
//! Enforces the unconditional 30-day BIS CCATS filing/wait gate for
//! `BisClass::B2Ccats` and `BisClass::B3Ccats`. Neither `_profile_id` nor
//! `_compressed_target_days` may shorten or bypass the gate.

/// Refusal code returned when a B2/B3 classification lacks a filed CCATS
/// submission with at least `CCATS_MIN_WAIT_DAYS` elapsed.
pub const REFUSAL_BIS_CCATS_NOT_SATISFIED: u16 = 0xE820;

/// Minimum elapsed calendar days after CCATS filing required for B2/B3.
pub const CCATS_MIN_WAIT_DAYS: u32 = 30;

/// BIS export classification tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BisClass {
    /// Self-classification permitted without CCATS filing wait.
    B1SelfClass,
    /// Requires CCATS filing and at least 30 days elapsed.
    B2Ccats,
    /// Requires CCATS filing and at least 30 days elapsed.
    B3Ccats,
}

/// Permit decision returned by [`evaluate`] when the guard succeeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BisDecision {
    /// Allowed under self-classification (`B1SelfClass`).
    AllowSelfClass,
    /// Allowed after verified CCATS filing and >= 30 elapsed days (`B2Ccats`/`B3Ccats`).
    AllowCcatsCleared,
}

/// Evaluate whether an export under `class` is permitted.
///
/// Returns `Err(0xE820)` unconditionally for `BisClass::B2Ccats` and
/// `BisClass::B3Ccats` whenever `!(ccats_filed && ccats_days_elapsed >= 30)`.
/// `_profile_id` and `_compressed_target_days` are intentionally ignored so
/// compressed schedules or profile selection cannot bypass the gate.
#[inline]
pub const fn evaluate(
    class: BisClass,
    _profile_id: u16,
    _compressed_target_days: u32,
    ccats_filed: bool,
    ccats_days_elapsed: u32,
) -> Result<BisDecision, u16> {
    match class {
        BisClass::B1SelfClass => Ok(BisDecision::AllowSelfClass),
        BisClass::B2Ccats | BisClass::B3Ccats => {
            if ccats_filed && ccats_days_elapsed >= CCATS_MIN_WAIT_DAYS {
                Ok(BisDecision::AllowCcatsCleared)
            } else {
                Err(REFUSAL_BIS_CCATS_NOT_SATISFIED)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b1_self_class_allowed_without_ccats() {
        assert_eq!(
            evaluate(BisClass::B1SelfClass, 0x0014, 0, false, 0),
            Ok(BisDecision::AllowSelfClass)
        );
        assert_eq!(
            evaluate(BisClass::B1SelfClass, 0x0000, 1, false, 29),
            Ok(BisDecision::AllowSelfClass)
        );
        assert_eq!(
            evaluate(BisClass::B1SelfClass, 0x0014, 30, true, 30),
            Ok(BisDecision::AllowSelfClass)
        );
    }

    #[test]
    fn b2_refused_unless_filed_and_30_days_elapsed() {
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 0, false, 0),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 0, false, 30),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 0, false, 90),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 0, true, 0),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 1, true, 29),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 1, true, 30),
            Ok(BisDecision::AllowCcatsCleared)
        );
        assert_eq!(
            evaluate(BisClass::B2Ccats, 0x0014, 30, true, 45),
            Ok(BisDecision::AllowCcatsCleared)
        );
    }

    #[test]
    fn b3_refused_unless_filed_and_30_days_elapsed() {
        assert_eq!(
            evaluate(BisClass::B3Ccats, 0x0014, 0, false, 0),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B3Ccats, 0x0014, 0, false, 60),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B3Ccats, 0x0014, 0, true, 29),
            Err(0xE820)
        );
        assert_eq!(
            evaluate(BisClass::B3Ccats, 0x0014, 0, true, 30),
            Ok(BisDecision::AllowCcatsCleared)
        );
        assert_eq!(
            evaluate(BisClass::B3Ccats, 0x0000, 7, true, 31),
            Ok(BisDecision::AllowCcatsCleared)
        );
    }

    #[test]
    fn compressed_target_days_and_profile_cannot_bypass() {
        for &class in &[BisClass::B2Ccats, BisClass::B3Ccats] {
            for &profile_id in &[0x0000u16, 0x0014u16, u16::MAX] {
                for &compressed_days in &[0u32, 1u32, 7u32, 14u32, 30u32] {
                    assert_eq!(
                        evaluate(class, profile_id, compressed_days, true, 29),
                        Err(REFUSAL_BIS_CCATS_NOT_SATISFIED)
                    );
                    assert_eq!(
                        evaluate(class, profile_id, compressed_days, false, 365),
                        Err(REFUSAL_BIS_CCATS_NOT_SATISFIED)
                    );
                }
            }
        }
    }
}
