// AOQ4 KD-07 close (lane L-KD7C): full closed refusal namespace, mirror of
// fmam-aoq4 src/refusal.rs:7-20 (codes), :24-37 (ALL), :47-63 (from_u16).
// fmam-aoq4 refusal.rs is the namespace authority; cgap-aoq is the independent
// second implementation, differentially pinned by
// tests/aoq4_frame_differential_court.rs (closed-set rows over the real APIs).
// Disjoint from fmam-abi RefusalCode 0xE501..0xE50A; 0xE5FF is never used.

/// AOQ4 refusal codes, `0xE580 + n` for n = 1..=12.
#[repr(u16)]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Aoq4Refusal {
    HeaderOrOpcodeInvalid = 0xE581,
    StateMachineViolation = 0xE582,
    AuthFail = 0xE583,
    SequenceReplayOrEpoch = 0xE584,
    LeaseSpentOrExpired = 0xE585,
    BudgetOrCapacityOverflow = 0xE586,
    ProfileDowngradeForbidden = 0xE587,
    UnseededCryptoContext = 0xE588,
    KemOrColdWitnessParam = 0xE589,
    QuorumDistinctSignerFail = 0xE58A,
    OntologyOrCanonicalSyntax = 0xE58B,
    PccfLadderProofInvalid = 0xE58C,
}

impl Aoq4Refusal {
    /// All twelve codes in ascending wire order (fmam refusal.rs:24-37).
    pub const ALL: [Aoq4Refusal; 12] = [
        Self::HeaderOrOpcodeInvalid,
        Self::StateMachineViolation,
        Self::AuthFail,
        Self::SequenceReplayOrEpoch,
        Self::LeaseSpentOrExpired,
        Self::BudgetOrCapacityOverflow,
        Self::ProfileDowngradeForbidden,
        Self::UnseededCryptoContext,
        Self::KemOrColdWitnessParam,
        Self::QuorumDistinctSignerFail,
        Self::OntologyOrCanonicalSyntax,
        Self::PccfLadderProofInvalid,
    ];

    /// Wire value.
    #[must_use]
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// Decode a wire value; anything outside 0xE581..=0xE58C is `None`
    /// (fmam refusal.rs:47-63).
    #[must_use]
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0xE581 => Some(Self::HeaderOrOpcodeInvalid),
            0xE582 => Some(Self::StateMachineViolation),
            0xE583 => Some(Self::AuthFail),
            0xE584 => Some(Self::SequenceReplayOrEpoch),
            0xE585 => Some(Self::LeaseSpentOrExpired),
            0xE586 => Some(Self::BudgetOrCapacityOverflow),
            0xE587 => Some(Self::ProfileDowngradeForbidden),
            0xE588 => Some(Self::UnseededCryptoContext),
            0xE589 => Some(Self::KemOrColdWitnessParam),
            0xE58A => Some(Self::QuorumDistinctSignerFail),
            0xE58B => Some(Self::OntologyOrCanonicalSyntax),
            0xE58C => Some(Self::PccfLadderProofInvalid),
            _ => None,
        }
    }
}

pub type Aoq4Result<T> = Result<T, Aoq4Refusal>;

// Bridging: the pre-existing header/KDF surface (lane C02) carries a 3-variant
// subset enum in crate::aoq4_header. The frame layer speaks the full namespace,
// so the subset lifts losslessly into it. (aoq4_header.rs is NOT in this
// lane's lease; the bridge lives here instead of widening the foreign type.)
impl From<crate::aoq4_header::Aoq4Refusal> for Aoq4Refusal {
    fn from(r: crate::aoq4_header::Aoq4Refusal) -> Self {
        match r {
            crate::aoq4_header::Aoq4Refusal::HeaderOrOpcodeInvalid => {
                Self::HeaderOrOpcodeInvalid
            }
            crate::aoq4_header::Aoq4Refusal::BudgetOrCapacityOverflow => {
                Self::BudgetOrCapacityOverflow
            }
            crate::aoq4_header::Aoq4Refusal::ProfileDowngradeForbidden => {
                Self::ProfileDowngradeForbidden
            }
        }
    }
}

// Bridging: the nullifier directory store (lane C03) returns its own typed
// spend refusal; map it onto the AOQ4 wire codes exactly as fmam-aoq4's
// NullifierDirStore::spend returns them directly (nullifier.rs:36-56:
// already-spent -> E585, any other io failure -> E586).
#[cfg(feature = "nullifier-fs")]
impl From<crate::nullifier_dir_store::NullifierRefusal> for Aoq4Refusal {
    fn from(r: crate::nullifier_dir_store::NullifierRefusal) -> Self {
        match r {
            crate::nullifier_dir_store::NullifierRefusal::LeaseSpent => {
                Self::LeaseSpentOrExpired
            }
            crate::nullifier_dir_store::NullifierRefusal::Io => Self::BudgetOrCapacityOverflow,
        }
    }
}
