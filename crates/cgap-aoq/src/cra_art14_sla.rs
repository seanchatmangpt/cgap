//! EU Cyber Resilience Act (Regulation (EU) 2024/2847) Article 14 reporting SLA evaluator.
//!
//! Pure `core` / `no_std`, zero-dependency, fail-closed implementation matching the
//! crate-level `#![no_std]` and `#![forbid(unsafe_code)]` guarantees.
//!
//! Note: `DCAT = false` is enforced unconditionally; any evaluation invoked with
//! `dcat_enabled == true` is rejected fail-closed with [`SlaError::DcatDisabledViolation`].

use core::fmt;

/// EU CRA Article 14 mandatory reporting stages and their statutory maximum elapsed seconds.
#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlaStage {
    /// Early warning notification: 24 hours (86,400 seconds) from awareness/detection.
    EarlyWarning24h = 86_400,
    /// Vulnerability/incident notification: 72 hours (259,200 seconds) from awareness/detection.
    Notification72h = 259_200,
    /// Final report: 14 days (1,209,600 seconds) from awareness/detection.
    FinalReport14d = 1_209_600,
}

impl SlaStage {
    /// Maximum allowed elapsed seconds between detection and report submission.
    #[inline]
    pub const fn limit_seconds(self) -> u64 {
        self as u64
    }

    /// Canonical identifier for diagnostics.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EarlyWarning24h => "early_warning_24h",
            Self::Notification72h => "notification_72h",
            Self::FinalReport14d => "final_report_14d",
        }
    }
}

/// Typed fail-closed refusal returned by [`evaluate_sla`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlaError {
    /// `dcat_enabled` was `true`; DCAT is prohibited (`DCAT = false`).
    DcatDisabledViolation,
    /// Report timestamp precedes detection timestamp.
    TimestampRegression {
        detected_at_s: u64,
        reported_at_s: u64,
    },
    /// Elapsed reporting time strictly exceeds the stage limit.
    DeadlineExceeded {
        stage: SlaStage,
        elapsed_s: u64,
        limit_s: u64,
    },
}

impl fmt::Display for SlaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::DcatDisabledViolation => {
                f.write_str("CRA Art. 14 SLA rejected: dcat_enabled must be false")
            }
            Self::TimestampRegression {
                detected_at_s,
                reported_at_s,
            } => write!(
                f,
                "CRA Art. 14 SLA rejected: reported_at_s ({reported_at_s}) < detected_at_s ({detected_at_s})"
            ),
            Self::DeadlineExceeded {
                stage,
                elapsed_s,
                limit_s,
            } => write!(
                f,
                "CRA Art. 14 SLA exceeded for {}: elapsed_s ({elapsed_s}) > limit_s ({limit_s})",
                stage.as_str()
            ),
        }
    }
}

/// Successful evaluation verdict produced by [`evaluate_sla`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlaVerdict {
    pub stage: SlaStage,
    pub detected_at_s: u64,
    pub reported_at_s: u64,
    pub elapsed_s: u64,
    pub limit_s: u64,
}

/// Evaluate compliance with an EU CRA Article 14 reporting deadline.
///
/// Rejects fail-closed when:
/// 1. `dcat_enabled == true` ([`SlaError::DcatDisabledViolation`]),
/// 2. `reported_at_s < detected_at_s` ([`SlaError::TimestampRegression`]), or
/// 3. `reported_at_s - detected_at_s > stage.limit_seconds()` ([`SlaError::DeadlineExceeded`]).
#[inline]
pub const fn evaluate_sla(
    stage: SlaStage,
    detected_at_s: u64,
    reported_at_s: u64,
    dcat_enabled: bool,
) -> Result<SlaVerdict, SlaError> {
    if dcat_enabled {
        return Err(SlaError::DcatDisabledViolation);
    }
    if reported_at_s < detected_at_s {
        return Err(SlaError::TimestampRegression {
            detected_at_s,
            reported_at_s,
        });
    }
    let elapsed_s = reported_at_s - detected_at_s;
    let limit_s = stage.limit_seconds();
    if elapsed_s > limit_s {
        return Err(SlaError::DeadlineExceeded {
            stage,
            elapsed_s,
            limit_s,
        });
    }
    Ok(SlaVerdict {
        stage,
        detected_at_s,
        reported_at_s,
        elapsed_s,
        limit_s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_discriminants_match_statute() {
        assert_eq!(SlaStage::EarlyWarning24h as u64, 86_400);
        assert_eq!(SlaStage::Notification72h as u64, 259_200);
        assert_eq!(SlaStage::FinalReport14d as u64, 1_209_600);
        assert_eq!(SlaStage::EarlyWarning24h.limit_seconds(), 86_400);
        assert_eq!(SlaStage::Notification72h.limit_seconds(), 259_200);
        assert_eq!(SlaStage::FinalReport14d.limit_seconds(), 1_209_600);
    }

    #[test]
    fn accepts_on_time_and_exact_boundary_for_all_stages() {
        let stages = [
            SlaStage::EarlyWarning24h,
            SlaStage::Notification72h,
            SlaStage::FinalReport14d,
        ];
        let base = 1_700_000_000_u64;
        for stage in stages {
            let zero = evaluate_sla(stage, base, base, false).expect("zero elapsed must pass");
            assert_eq!(zero.elapsed_s, 0);
            assert_eq!(zero.limit_s, stage.limit_seconds());

            let limit = stage.limit_seconds();
            let boundary =
                evaluate_sla(stage, base, base + limit, false).expect("exact boundary must pass");
            assert_eq!(boundary.stage, stage);
            assert_eq!(boundary.detected_at_s, base);
            assert_eq!(boundary.reported_at_s, base + limit);
            assert_eq!(boundary.elapsed_s, limit);
            assert_eq!(boundary.limit_s, limit);
        }
    }

    #[test]
    fn rejects_deadline_exceeded_by_one_second() {
        let stages = [
            SlaStage::EarlyWarning24h,
            SlaStage::Notification72h,
            SlaStage::FinalReport14d,
        ];
        let base = 1_700_000_000_u64;
        for stage in stages {
            let limit = stage.limit_seconds();
            let err = evaluate_sla(stage, base, base + limit + 1, false).unwrap_err();
            assert_eq!(
                err,
                SlaError::DeadlineExceeded {
                    stage,
                    elapsed_s: limit + 1,
                    limit_s: limit,
                }
            );
        }
    }

    #[test]
    fn rejects_dcat_enabled_fail_closed() {
        let err = evaluate_sla(SlaStage::EarlyWarning24h, 100, 100, true).unwrap_err();
        assert_eq!(err, SlaError::DcatDisabledViolation);

        // Precedence: dcat_enabled is rejected even when timestamps regress.
        let err_reg = evaluate_sla(SlaStage::Notification72h, 500, 100, true).unwrap_err();
        assert_eq!(err_reg, SlaError::DcatDisabledViolation);

        // Precedence: dcat_enabled is rejected even when deadline is exceeded.
        let err_exp = evaluate_sla(SlaStage::FinalReport14d, 0, 2_000_000, true).unwrap_err();
        assert_eq!(err_exp, SlaError::DcatDisabledViolation);
    }

    #[test]
    fn rejects_timestamp_regression() {
        let err = evaluate_sla(SlaStage::EarlyWarning24h, 1_000, 999, false).unwrap_err();
        assert_eq!(
            err,
            SlaError::TimestampRegression {
                detected_at_s: 1_000,
                reported_at_s: 999,
            }
        );
    }

    #[test]
    fn handles_u64_max_without_overflow() {
        let ok = evaluate_sla(SlaStage::EarlyWarning24h, u64::MAX, u64::MAX, false)
            .expect("zero elapsed at u64::MAX must pass");
        assert_eq!(ok.elapsed_s, 0);

        let err = evaluate_sla(SlaStage::EarlyWarning24h, 0, u64::MAX, false).unwrap_err();
        assert_eq!(
            err,
            SlaError::DeadlineExceeded {
                stage: SlaStage::EarlyWarning24h,
                elapsed_s: u64::MAX,
                limit_s: 86_400,
            }
        );
    }
}
