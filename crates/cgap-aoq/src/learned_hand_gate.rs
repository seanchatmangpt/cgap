//! REQ-SOC-01 Learned Hand gate (exact integer arithmetic, `#![no_std]`, zero deps).
//!
//! Enforces the fail-closed admission predicate:
//! - `check_proof_basis == true`
//! - `continuous_stream == true`
//! - `evidence_age_s <= MAX_EVIDENCE_AGE_S` (`86_400` seconds)
//! - `lawful_pathway_active == true`
//! - `prob_bps <= 10_000`
//! - `ceil_pl = (prob_bps.saturating_mul(loss).saturating_add(9999)) / 10000`
//! - `burden < ceil_pl`

#![forbid(unsafe_code)]

/// Maximum permitted evidence age in seconds (24 hours).
pub const MAX_EVIDENCE_AGE_S: u64 = 86_400;

/// Basis-point denominator (100% = 10,000 bps).
pub const BPS_DENOMINATOR: u128 = 10_000;

/// Ceiling rounding offset for basis-point division (`BPS_DENOMINATOR - 1`).
pub const BPS_CEIL_OFFSET: u128 = 9_999;

/// Input tuple evaluated by the REQ-SOC-01 Learned Hand gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearnedHandInput {
    /// Whether the underlying proof basis has passed verification.
    pub check_proof_basis: bool,
    /// Whether the evidence comes from a continuous stream.
    pub continuous_stream: bool,
    /// Age of the evidence in seconds. Must be `<= MAX_EVIDENCE_AGE_S` (86,400).
    pub evidence_age_s: u64,
    /// Whether a lawful pathway is currently active.
    pub lawful_pathway_active: bool,
    /// Probability of harm expressed in basis points (0..=10,000).
    pub prob_bps: u128,
    /// Loss magnitude in integer units.
    pub loss: u128,
    /// Burden of precaution in the same integer units as `loss`.
    pub burden: u128,
}

/// Typed fail-closed refusal reasons for REQ-SOC-01 Learned Hand evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearnedHandRefusal {
    /// `check_proof_basis` is false.
    MissingProofBasis,
    /// `continuous_stream` is false.
    StreamNotContinuous,
    /// `evidence_age_s` exceeds `MAX_EVIDENCE_AGE_S` (86,400 seconds).
    StaleEvidence { age_s: u64, max_age_s: u64 },
    /// `lawful_pathway_active` is false.
    LawfulPathwayInactive,
    /// `prob_bps` exceeds 10,000 basis points.
    ProbabilityOutOfRange { prob_bps: u128 },
    /// Burden is greater than or equal to `ceil(P * L)`.
    BurdenNotBelowExpectedLoss { burden: u128, ceil_pl: u128 },
}

/// Successful admission outcome produced by the REQ-SOC-01 Learned Hand gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearnedHandAdmit {
    /// Exact integer `ceil(prob_bps * loss / 10_000)`.
    pub ceil_pl: u128,
    /// Slack between expected loss ceiling and burden (`ceil_pl - burden`, always >= 1).
    pub margin: u128,
}

/// Computes `ceil_pl = (prob_bps.saturating_mul(loss).saturating_add(9999)) / 10000`.
#[inline]
pub const fn ceil_expected_loss(prob_bps: u128, loss: u128) -> u128 {
    prob_bps.saturating_mul(loss).saturating_add(BPS_CEIL_OFFSET) / BPS_DENOMINATOR
}

/// Evaluates the REQ-SOC-01 Learned Hand gate fail-closed.
pub const fn evaluate_learned_hand(
    input: &LearnedHandInput,
) -> Result<LearnedHandAdmit, LearnedHandRefusal> {
    if !input.check_proof_basis {
        return Err(LearnedHandRefusal::MissingProofBasis);
    }
    if !input.continuous_stream {
        return Err(LearnedHandRefusal::StreamNotContinuous);
    }
    if input.evidence_age_s > MAX_EVIDENCE_AGE_S {
        return Err(LearnedHandRefusal::StaleEvidence {
            age_s: input.evidence_age_s,
            max_age_s: MAX_EVIDENCE_AGE_S,
        });
    }
    if !input.lawful_pathway_active {
        return Err(LearnedHandRefusal::LawfulPathwayInactive);
    }
    if input.prob_bps > BPS_DENOMINATOR {
        return Err(LearnedHandRefusal::ProbabilityOutOfRange {
            prob_bps: input.prob_bps,
        });
    }

    let ceil_pl = ceil_expected_loss(input.prob_bps, input.loss);
    if input.burden >= ceil_pl {
        return Err(LearnedHandRefusal::BurdenNotBelowExpectedLoss {
            burden: input.burden,
            ceil_pl,
        });
    }

    Ok(LearnedHandAdmit {
        ceil_pl,
        margin: ceil_pl - input.burden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_input() -> LearnedHandInput {
        LearnedHandInput {
            check_proof_basis: true,
            continuous_stream: true,
            evidence_age_s: MAX_EVIDENCE_AGE_S,
            lawful_pathway_active: true,
            prob_bps: 1,
            loss: 1,
            burden: 0,
        }
    }

    #[test]
    fn admits_at_exact_boundaries() {
        // ceil(1 * 1 / 10000) == 1; burden 0 < 1; age == 86400.
        let admit = evaluate_learned_hand(&valid_input()).expect("boundary input must admit");
        assert_eq!(admit.ceil_pl, 1);
        assert_eq!(admit.margin, 1);
    }

    #[test]
    fn ceil_rounding_is_exact() {
        assert_eq!(ceil_expected_loss(0, 100_000), 0);
        assert_eq!(ceil_expected_loss(1, 0), 0);
        assert_eq!(ceil_expected_loss(1, 1), 1);
        assert_eq!(ceil_expected_loss(1, 10_000), 1);
        assert_eq!(ceil_expected_loss(1, 10_001), 2);
        assert_eq!(ceil_expected_loss(2_500, 10_000), 2_500);
        assert_eq!(ceil_expected_loss(3_333, 3), 1);
        assert_eq!(ceil_expected_loss(10_000, 42), 42);
    }

    #[test]
    fn saturates_on_u128_overflow() {
        let sat = ceil_expected_loss(10_000, u128::MAX);
        assert_eq!(sat, u128::MAX / BPS_DENOMINATOR);
    }

    #[test]
    fn rejects_missing_proof_basis() {
        let mut input = valid_input();
        input.check_proof_basis = false;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::MissingProofBasis)
        );
    }

    #[test]
    fn rejects_non_continuous_stream() {
        let mut input = valid_input();
        input.continuous_stream = false;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::StreamNotContinuous)
        );
    }

    #[test]
    fn rejects_stale_evidence() {
        let mut input = valid_input();
        input.evidence_age_s = MAX_EVIDENCE_AGE_S + 1;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::StaleEvidence {
                age_s: MAX_EVIDENCE_AGE_S + 1,
                max_age_s: MAX_EVIDENCE_AGE_S,
            })
        );
    }

    #[test]
    fn rejects_inactive_lawful_pathway() {
        let mut input = valid_input();
        input.lawful_pathway_active = false;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::LawfulPathwayInactive)
        );
    }

    #[test]
    fn rejects_probability_out_of_range() {
        let mut input = valid_input();
        input.prob_bps = BPS_DENOMINATOR + 1;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::ProbabilityOutOfRange {
                prob_bps: BPS_DENOMINATOR + 1,
            })
        );
    }

    #[test]
    fn rejects_burden_equal_or_above_ceil_pl() {
        let mut eq_input = valid_input();
        eq_input.prob_bps = 500;
        eq_input.loss = 200; // ceil_pl = 10
        eq_input.burden = 10;
        assert_eq!(
            evaluate_learned_hand(&eq_input),
            Err(LearnedHandRefusal::BurdenNotBelowExpectedLoss {
                burden: 10,
                ceil_pl: 10,
            })
        );

        let mut gt_input = eq_input;
        gt_input.burden = 11;
        assert_eq!(
            evaluate_learned_hand(&gt_input),
            Err(LearnedHandRefusal::BurdenNotBelowExpectedLoss {
                burden: 11,
                ceil_pl: 10,
            })
        );
    }

    #[test]
    fn rejects_zero_expected_loss_even_with_zero_burden() {
        let mut input = valid_input();
        input.prob_bps = 0;
        input.loss = 1_000_000;
        input.burden = 0;
        assert_eq!(
            evaluate_learned_hand(&input),
            Err(LearnedHandRefusal::BurdenNotBelowExpectedLoss {
                burden: 0,
                ceil_pl: 0,
            })
        );
    }
}
