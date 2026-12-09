// AOQ4 KD-07 close (lane L-KD7C): 4-state session automaton, mirror of
// fmam-aoq4 src/session.rs (table shape follows bank_08_otp PPLAN_TRANSITIONS).
// Every refusal leaves the session unchanged except the sequence-exhaustion
// path, which forces Rekeying before refusing E584 (fmam session.rs:139-145);
// the epoch laws are KD-12 (equality :171-176, u64::MAX wrap refusal :191-206).
use crate::aoq4_refusal::{Aoq4Refusal, Aoq4Result};

/// Sequence numbers at or above this force a rekey (fmam session.rs:6).
pub const SEQ_LIMIT: u64 = 1u64 << 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Closed,
    Handshaking,
    Established,
    Rekeying,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Hello { seeded: bool },
    FinishVerified,
    Data { i2r: bool, epoch: u64, seq: u64 },
    RekeyInit,
    RekeyDone,
    Close,
    AuthFail,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    Hello,
    FinishVerified,
    Data,
    RekeyInit,
    RekeyDone,
    Close,
    AuthFail,
}

impl Event {
    pub fn kind(&self) -> EventKind {
        match self {
            Event::Hello { .. } => EventKind::Hello,
            Event::FinishVerified => EventKind::FinishVerified,
            Event::Data { .. } => EventKind::Data,
            Event::RekeyInit => EventKind::RekeyInit,
            Event::RekeyDone => EventKind::RekeyDone,
            Event::Close => EventKind::Close,
            Event::AuthFail => EventKind::AuthFail,
        }
    }
} // fmam session.rs:38-50

/// The full transition law: 11 rows, nothing else (fmam session.rs:52-68).
pub const TRANSITIONS: [(State, EventKind, State); 11] = [
    (State::Closed, EventKind::Hello, State::Handshaking),
    (
        State::Handshaking,
        EventKind::FinishVerified,
        State::Established,
    ),
    (State::Established, EventKind::Data, State::Established),
    (State::Established, EventKind::RekeyInit, State::Rekeying),
    (State::Rekeying, EventKind::RekeyDone, State::Established),
    (State::Handshaking, EventKind::Close, State::Closed),
    (State::Established, EventKind::Close, State::Closed),
    (State::Rekeying, EventKind::Close, State::Closed),
    (State::Handshaking, EventKind::AuthFail, State::Closed),
    (State::Established, EventKind::AuthFail, State::Closed),
    (State::Rekeying, EventKind::AuthFail, State::Closed),
];

pub fn transition(from: State, kind: EventKind) -> Option<State> {
    TRANSITIONS
        .iter()
        .find(|&&(s, k, _)| s == from && k == kind)
        .map(|&(_, _, n)| n)
} // fmam session.rs:70-75

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    state: State,
    epoch: u64,
    seeded: bool,
    last_seq_i2r: Option<u64>,
    last_seq_r2i: Option<u64>,
    exhausted: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Session {
            state: State::Closed,
            epoch: 0,
            seeded: false,
            last_seq_i2r: None,
            last_seq_r2i: None,
            exhausted: false,
        }
    } // fmam session.rs:87-103

    pub fn state(&self) -> State {
        self.state
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// KD-12 court constructor: a real `Session` (no test double) placed in
    /// [`State::Established`] at an arbitrary epoch. The epoch-wrap subject state
    /// (`u64::MAX`) is reachable only through 2^64-1 real rekeys — infeasible to
    /// drive — so the real state is constructed directly; every transition from
    /// this point on still runs through [`Session::step`]. Equality with the
    /// event-driven path is pinned by `epoch_wrap_court` (fmam session.rs:113-129).
    #[must_use]
    pub fn court_established_at_epoch(epoch: u64) -> Session {
        Session {
            state: State::Established,
            epoch,
            seeded: true,
            last_seq_i2r: None,
            last_seq_r2i: None,
            exhausted: false,
        }
    }

    pub fn last_seq(&self, i2r: bool) -> Option<u64> {
        if i2r {
            self.last_seq_i2r
        } else {
            self.last_seq_r2i
        }
    } // fmam session.rs:131-137

    /// Apply one event. Every refusal leaves `self` unchanged except the
    /// sequence-exhaustion path, which forces `Rekeying` before refusing E584.
    /// KD-12: an epoch regression, a forward epoch skip, and the `u64::MAX`
    /// epoch wrap all refuse E584 with zero state mutation — the silent wrap
    /// would reset the sequence space and re-open the original epoch's replay
    /// window. The session always survives a refused epoch transition (it is
    /// never terminated; `Close` and `AuthFail` remain lawful).
    pub fn step(&mut self, ev: Event) -> Aoq4Result<State> {
        if let Event::Hello { seeded: false } = ev {
            return Err(Aoq4Refusal::UnseededCryptoContext);
        }
        let next = match transition(self.state, ev.kind()) {
            Some(n) => n,
            None => {
                return Err(match (ev.kind(), self.state, self.exhausted) {
                    (EventKind::Data, State::Rekeying, true) => {
                        Aoq4Refusal::SequenceReplayOrEpoch
                    }
                    _ => Aoq4Refusal::StateMachineViolation,
                });
            }
        };
        match ev {
            Event::Hello { seeded } => {
                self.seeded = seeded;
                self.epoch = 0;
                self.last_seq_i2r = None;
                self.last_seq_r2i = None;
                self.exhausted = false;
            }
            Event::Data { i2r, epoch, seq } => {
                if !self.seeded {
                    return Err(Aoq4Refusal::UnseededCryptoContext);
                }
                // KD-12: the frame epoch must equal the session epoch exactly. A
                // regression (frame < session) and a forward skip both refuse E584
                // here, before any sequence accounting, so the session never mutates.
                if epoch != self.epoch {
                    return Err(Aoq4Refusal::SequenceReplayOrEpoch);
                }
                let last = self.last_seq(i2r);
                if matches!(last, Some(l) if seq <= l) {
                    return Err(Aoq4Refusal::SequenceReplayOrEpoch);
                }
                if seq >= SEQ_LIMIT {
                    self.state = State::Rekeying;
                    self.exhausted = true;
                    return Err(Aoq4Refusal::SequenceReplayOrEpoch);
                }
                if i2r {
                    self.last_seq_i2r = Some(seq);
                } else {
                    self.last_seq_r2i = Some(seq);
                }
            }
            Event::RekeyDone => {
                // KD-12: the epoch counter is monotonic for the life of the session.
                // A wrap at u64::MAX would mint epoch 0 again and reset both sequence
                // spaces, re-opening a replay window for the original epoch-0 frames.
                // Refuse E584 with zero state mutation. The session survives —
                // Close and AuthFail stay lawful.
                let next_epoch = self
                    .epoch
                    .checked_add(1)
                    .ok_or(Aoq4Refusal::SequenceReplayOrEpoch)?;
                self.epoch = next_epoch;
                self.last_seq_i2r = None;
                self.last_seq_r2i = None;
                self.exhausted = false;
            }
            Event::Close | Event::AuthFail => {
                self.seeded = false;
                self.exhausted = false;
            }
            Event::FinishVerified | Event::RekeyInit => {}
        }
        self.state = next;
        Ok(next)
    } // fmam session.rs:139-216
}
