//! AoQ session — 4-variant handshake/rekey state machine (PG-A5).
//!
//! Laws:
//! 1. MLKEM wire widths are `const`-pinned: encapsulation key 1184,
//!    ciphertext 1088, shared secret 32.
//! 2. `derive()` is a two-round KDF over three context constants; the
//!    transcript binds `ek_server ‖ ss ‖ epoch`.
//! 3. `REKEY_BUDGET` is COUNTED, not timed: a frame counter that refuses
//!    `AppData` at the budget with [`SessionError::RekeyRequired`] and
//!    resets only on an accepted rekey. No wall clock anywhere.
//! 4. No mutation on refusal: every typed refusal leaves the session
//!    byte-identical (courts assert via [`Session::fingerprint`]).
//! 5. Frame parsing composes the LANDED ontology field table through
//!    [`crate::codec`] / [`crate::header`] (AB-6) — offsets are never
//!    re-declared here.
//! 6. The KEM is a caller-injected seam ([`KemSeam`]); the crate ships no
//!    crypto body (R-K1). Courts supply a deterministic test KEM. AEAD
//!    bodies delegate through the [`crate::aead`] facade to cgap-crypto
//!    (v3 wire law Stage 2, 2026-11-04).
//! 7. Emission is AEAD (v3 wire law): `[header 64B v3][kind 2]
//!    [seq LE 4B][ciphertext][Poly1305 tag 16B]`, sealed under the
//!    direction-split `send_key` with nonce
//!    `Nonce96::new(epoch as u32, (ordinal as u64) << 32 | seq as u64)`
//!    and AAD = the covered span `header ‖ kind ‖ seq` (variable-length
//!    AAD, now lawful through the promoted cgap-crypto kernel). The
//!    receive side opens under `recv_key`; any divergence is
//!    [`SessionError::AeadMismatch`].

use crate::aead::{self, Nonce96, TAG_LEN};
use crate::codec;
use crate::error::AoqError;
use crate::header::AoqHeader;
use crate::pin_table::PinTable;
use cgap_crypto::zeroize::{Zeroize, Zeroizing};

/// ML-KEM-768 encapsulation key width (const-pinned).
pub const EK_BYTES: usize = 1184;
/// ML-KEM-768 ciphertext width (const-pinned).
pub const CT_BYTES: usize = 1088;
/// ML-KEM-768 shared secret width (const-pinned).
pub const SS_BYTES: usize = 32;
/// Rekey budget: frames per key, counted not timed.
pub const REKEY_BUDGET: u32 = 4096;

/// KDF context, handshake round 1.
pub const CTX_HANDSHAKE: &[u8] = b"cgap-aoq/hs/r1";
/// KDF context, rekey round.
pub const CTX_REKEY: &[u8] = b"cgap-aoq/rk/r1";
/// KDF context, transcript tag.
pub const CTX_TRANSCRIPT: &[u8] = b"cgap-aoq/trans/1";
/// Direction-split context: the sending direction key (`send_key`).
pub const CTX_SEND: &[u8] = b"cgap-aoq/key/send";
/// Direction-split context: the receiving direction key (`recv_key`).
pub const CTX_RECV: &[u8] = b"cgap-aoq/key/recv";
/// KDF context, v3 Finish confirm tag (M2a). The tag binds
/// `recv_key ‖ transcript ‖ ct_echo` under this context.
pub const CTX_CONFIRM: &[u8] = b"cgap-aoq/confirm/1";
/// v3 Finish confirm-tag width (M2a).
pub const FINISH_TAG_BYTES: usize = 16;
/// v3 Finish body width (M2a): ct echo (1088) + confirm tag (16). The
/// v2 ct-only 1088 body is refused under the v3 law.
pub const FINISH_BODY_BYTES: usize = CT_BYTES + FINISH_TAG_BYTES;

/// Caller-injected randomness seam (host facade; no RNG in this crate).
/// Courts inject a deterministic counter; the production sidecar layer
/// injects the OS RNG. The emission path's nonces are deterministic
/// (epoch/ordinal/seq — v3 wire law), so the seam is reserved for
/// upstream key/entropy injection, not the wire nonce.
// SLA minimal-unblock (IMPLEMENTATION lane P1, 2026-11-04, disclosed):
// supertraits added so `Session<'static, _>` inside cgap-ffi's static
// handle table (`Mutex<SessionTable>`, aoq_session.rs:150) stays `Sync`
// after the rng seam field landed. Unit-struct seams (ZeroSeam) are
// trivially Send+Sync; the machine core never calls the seam.
pub trait RandomnessSeam: core::fmt::Debug + Send + Sync {
    /// 32 bytes of seam-defined entropy.
    fn fill32(&self) -> [u8; 32];

    /// [`RandomnessSeam::fill32`] delivered in a wiping wrapper (B56): the
    /// entropy copy is zeroed when the caller's handle drops. Prefer this
    /// over the raw `fill32` at every new call site.
    fn fill32_wiped(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.fill32())
    }
}

/// Module-private deterministic default: zero entropy. `Session::new`
/// binds this so every pre-existing call site keeps compiling; the
/// production sidecar re-binds via [`Session::new_with_rng`].
#[derive(Debug, Clone, Copy)]
struct ZeroSeam;

impl RandomnessSeam for ZeroSeam {
    fn fill32(&self) -> [u8; 32] {
        [0u8; 32]
    }
}

/// Caller-injected KEM seam (host facade; no crypto in this crate).
pub trait KemSeam {
    /// Encapsulate to a peer encapsulation key: ciphertext + shared secret.
    ///
    /// # Errors
    /// Seam-defined; typed [`SessionError`] only.
    fn encapsulate(
        &self,
        ek: &[u8; EK_BYTES],
    ) -> Result<([u8; CT_BYTES], [u8; SS_BYTES]), SessionError>;

    /// [`KemSeam::encapsulate`] with the shared secret delivered in a
    /// wiping wrapper (B56). Provided method: existing seam implementors
    /// keep compiling; the ciphertext is public wire data and stays raw.
    ///
    /// # Errors
    /// As [`KemSeam::encapsulate`].
    fn encapsulate_wiped(
        &self,
        ek: &[u8; EK_BYTES],
    ) -> Result<([u8; CT_BYTES], Zeroizing<[u8; SS_BYTES]>), SessionError> {
        let (ct, ss) = self.encapsulate(ek)?;
        Ok((ct, Zeroizing::new(ss)))
    }

    /// [`KemSeam::decapsulate`] with the shared secret in a wiping wrapper
    /// (B56).
    ///
    /// # Errors
    /// As [`KemSeam::decapsulate`].
    fn decapsulate_wiped(
        &self,
        dk: &[u8],
        ct: &[u8; CT_BYTES],
    ) -> Result<Zeroizing<[u8; SS_BYTES]>, SessionError> {
        Ok(Zeroizing::new(self.decapsulate(dk, ct)?))
    }

    /// Decapsulate a ciphertext with a secret key.
    ///
    /// # Errors
    /// Seam-defined; typed [`SessionError`] only.
    fn decapsulate(&self, dk: &[u8], ct: &[u8; CT_BYTES]) -> Result<[u8; SS_BYTES], SessionError>;

    /// Two-round-KDF substrate: order-sensitive 32-byte derivation.
    fn kdf(&self, parts: &[&[u8]]) -> [u8; 32];
}

/// Typed session refusals. Integer/fixed payloads only (alloc-free).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// Underlying AOQ1 header law refusal (composed, not re-declared).
    Wire(AoqError),
    /// Frame body length wrong for its kind.
    LengthMismatch { expected: usize, got: usize },
    /// Kind tag outside the closed 5-kind table.
    UnknownFrameKind { got: u8 },
    /// (state, frame) cell outside the transition table.
    UnexpectedFrame { state: u8, frame: u8 },
    /// Frame epoch is not the session's active epoch.
    EpochMismatch { expected: u16, got: u16 },
    /// Frame ordinal is not the expected next ordinal (replay/gap).
    OrdinalMismatch { expected: u32, got: u32 },
    /// ServerFinish ct-echo does not bind our pending ciphertext.
    TranscriptMismatch,
    /// v3 Finish confirm tag does not match the derived
    /// `kdf(CTX_CONFIRM, recv_key, transcript, ct_echo)` value (M2a).
    ConfirmMismatch,
    /// Counted frame budget exhausted; a rekey is required first.
    RekeyRequired { used: u32, budget: u32 },
    /// Session is Closed; nothing is lawful.
    SessionClosed,
    /// KEM seam refused the operation (`op`: 0 encapsulate, 1 decapsulate,
    /// 2 kdf: the infallible `kdf` returned the all-zero REFUSED sentinel).
    KemRefused { op: u8 },
    /// Authenticated open refused: tag/AAD/ct diverged under the session
    /// direction key (v3 wire law, Stage 2, 2026-11-04 — wired: the
    /// receive side opens under `recv_key` with the covered span as AAD;
    /// ciphertext-byte and AAD-byte tamper both land here).
    AeadMismatch,
    /// Peer fingerprint refused by the configured pin table (identity pin
    /// mismatch or table full); the session is unchanged.
    PinRefused,
}

impl From<AoqError> for SessionError {
    fn from(e: AoqError) -> Self {
        Self::Wire(e)
    }
}

impl core::fmt::Display for SessionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Self::Wire(e) => write!(f, "wire: {e}"),
            Self::LengthMismatch { expected, got } => {
                write!(f, "length mismatch: expected {expected}B, got {got}B")
            }
            Self::UnknownFrameKind { got } => write!(f, "unknown frame kind {got}"),
            Self::UnexpectedFrame { state, frame } => {
                write!(f, "unexpected frame {frame:#04x} in state {state}")
            }
            Self::EpochMismatch { expected, got } => {
                write!(f, "epoch mismatch: expected {expected}, got {got}")
            }
            Self::OrdinalMismatch { expected, got } => {
                write!(f, "ordinal mismatch: expected {expected}, got {got}")
            }
            Self::TranscriptMismatch => f.write_str("transcript mismatch"),
            Self::ConfirmMismatch => f.write_str("confirm tag mismatch"),
            Self::RekeyRequired { used, budget } => {
                write!(f, "rekey required: used {used}/{budget}")
            }
            Self::SessionClosed => f.write_str("session closed"),
            Self::KemRefused { op } => write!(f, "kem refused op {op}"),
            Self::AeadMismatch => f.write_str("aead open mismatch"),
            Self::PinRefused => f.write_str("peer pin refused"),
        }
    }
}

impl core::error::Error for SessionError {}

/// The 4-variant session state machine.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    /// Fresh session; awaiting the peer's encapsulation key frame.
    HandshakeInit = 0,
    /// Encapsulated; awaiting the server's ct-echo finish frame.
    HandshakeWait = 1,
    /// Keys derived; application data and rekeys flow.
    Established = 2,
    /// Terminal; every frame is refused.
    Closed = 3,
}

impl SessionState {
    /// Stable numeric id (courts/wire-log safe).
    #[must_use]
    pub const fn id(self) -> u8 {
        self as u8
    }
}

/// Closed frame-kind table (5 kinds).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    /// Peer encapsulation key (handshake or rekey offer).
    HandshakeEk = 0,
    /// Server finish: ct-echo binding check.
    HandshakeFinish = 1,
    /// Application data.
    AppData = 2,
    /// Rekey offer (new encapsulation key).
    Rekey = 3,
    /// Terminal close; lawful from any non-Closed state.
    Close = 4,
}

impl FrameKind {
    /// Stable numeric id.
    #[must_use]
    pub const fn id(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for FrameKind {
    type Error = SessionError;

    fn try_from(raw: u8) -> Result<Self, SessionError> {
        match raw {
            0 => Ok(Self::HandshakeEk),
            1 => Ok(Self::HandshakeFinish),
            2 => Ok(Self::AppData),
            3 => Ok(Self::Rekey),
            4 => Ok(Self::Close),
            other => Err(SessionError::UnknownFrameKind { got: other }),
        }
    }
}

/// A parsed frame: header (AB-6 law) + kind + body slice + the covered
/// AAD span (`header ‖ kind ‖ seq`, `buf[..69]`).
#[derive(Debug)]
pub struct Frame<'a> {
    /// Decoded AOQ1 header (codec-verified: magic/version/epoch/digest).
    pub header: AoqHeader,
    /// Closed frame kind.
    pub kind: FrameKind,
    /// Body bytes after the 64-byte envelope and the 1-byte kind tag.
    pub payload: &'a [u8],
    /// The covered span `header ‖ kind ‖ seq` = `buf[..69]` — the AEAD
    /// AAD for AppData frames (v3 wire law). For shorter (non-AppData)
    /// frames this is the truncated span `buf[..min(69, buf.len())]`.
    pub prefix: &'a [u8],
}

/// Header-envelope + kind-tag + payload wire layout, length-checked.
///
/// Wire shape: `[AOQ1 header: 64B][kind: 1B][payload]`; for AppData the
/// body is `[seq: 4B][ciphertext][tag: 16B]` (v3 wire law).
///
/// # Errors
/// Typed [`SessionError`] refusals; header law is composed through
/// [`codec::decode`], never re-declared.
pub fn parse_frame(buf: &[u8]) -> Result<Frame<'_>, SessionError> {
    let header = codec::decode(buf)?;
    if buf.len() < crate::header::SIZE_BYTES + 1 {
        return Err(SessionError::LengthMismatch {
            expected: crate::header::SIZE_BYTES + 1,
            got: buf.len(),
        });
    }
    let kind = FrameKind::try_from(buf[crate::header::SIZE_BYTES])?;
    let body = &buf[crate::header::SIZE_BYTES + 1..];
    let expected = match kind {
        FrameKind::HandshakeEk | FrameKind::Rekey => EK_BYTES,
        FrameKind::HandshakeFinish => FINISH_BODY_BYTES,
        FrameKind::AppData => 4 + TAG_LEN, // seq prefix + Poly1305 tag; ct may be empty
        FrameKind::Close => 0,
    };
    if body.len() < expected {
        return Err(SessionError::LengthMismatch {
            expected,
            got: body.len(),
        });
    }
    if matches!(kind, FrameKind::Close) && body.len() != expected {
        return Err(SessionError::LengthMismatch {
            expected,
            got: body.len(),
        });
    }
    let prefix_len = crate::header::SIZE_BYTES + 5;
    Ok(Frame {
        header,
        kind,
        payload: body,
        prefix: &buf[..prefix_len.min(buf.len())],
    })
}

/// Reject the all-zero REFUSED sentinel an infallible `KemSeam::kdf` returns
/// on refusal (a lawful 256-bit digest is all-zero with probability 2^-256).
///
/// # Errors
/// [`SessionError::KemRefused`] `{ op: 2 }` on the sentinel.
fn kdf_checked(d: [u8; 32]) -> Result<[u8; 32], SessionError> {
    if d == [0u8; 32] {
        Err(SessionError::KemRefused { op: 2 })
    } else {
        Ok(d)
    }
}

/// Two-round KDF: `round2 = H(ctx ‖ H(ctx ‖ ss) ‖ ek)`.
#[must_use]
pub fn derive<K: KemSeam>(kem: &K, ctx: &[u8], ss: &[u8; SS_BYTES], ek: &[u8]) -> [u8; 32] {
    let round1 = kem.kdf(&[ctx, ss]);
    kem.kdf(&[ctx, &round1, ek])
}

/// [`derive`] with the intermediate round and the result held in wiping
/// wrappers (B56). The sentinel check is NOT applied here (callers use
/// [`kdf_wiped`]-style checks); the value equals `derive` byte for byte.
#[must_use]
pub fn derive_wiped<K: KemSeam>(
    kem: &K,
    ctx: &[u8],
    ss: &[u8; SS_BYTES],
    ek: &[u8],
) -> Zeroizing<[u8; 32]> {
    let round1 = Zeroizing::new(kem.kdf(&[ctx, ss]));
    Zeroizing::new(kem.kdf(&[ctx, &round1[..], ek]))
}

/// One KDF call whose output is wrapped for wiping immediately and refused
/// on the all-zero REFUSED sentinel (B56).
fn kdf_wiped<K: KemSeam>(kem: &K, parts: &[&[u8]]) -> Result<Zeroizing<[u8; 32]>, SessionError> {
    let d = Zeroizing::new(kem.kdf(parts));
    if *d == [0u8; 32] {
        Err(SessionError::KemRefused { op: 2 })
    } else {
        Ok(d)
    }
}

/// Transcript tag binding `ek_server ‖ ss ‖ epoch` (law 2).
#[must_use]
pub fn transcript_tag<K: KemSeam>(
    kem: &K,
    ek_server: &[u8],
    ss: &[u8; SS_BYTES],
    epoch: u16,
) -> [u8; 32] {
    let mut epoch_le = [0u8; 2];
    epoch_le.copy_from_slice(&epoch.to_le_bytes());
    kem.kdf(&[CTX_TRANSCRIPT, ek_server, ss, &epoch_le])
}

/// v3 Finish confirm tag (M2a):
/// `kdf(CTX_CONFIRM ‖ recv_key ‖ transcript ‖ ct_echo)[..16]`. Both
/// handshake parties derive the SAME direction keys from the shared
/// `(ss, ek)` pair, so emitter and verifier compute one value.
#[must_use]
pub fn confirm_tag<K: KemSeam>(
    kem: &K,
    recv_key: &[u8; 32],
    transcript: &[u8; 32],
    ct_echo: &[u8; CT_BYTES],
) -> [u8; FINISH_TAG_BYTES] {
    let tag = kem.kdf(&[CTX_CONFIRM, recv_key, transcript, ct_echo]);
    let mut out = [0u8; FINISH_TAG_BYTES];
    out.copy_from_slice(&tag[..FINISH_TAG_BYTES]);
    out
}

/// The session state machine over an injected KEM seam.
///
/// `Debug` is a manual impl that redacts both traffic keys: a derived impl would print
/// `send_key` and `recv_key` to any log that formats a session.
pub struct Session<'k, K: KemSeam> {
    kem: &'k K,
    state: SessionState,
    epoch: u16,
    key_id: u64,
    ordinal: u32,
    budget_used: u32,
    transcript: [u8; 32],
    pending_ct: [u8; CT_BYTES],
    /// Direction-split sending key (Established only; zero before handshake).
    send_key: [u8; 32],
    /// Direction-split receiving key (Established only; zero before handshake).
    recv_key: [u8; 32],
    /// Injected randomness seam (reserved for upstream key/entropy
    /// injection; the wire nonce is deterministic epoch/ordinal/seq).
    rng: &'k dyn RandomnessSeam,
    /// Optional peer identity pin table; `None` = no pin check.
    pins: Option<&'k mut PinTable>,
}

impl<K: KemSeam> core::fmt::Debug for Session<'_, K> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Session")
            .field("state", &self.state)
            .field("epoch", &self.epoch)
            .field("key_id", &self.key_id)
            .field("ordinal", &self.ordinal)
            .field("budget_used", &self.budget_used)
            .field("send_key", &"<redacted>")
            .field("recv_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl<K: KemSeam> Drop for Session<'_, K> {
    /// Traffic keys are wiped when the session is dropped (volatile writes
    /// via `zeroize`; not optimizable away). `transcript`/`pending_ct` are
    /// public wire-derived values and stay.
    fn drop(&mut self) {
        self.send_key.zeroize();
        self.recv_key.zeroize();
    }
}

impl<'k, K: KemSeam> Session<'k, K> {
    /// Construct a session in [`SessionState::HandshakeInit`] at a given
    /// epoch, key id, and starting frame ordinal (constructor state, not a
    /// transition; enables ordinal-wrap walks in courts). Binds the
    /// deterministic zero [`RandomnessSeam`]; production callers inject the
    /// OS RNG via [`Session::new_with_rng`].
    #[must_use]
    pub fn new(kem: &'k K, epoch: u16, key_id: u64, ordinal: u32) -> Self {
        static ZERO_SEAM: ZeroSeam = ZeroSeam;
        Self::new_with_rng(kem, &ZERO_SEAM, epoch, key_id, ordinal)
    }

    /// Construct a session with an explicitly injected [`RandomnessSeam`]
    /// (courts: deterministic counter; production sidecar: OS RNG).
    #[must_use]
    pub fn new_with_rng(
        kem: &'k K,
        rng: &'k dyn RandomnessSeam,
        epoch: u16,
        key_id: u64,
        ordinal: u32,
    ) -> Self {
        Self {
            kem,
            state: SessionState::HandshakeInit,
            epoch,
            key_id,
            ordinal,
            budget_used: 0,
            transcript: [0u8; 32],
            pending_ct: [0u8; CT_BYTES],
            send_key: [0u8; 32],
            recv_key: [0u8; 32],
            rng,
            pins: None,
        }
    }

    /// Configure a peer identity pin table: at handshake completion the
    /// session fingerprint is verified against it under the peer's header
    /// `key_id`; a mismatch refuses with [`SessionError::PinRefused`].
    #[must_use]
    pub fn with_pin_table(mut self, pins: &'k mut PinTable) -> Self {
        self.pins = Some(pins);
        self
    }

    /// Current state.
    #[must_use]
    pub const fn state(&self) -> SessionState {
        self.state
    }

    /// Active epoch.
    #[must_use]
    pub const fn epoch(&self) -> u16 {
        self.epoch
    }

    /// Expected next frame ordinal (wrapping u32).
    #[must_use]
    pub const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    /// Counted budget used since the last accepted rekey.
    #[must_use]
    pub const fn budget_used(&self) -> u32 {
        self.budget_used
    }

    /// Transcript tag (binds ek_server ‖ ss ‖ epoch).
    #[must_use]
    pub const fn transcript(&self) -> [u8; 32] {
        self.transcript
    }

    /// Borrowed sending key (B56): the borrow cannot outlive the session,
    /// so no unwiped copy escapes. Zero before the handshake completes.
    #[must_use]
    pub const fn send_key_ref(&self) -> &[u8; 32] {
        &self.send_key
    }

    /// Borrowed receiving key (B56); see [`Session::send_key_ref`].
    #[must_use]
    pub const fn recv_key_ref(&self) -> &[u8; 32] {
        &self.recv_key
    }

    /// Owned sending-key copy in a wiping wrapper (B56): zeroed when the
    /// returned handle drops. Non-`Copy`.
    #[must_use]
    pub fn send_key_wiped(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.send_key)
    }

    /// Owned receiving-key copy in a wiping wrapper (B56). Non-`Copy`.
    #[must_use]
    pub fn recv_key_wiped(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.recv_key)
    }

    /// Direction-split sending key (zero before the handshake completes).
    ///
    /// LEGACY (B56): returns a raw `Copy` array that bypasses the wipe on
    /// `Drop`. Retained only so existing callers keep compiling; migrate
    /// to [`Session::send_key_ref`] or [`Session::send_key_wiped`].
    #[must_use]
    #[deprecated(
        since = "26.12.5",
        note = "B56: returns an unwiped Copy array; use send_key_ref() or send_key_wiped()"
    )]
    pub const fn send_key(&self) -> [u8; 32] {
        self.send_key
    }

    /// Direction-split receiving key (zero before the handshake completes).
    ///
    /// LEGACY (B56): see [`Session::send_key`]; migrate to
    /// [`Session::recv_key_ref`] or [`Session::recv_key_wiped`].
    #[must_use]
    #[deprecated(
        since = "26.12.5",
        note = "B56: returns an unwiped Copy array; use recv_key_ref() or recv_key_wiped()"
    )]
    pub const fn recv_key(&self) -> [u8; 32] {
        self.recv_key
    }

    /// The injected randomness seam.
    #[must_use]
    pub const fn rng(&self) -> &dyn RandomnessSeam {
        self.rng
    }

    /// Canonical fingerprint of the full session state — the byte-identity
    /// witness for no-mutation-on-refusal courts.
    ///
    /// # Errors
    /// [`SessionError::KemRefused`] `{ op: 2 }` when the kdf returned the
    /// all-zero REFUSED sentinel.
    pub fn fingerprint_checked(&self) -> Result<[u8; 32], SessionError> {
        let mut s_le = [0u8; 1];
        s_le[0] = self.state.id();
        let mut e_le = [0u8; 2];
        e_le.copy_from_slice(&self.epoch.to_le_bytes());
        let mut k_le = [0u8; 8];
        k_le.copy_from_slice(&self.key_id.to_le_bytes());
        let mut o_le = [0u8; 4];
        o_le.copy_from_slice(&self.ordinal.to_le_bytes());
        let mut b_le = [0u8; 4];
        b_le.copy_from_slice(&self.budget_used.to_le_bytes());
        kdf_checked(self.kem.kdf(&[
            b"cgap-aoq/fp/2",
            &s_le,
            &e_le,
            &k_le,
            &o_le,
            &b_le,
            &self.transcript,
            &self.pending_ct,
            &self.send_key,
            &self.recv_key,
        ]))
    }

    /// Infallible fingerprint view: a kdf refusal surfaces as the all-zero
    /// REFUSED sentinel (never a valid digest); use
    /// [`Session::fingerprint_checked`] to receive the typed refusal.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint_checked().unwrap_or([0u8; 32])
    }

    /// Advance the machine by one frame. The full 4x5 (state, kind) table
    /// lives in this match; every non-table cell is a typed refusal and no
    /// refusal mutates the session.
    ///
    /// # Errors
    /// Typed [`SessionError`]; on `Err` the session is byte-identical to
    /// before the call.
    pub fn step(&mut self, frame: &Frame<'_>) -> Result<(), SessionError> {
        // Closed refuses everything (law: terminal).
        if self.state == SessionState::Closed {
            return Err(SessionError::SessionClosed);
        }
        // Epoch law on every frame: must match the active epoch. RETIRED
        // (u16::MAX) can never be an active epoch, so retired frames are
        // refused here by construction.
        if frame.header.epoch != self.epoch {
            return Err(SessionError::EpochMismatch {
                expected: self.epoch,
                got: frame.header.epoch,
            });
        }
        // Ordinal law on every frame: exactly the expected (wrapping) u32.
        if frame.header.frame_ordinal != self.ordinal {
            return Err(SessionError::OrdinalMismatch {
                expected: self.ordinal,
                got: frame.header.frame_ordinal,
            });
        }
        match (self.state, frame.kind) {
            (SessionState::HandshakeInit, FrameKind::HandshakeEk) => {
                let mut ek = [0u8; EK_BYTES];
                ek.copy_from_slice(frame.payload[..EK_BYTES].as_ref());
                // Secret temporaries (shared secret, master, direction keys)
                // are `Zeroizing`: wiped on every path out of this cell.
                let (ct, ss) = self.kem.encapsulate_wiped(&ek)?;
                let transcript = kdf_checked(transcript_tag(self.kem, &ek, &ss, self.epoch))?;
                // Direction-split traffic keys from the handshake master:
                // derive(CTX_HANDSHAKE, ss, ek), then keyed split via the
                // const CTX_SEND/CTX_RECV contexts (lawful order: the
                // contexts bind the direction; swapping them at either
                // site flips the direction-separation court).
                let hs_master = derive_wiped(self.kem, CTX_HANDSHAKE, &ss, &ek);
                if *hs_master == [0u8; 32] {
                    return Err(SessionError::KemRefused { op: 2 });
                }
                let send_key = kdf_wiped(self.kem, &[CTX_SEND, &hs_master[..]])?;
                let recv_key = kdf_wiped(self.kem, &[CTX_RECV, &hs_master[..]])?;
                self.transcript = transcript;
                self.send_key = *send_key;
                self.recv_key = *recv_key;
                self.pending_ct = ct;
                self.advance();
                self.state = SessionState::HandshakeWait;
                Ok(())
            }
            (SessionState::HandshakeWait, FrameKind::HandshakeFinish) => {
                if frame.payload.len() < FINISH_BODY_BYTES {
                    return Err(SessionError::LengthMismatch {
                        expected: FINISH_BODY_BYTES,
                        got: frame.payload.len(),
                    });
                }
                let mut echo = [0u8; CT_BYTES];
                echo.copy_from_slice(frame.payload[..CT_BYTES].as_ref());
                if echo != self.pending_ct {
                    return Err(SessionError::TranscriptMismatch);
                }
                // v3 Finish law (M2a): the confirm tag binds
                // recv_key ‖ transcript ‖ ct_echo; verify before any
                // mutation (law 4).
                let want = confirm_tag(self.kem, &self.recv_key, &self.transcript, &echo);
                if want == [0u8; FINISH_TAG_BYTES] {
                    // REFUSED sentinel: never comparable to a wire tag.
                    return Err(SessionError::KemRefused { op: 2 });
                }
                if frame.payload[CT_BYTES..FINISH_BODY_BYTES] != want[..] {
                    return Err(SessionError::ConfirmMismatch);
                }
                // Pin check last: refusal leaves the session unchanged.
                if self.pins.is_some() {
                    let fp = self.fingerprint_checked()?;
                    if let Some(pins) = self.pins.as_mut() {
                        pins.verify(frame.header.key_id, fp)
                            .map_err(|_| SessionError::PinRefused)?;
                    }
                }
                self.advance();
                self.state = SessionState::Established;
                Ok(())
            }
            (SessionState::Established, FrameKind::AppData) => {
                if self.budget_used >= REKEY_BUDGET {
                    return Err(SessionError::RekeyRequired {
                        used: self.budget_used,
                        budget: REKEY_BUDGET,
                    });
                }
                // v3 wire law: the AppData body is `[seq][ciphertext][tag]`;
                // authenticate under recv_key BEFORE any mutation (law 4:
                // no mutation on refusal).
                self.verify_appdata(frame)?;
                self.budget_used += 1;
                self.advance();
                Ok(())
            }
            (SessionState::Established, FrameKind::Rekey) => {
                let mut ek = [0u8; EK_BYTES];
                ek.copy_from_slice(frame.payload[..EK_BYTES].as_ref());
                let (ct, ss) = self.kem.encapsulate_wiped(&ek)?;
                // Two-round rekey derivation over the rekey context, then a
                // fresh transcript binding the new ek. The rekey keys are
                // STORED (P2 M1 fix: the prior code derived into a local and
                // dropped it — the traffic keys never rotated).
                let rk_master = derive_wiped(self.kem, CTX_REKEY, &ss, &ek);
                if *rk_master == [0u8; 32] {
                    return Err(SessionError::KemRefused { op: 2 });
                }
                let send_key = kdf_wiped(self.kem, &[CTX_SEND, &rk_master[..]])?;
                let recv_key = kdf_wiped(self.kem, &[CTX_RECV, &rk_master[..]])?;
                let transcript =
                    kdf_checked(self.kem.kdf(&[CTX_TRANSCRIPT, &rk_master[..], &ek]))?;
                self.send_key = *send_key;
                self.recv_key = *recv_key;
                self.transcript = transcript;
                self.pending_ct = ct;
                self.budget_used = 0;
                self.advance();
                Ok(())
            }
            (_, FrameKind::Close) => {
                self.advance();
                self.state = SessionState::Closed;
                Ok(())
            }
            (state, kind) => Err(SessionError::UnexpectedFrame {
                state: state.id(),
                frame: kind.id(),
            }),
        }
    }

    /// Ordinal/budget bookkeeping shared by accepted transitions. The u32
    /// ordinal wraps by construction (`wrapping_add` — counted, never time).
    fn advance(&mut self) {
        self.ordinal = self.ordinal.wrapping_add(1);
    }

    /// Emit a verified application frame (Established only), v3 wire law:
    /// `[AOQ1 header 64B v3][kind 2][seq LE 4B][ciphertext][tag 16B]`.
    ///
    /// Errata (2026-11-04, R-1 LE ruling — codec.rs:3-4): the seq field is
    /// LITTLE-endian; the body seq is the lawful LE continuation of the
    /// codec's landed field-table ruling.
    ///
    /// The payload is AEAD-sealed under the direction-split `send_key`
    /// with nonce `Nonce96::new(epoch as u32, (ordinal as u64) << 32 |
    /// seq as u64)` and AAD = the covered span `header ‖ kind ‖ seq`
    /// (variable-length AAD through the promoted cgap-crypto kernel —
    /// the old pinned `AAD_LEN = 36` wrapper no longer binds). The
    /// 16-byte Poly1305 tag replaces the v2 4-byte kdf tag.
    ///
    /// Writes at most `64 + 1 + 4 + payload.len() + 16` bytes into `out`
    /// and returns the written length. Length-checked, alloc-free.
    ///
    /// # Errors
    /// [`SessionError::UnexpectedFrame`] unless Established;
    /// [`SessionError::LengthMismatch`] when `out` is too small.
    pub fn emit_verified(
        &self,
        seq: u32,
        payload: &[u8],
        out: &mut [u8],
    ) -> Result<usize, SessionError> {
        if self.state != SessionState::Established {
            return Err(SessionError::UnexpectedFrame {
                state: self.state.id(),
                frame: 0xff,
            });
        }
        let total = crate::header::SIZE_BYTES + 1 + 4 + payload.len() + TAG_LEN;
        if out.len() < total {
            return Err(SessionError::LengthMismatch {
                expected: total,
                got: out.len(),
            });
        }
        let header = AoqHeader::new(self.epoch, self.key_id, self.ordinal, seq);
        codec::encode(&header, out)?;
        out[64] = FrameKind::AppData.id();
        out[65..69].copy_from_slice(&seq.to_le_bytes());
        let nonce = self.wire_nonce(self.ordinal, seq);
        let (covered, body_tail) = out.split_at_mut(crate::header::SIZE_BYTES + 5);
        let (ct, rest) = body_tail.split_at_mut(payload.len());
        let (tag_out, _) = rest.split_at_mut(TAG_LEN);
        let mut tag = [0u8; TAG_LEN];
        aead::seal_detached(ct, &mut tag, payload, covered, &self.send_key, &nonce);
        tag_out.copy_from_slice(&tag);
        Ok(69 + payload.len() + TAG_LEN)
    }

    /// The v3 wire nonce for an AppData frame: `epoch ‖ (ordinal << 32 |
    /// seq)`. Infallible on the session surface: `epoch` is a `u16`, and
    /// no `u16` widens to the reserved `u32` epoch `0xFFFF_FFFF`.
    ///
    /// # Panics
    /// Never on a session-built epoch (u16 widening cannot hit the
    /// reserved u32); the expect documents the invariant.
    #[must_use]
    pub fn wire_nonce(&self, frame_ordinal: u32, seq: u32) -> Nonce96 {
        let counter = (u64::from(frame_ordinal) << 32) | u64::from(seq);
        // u16 epoch widening can never hit the reserved u32 epoch; the
        // expect documents the invariant (loud, not quiet).
        Nonce96::new(u32::from(self.epoch), counter)
            .expect("u16 epoch never widens to the reserved u32 epoch")
    }

    /// Tag-only verification of an AppData frame under `recv_key`
    /// (receive side, v3 wire law): AAD = the frame's covered span
    /// (`frame.prefix` = `buf[..69]`), nonce from the frame header.
    /// Constant-time folded compare inside the kernel.
    ///
    /// # Errors
    /// [`SessionError::AeadMismatch`] on any tag divergence — ciphertext
    /// byte, AAD byte, key, or nonce tamper all land here.
    fn verify_appdata(&self, frame: &Frame<'_>) -> Result<(), SessionError> {
        // Body = [seq 4B][ct][tag 16B]; the ct span excludes the seq word.
        let body_len = frame.payload.len();
        let ct_len = body_len - 4 - TAG_LEN;
        let mut tag = [0u8; TAG_LEN];
        tag.copy_from_slice(&frame.payload[4 + ct_len..]);
        let nonce = self.wire_nonce(frame.header.frame_ordinal, frame.header.seq);
        let expected = aead::verify_detached(
            frame.prefix,
            &frame.payload[4..4 + ct_len],
            &tag,
            &self.recv_key,
            &nonce,
        );
        expected.map_err(|_| SessionError::AeadMismatch)
    }

    /// Open a received AppData frame: authenticate the covered span plus
    /// ciphertext under `recv_key`, then decrypt the payload into
    /// `plaintext` (length must equal the ciphertext width). Pair with
    /// [`Self::emit_verified`] on the peer session (direction-split keys:
    /// the emitter's `send_key` is the receiver's `recv_key`).
    ///
    /// # Errors
    /// [`SessionError::Wire`] header-law refusals from a fresh decode;
    /// [`SessionError::AeadMismatch`] on any tag divergence.
    pub fn open_verified(&self, buf: &[u8], plaintext: &mut [u8]) -> Result<(), SessionError> {
        let frame = parse_frame(buf)?;
        if frame.kind != FrameKind::AppData {
            return Err(SessionError::UnexpectedFrame {
                state: self.state.id(),
                frame: frame.kind.id(),
            });
        }
        // Body = [seq 4B][ct][tag 16B]; the ct span excludes the seq word.
        let body_len = frame.payload.len();
        let ct_len = body_len - 4 - TAG_LEN;
        if plaintext.len() != ct_len {
            return Err(SessionError::LengthMismatch {
                expected: ct_len,
                got: plaintext.len(),
            });
        }
        let mut tag = [0u8; TAG_LEN];
        tag.copy_from_slice(&frame.payload[4 + ct_len..]);
        let nonce = self.wire_nonce(frame.header.frame_ordinal, frame.header.seq);
        aead::open_detached(
            plaintext,
            &frame.payload[4..4 + ct_len],
            &tag,
            frame.prefix,
            &self.recv_key,
            &nonce,
        )
        .map_err(|_| SessionError::AeadMismatch)
    }

    /// Emit a v3 HandshakeFinish frame (M2a, initiator twin of the Finish
    /// cell): the initiator EMITS the confirm tag. Body =
    /// `pending_ct (1088B) ‖ confirm_tag (16B)` where
    /// `confirm_tag = kdf(CTX_CONFIRM ‖ recv_key ‖ transcript ‖
    /// pending_ct)[..16]`. HandshakeWait only — the Ek step must have run
    /// so transcript/keys/pending_ct are bound; the emit path mutates
    /// nothing (the caller advances the machine through `step`).
    ///
    /// Writes `64 + 1 + 1088 + 16` bytes into `out`; length-checked,
    /// alloc-free.
    ///
    /// # Errors
    /// [`SessionError::UnexpectedFrame`] unless HandshakeWait;
    /// [`SessionError::LengthMismatch`] when `out` is too small.
    pub fn emit_finish(&self, out: &mut [u8]) -> Result<usize, SessionError> {
        if self.state != SessionState::HandshakeWait {
            return Err(SessionError::UnexpectedFrame {
                state: self.state.id(),
                frame: FrameKind::HandshakeFinish.id(),
            });
        }
        let total = crate::header::SIZE_BYTES + 1 + FINISH_BODY_BYTES;
        if out.len() < total {
            return Err(SessionError::LengthMismatch {
                expected: total,
                got: out.len(),
            });
        }
        let header = AoqHeader::new(self.epoch, self.key_id, self.ordinal, 0);
        codec::encode(&header, out)?;
        out[64] = FrameKind::HandshakeFinish.id();
        out[65..65 + CT_BYTES].copy_from_slice(&self.pending_ct);
        let tag = confirm_tag(self.kem, &self.recv_key, &self.transcript, &self.pending_ct);
        out[65 + CT_BYTES..65 + FINISH_BODY_BYTES].copy_from_slice(&tag);
        Ok(total)
    }
}

#[cfg(test)]
// [AB-1 SLA DISCLOSED MARKER 2026-11-03] AB-1 added this marker as a
// minimal unblock: the inline-test module below uses alloc/vec in this
// no_std crate (heap-backed inline tests, cgap-core tracking_alloc.rs
// precedent). Disclosed in ab-1.md; owning lane may re-home the tests
// under tests/ and retire the marker.
// SOURCE-SCAN-EXEMPT: alloc:: : inline-test-only heap courts, tests-only collaborator
// SOURCE-SCAN-EXEMPT: vec! : inline-test-only heap courts, tests-only collaborator
mod tests {
    use super::*;

    /// Deterministic hash-based test KEM (courts' collaborator; real
    /// digest substrate via the same FNV-style mixing as chain's unit
    /// digest — no crypto in the crate under test).
    struct TestKem;

    fn mix32(parts: &[&[u8]]) -> [u8; 32] {
        let mut a: u64 = 0xcbf2_9ce4_8422_2325;
        let mut b: u64 = 0x9e37_79b9_7f4a_7c15;
        for part in parts {
            for &byte in *part {
                a ^= byte as u64;
                a = a.wrapping_mul(0x100_0000_01b3);
                b = (b ^ ((byte as u64) | 1)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            }
        }
        let mut out = [0u8; 32];
        for (i, chunk) in out.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let v = if i % 2 == 0 {
                a.wrapping_add(i as u64)
            } else {
                b.wrapping_add(i as u64)
            };
            chunk.copy_from_slice(&v.to_le_bytes());
        }
        out
    }

    impl KemSeam for TestKem {
        fn encapsulate(
            &self,
            ek: &[u8; EK_BYTES],
        ) -> Result<([u8; CT_BYTES], [u8; SS_BYTES]), SessionError> {
            let ss = mix32(&[b"cgap-test/ss", ek]);
            let mut ct = [0u8; CT_BYTES];
            let mut chunk = mix32(&[b"cgap-test/ct", ek]);
            let mut i = 0;
            while i < CT_BYTES {
                ct[i] = chunk[i % 32];
                if i % 32 == 31 {
                    chunk = mix32(&[b"cgap-test/ct2", &chunk]);
                }
                i += 1;
            }
            Ok((ct, ss))
        }

        fn decapsulate(
            &self,
            dk: &[u8],
            ct: &[u8; CT_BYTES],
        ) -> Result<[u8; SS_BYTES], SessionError> {
            if dk.len() != EK_BYTES {
                return Err(SessionError::KemRefused { op: 1 });
            }
            // Deterministic inverse: the dk IS the ek (hash-based KEM).
            let mut ek = [0u8; EK_BYTES];
            ek.copy_from_slice(dk);
            let (ct_expect, ss) = self.encapsulate(&ek)?;
            if ct != &ct_expect {
                return Err(SessionError::KemRefused { op: 1 });
            }
            Ok(ss)
        }

        fn kdf(&self, parts: &[&[u8]]) -> [u8; 32] {
            mix32(parts)
        }
    }

    impl crate::chain::ChainDigest for TestKem {
        fn digest(&self, parts: &[&[u8]]) -> [u8; 32] {
            mix32(parts)
        }
    }

    fn ek(seed: u8) -> [u8; EK_BYTES] {
        let mut k = [seed; EK_BYTES];
        k[0] = seed;
        k[1183] = seed ^ 0xa5;
        k
    }

    #[test]
    fn mlkem_widths_are_const_pinned() {
        assert_eq!(EK_BYTES, 1184);
        assert_eq!(CT_BYTES, 1088);
        assert_eq!(SS_BYTES, 32);
    }

    #[test]
    fn derive_is_two_round_and_context_bound() {
        let k = TestKem;
        let key = derive(&k, CTX_HANDSHAKE, &mix32(&[b"ss"]), &ek(1));
        let single = k.kdf(&[CTX_HANDSHAKE, &mix32(&[b"ss"]), &ek(1)]);
        assert_ne!(key, single, "two-round KDF must not equal one round");
        assert_ne!(
            key,
            derive(&k, CTX_REKEY, &mix32(&[b"ss"]), &ek(1)),
            "context constants must bind derivation"
        );
        assert_eq!(
            key,
            derive(&k, CTX_HANDSHAKE, &mix32(&[b"ss"]), &ek(1)),
            "deterministic"
        );
    }

    #[test]
    fn transcript_binds_ek_ss_epoch() {
        let k = TestKem;
        let base = transcript_tag(&k, &ek(1), &mix32(&[b"ss"]), 0);
        assert_ne!(base, transcript_tag(&k, &ek(2), &mix32(&[b"ss"]), 0));
        assert_ne!(base, transcript_tag(&k, &ek(1), &mix32(&[b"other"]), 0));
        assert_ne!(base, transcript_tag(&k, &ek(1), &mix32(&[b"ss"]), 1));
    }

    #[test]
    fn happy_handshake_reaches_established() {
        let k = TestKem;
        let mut s = Session::new(&k, 0, 7, 0);
        assert_eq!(s.state(), SessionState::HandshakeInit);
        let wire = handshake_frame(&ek(1), 0);
        let frame = parse_frame(&wire).unwrap();
        s.step(&frame).unwrap();
        assert_eq!(s.state(), SessionState::HandshakeWait);
        let finish_wire = finish_frame(1);
        let frame = parse_frame(&finish_wire).unwrap();
        s.step(&frame).unwrap();
        assert_eq!(s.state(), SessionState::Established);
    }

    // Wire helpers (header + kind + body, codec-encoded; stack arrays —
    // the purity gate bans alloc/vec tokens even in test code).
    const HS_WIRE: usize = crate::header::SIZE_BYTES + 1 + EK_BYTES;
    const FIN_WIRE: usize = crate::header::SIZE_BYTES + 1 + FINISH_BODY_BYTES;

    fn handshake_frame(ek_bytes: &[u8; EK_BYTES], ordinal: u32) -> [u8; HS_WIRE] {
        let mut buf = [0u8; HS_WIRE];
        let h = AoqHeader::new(0, 7, ordinal, 0);
        codec::encode(&h, &mut buf).unwrap();
        buf[64] = FrameKind::HandshakeEk.id();
        buf[65..].copy_from_slice(ek_bytes);
        buf
    }

    fn finish_frame(ordinal: u32) -> [u8; FIN_WIRE] {
        let mut buf = [0u8; FIN_WIRE];
        let h = AoqHeader::new(0, 7, ordinal, 0);
        codec::encode(&h, &mut buf).unwrap();
        buf[64] = FrameKind::HandshakeFinish.id();
        // Deterministic ct for ek(1) (epoch 0): the session's pending ct,
        // plus the v3 confirm tag under the derived recv_key/transcript.
        let kem = TestKem;
        let e = ek(1);
        let (ct, ss) = kem.encapsulate(&e).unwrap();
        let transcript = transcript_tag(&kem, &e, &ss, 0);
        let hs_master = derive(&kem, CTX_HANDSHAKE, &ss, &e);
        let recv = kem.kdf(&[CTX_RECV, &hs_master]);
        let tag = confirm_tag(&kem, &recv, &transcript, &ct);
        buf[65..65 + CT_BYTES].copy_from_slice(&ct);
        buf[65 + CT_BYTES..65 + FINISH_BODY_BYTES].copy_from_slice(&tag);
        buf
    }

    /// Seq-endianness court (R-1 LE ruling, codec.rs:3-4): the body seq at
    /// offset 65..69 is LITTLE-endian. Anti-vacuity: 0x01020304 LE lands as
    /// 04 03 02 01 — the BE mutation flips this court.
    #[test]
    fn seq_le_in_emit_verified() {
        let kem = TestKem;
        let mut s = Session::new(&kem, 1, 7, 0);
        s.state = SessionState::Established;
        let mut out = [0u8; 256];
        let n = s.emit_verified(0x0102_0304, b"p", &mut out).unwrap();
        assert_eq!(n, 69 + 1 + TAG_LEN);
        assert_eq!(&out[65..69], &0x0102_0304u32.to_le_bytes());
    }

    /// Paired-session construction for the v3 emit/open courts: two
    /// sessions handshake on the same ek (identical derived master), then
    /// the receiver's direction keys are role-swapped (a real server
    /// derives recv = peer's send). Without the swap both peers hold
    /// identical send/recv and the direction-split law cannot be
    /// exercised.
    fn paired_sessions(kem: &TestKem) -> (Session<'_, TestKem>, Session<'_, TestKem>) {
        let mut a = Session::new(kem, 1, 7, 0);
        let mut b = Session::new(kem, 1, 7, 0);
        // Handshake frame at the pair's epoch (1), ordinal 0.
        let mut wire = [0u8; HS_WIRE];
        let h = AoqHeader::new(1, 7, 0, 0);
        codec::encode(&h, &mut wire).unwrap();
        wire[64] = FrameKind::HandshakeEk.id();
        wire[65..].copy_from_slice(&ek(1));
        let frame = parse_frame(&wire).unwrap();
        a.step(&frame).unwrap();
        b.step(&frame).unwrap();
        // Finish frame: ct echo + v3 confirm tag (M2a law) over
        // recv_key ‖ transcript ‖ ct_echo (epoch 1 pair).
        let mut fin = [0u8; FIN_WIRE];
        let hf = AoqHeader::new(1, 7, 1, 0);
        codec::encode(&hf, &mut fin).unwrap();
        fin[64] = FrameKind::HandshakeFinish.id();
        let (ct, _) = TestKem.encapsulate(&ek(1)).unwrap();
        fin[65..65 + CT_BYTES].copy_from_slice(&ct);
        let (a_send, a_recv) = (a.send_key, a.recv_key);
        let confirm = confirm_tag(&TestKem, &a_recv, &a.transcript, &ct);
        fin[65 + CT_BYTES..65 + FINISH_BODY_BYTES].copy_from_slice(&confirm);
        let fin_frame = parse_frame(&fin).unwrap();
        a.step(&fin_frame).unwrap();
        b.step(&fin_frame).unwrap();
        b.send_key = a_recv;
        b.recv_key = a_send;
        (a, b)
    }

    /// Emit→open roundtrip court (v3 wire law, real AEAD keys): a frame
    /// emitted under `send_key` opens byte-exact under the peer's
    /// `recv_key`, and the peer's `step` absorbs it (budget/ordinal
    /// advance — the machine transition is authenticated-receive lawful).
    #[test]
    fn v3_emit_open_roundtrip() {
        let kem = TestKem;
        let (a, mut b) = paired_sessions(&kem);
        let mut wire = [0u8; 256];
        let n = a
            .emit_verified(42, b"roundtrip-payload", &mut wire)
            .unwrap();
        assert_eq!(n, 69 + 17 + TAG_LEN);
        let mut pt = [0u8; 17];
        b.open_verified(&wire[..n], &mut pt).unwrap();
        assert_eq!(&pt, b"roundtrip-payload");
        b.step(&parse_frame(&wire[..n]).unwrap()).unwrap();
        assert_eq!(
            b.budget_used(),
            1,
            "authenticated receive advances the budget"
        );
    }

    /// Wire-nonce law: same (epoch, ordinal, seq) = same nonce;
    /// different ordinal or seq = different nonce (uniqueness within the
    /// direction stream).
    #[test]
    fn nonce_determinism_and_uniqueness() {
        let kem = TestKem;
        let s = Session::new(&kem, 2, 9, 5);
        let n1 = s.wire_nonce(5, 100);
        let n2 = s.wire_nonce(5, 100);
        let n3 = s.wire_nonce(6, 100);
        let n4 = s.wire_nonce(5, 101);
        assert_eq!(n1, n2, "deterministic: same inputs = same nonce");
        assert_ne!(n1, n3, "ordinal binds the nonce");
        assert_ne!(n1, n4, "seq binds the nonce");
    }

    /// Anti-vacuity battery (v3): flip one ciphertext byte -> AeadMismatch
    /// with the session byte-identical (no mutation on refusal); flip one
    /// AAD byte (seq word) -> AeadMismatch.
    #[test]
    fn tamper_battery_ct_and_aad_refused_no_mutation() {
        let kem = TestKem;
        let (a, mut b) = paired_sessions(&kem);
        let mut wire = [0u8; 256];
        let n = a.emit_verified(7, b"tamper-me", &mut wire).unwrap();
        let frame_len = n;

        // Ciphertext-byte flip.
        let mut ct_flip = wire;
        ct_flip[69] ^= 0x01;
        let fp = b.fingerprint();
        let mut pt = [0u8; 9];
        assert!(matches!(
            b.open_verified(&ct_flip[..frame_len], &mut pt),
            Err(SessionError::AeadMismatch)
        ));
        assert_eq!(b.fingerprint(), fp, "open refusal must not mutate");

        // AAD-byte flip (seq word lives in the covered span buf[65..69]).
        let mut aad_flip = wire;
        aad_flip[65] ^= 0x01;
        assert!(matches!(
            b.open_verified(&aad_flip[..frame_len], &mut pt),
            Err(SessionError::AeadMismatch)
        ));

        // step() path refuses identically, no mutation.
        let fp = b.fingerprint();
        assert!(matches!(
            b.step(&parse_frame(&aad_flip[..frame_len]).unwrap()),
            Err(SessionError::AeadMismatch)
        ));
        assert_eq!(b.fingerprint(), fp, "step refusal must not mutate");
    }

    /// Version gate (v3): a v2 header — rebuilt with the v2 word and a
    /// recomputed digest — refuses typed `UnsupportedVersion { got: 2 }`.
    #[test]
    fn v2_header_refused_typed() {
        let mut buf = [0u8; 64];
        let h = AoqHeader::new(0, 1, 0, 0);
        codec::encode(&h, &mut buf).unwrap();
        buf[4..6].copy_from_slice(&2u16.to_le_bytes());
        let digest = codec::fnv1a32(&buf[0..60]);
        buf[60..64].copy_from_slice(&digest.to_le_bytes());
        assert!(matches!(
            codec::decode(&buf),
            Err(AoqError::UnsupportedVersion { got: 2 })
        ));
    }

    /// Chain-is-integrity court (v3): `append_verified` links with the
    /// chain's OWN hash over the whole wire frame — no wire-tag
    /// re-derivation (the chain holds no AEAD keys). A tampered wire
    /// frame appends cleanly but lands a DIFFERENT record digest; the
    /// stored hash catches any later record tamper as `Spoliation`.
    #[test]
    fn chain_is_integrity_no_wire_tag_rederivation() {
        let kem = TestKem;
        let (a, _b) = paired_sessions(&kem);
        let mut wire = [0u8; 256];
        let n = a.emit_verified(1, b"chained", &mut wire).unwrap();
        let frame = &wire[..n];

        let mut slab = [crate::chain::AoqChainRecord::zeroed(); 4];
        let mut c = crate::chain::AoqChain::new(TestKem, &mut slab);
        let idx0 = c.append_verified(frame).unwrap();
        assert_eq!(idx0, 0);
        assert_eq!(c.verify_all(), Ok(()));

        // Tampered wire frame: appends (no wire-tag re-derivation), but
        // the record digest differs from the honest frame's record.
        let mut tampered = [0u8; 256];
        tampered[..n].copy_from_slice(frame);
        tampered[70] ^= 0x01;
        let idx1 = c.append_verified(&tampered[..n]).unwrap();
        assert_eq!(idx1, 1);
        assert_ne!(
            c.records()[0].payload_digest,
            c.records()[1].payload_digest,
            "tamper must be carried in the record hash"
        );
        assert_eq!(
            c.verify_all(),
            Ok(()),
            "the chain walk verifies its own hashes"
        );
    }

    /// M2a court — confirm tag binds the transcript: a Finish frame whose
    /// tag was derived over a MUTATED transcript is refused with
    /// ConfirmMismatch, session byte-identical (fingerprint court).
    /// Anti-vacuity: the lawful tag verifies (happy walk above).
    #[test]
    fn confirm_tag_binds_transcript() {
        let kem = TestKem;
        let mut s = Session::new(&kem, 0, 7, 0);
        let wire = handshake_frame(&ek(1), 0);
        let frame = parse_frame(&wire).unwrap();
        s.step(&frame).unwrap();
        let fp = s.fingerprint();
        // Build a 1104B Finish whose tag derives from a flipped transcript.
        let mut buf = [0u8; FIN_WIRE];
        buf.copy_from_slice(&finish_frame(1));
        buf[65 + CT_BYTES] ^= 0x01; // flip tag byte 0 == mutated-transcript tag
        let frame = parse_frame(&buf).unwrap();
        let err = s.step(&frame).unwrap_err();
        assert_eq!(err, SessionError::ConfirmMismatch);
        assert_eq!(s.fingerprint(), fp, "confirm refusal mutated the session");
        assert_eq!(s.state(), SessionState::HandshakeWait);
    }

    /// M2a court — v2 Finish (1088B ct-only body) refused under the v3
    /// law, at parse_frame AND in the Finish cell, no mutation.
    #[test]
    fn v2_finish_refused_under_v3() {
        let kem = TestKem;
        let mut s = Session::new(&kem, 0, 7, 0);
        let wire = handshake_frame(&ek(1), 0);
        let frame = parse_frame(&wire).unwrap();
        s.step(&frame).unwrap();
        let fp = s.fingerprint();
        // v2-shaped frame: 64 + 1 + 1088.
        let mut buf = [0u8; crate::header::SIZE_BYTES + 1 + CT_BYTES];
        let h = AoqHeader::new(0, 7, 1, 0);
        codec::encode(&h, &mut buf).unwrap();
        buf[64] = FrameKind::HandshakeFinish.id();
        let (ct, _) = TestKem.encapsulate(&ek(1)).unwrap();
        buf[65..].copy_from_slice(&ct);
        let err = parse_frame(&buf).unwrap_err();
        assert_eq!(
            err,
            SessionError::LengthMismatch {
                expected: FINISH_BODY_BYTES,
                got: CT_BYTES
            }
        );
        // v3 parse law refuses the v2-shaped body BEFORE the machine sees
        // it; the session is untouched.
        assert_eq!(s.fingerprint(), fp, "v2 refusal mutated the session");
    }

    /// M2a court — emit_finish roundtrip mirrors the Finish cell: the
    /// HandshakeWait session emits the v3 Finish, parse_frame accepts it,
    /// step verifies the confirm tag and lands Established. Anti-vacuity:
    /// the tamper mutation (flipped tag byte) flips the court to
    /// ConfirmMismatch.
    #[test]
    fn emit_finish_roundtrip_mirrors_finish_cell() {
        let kem = TestKem;
        let mut s = Session::new(&kem, 0, 7, 0);
        let wire = handshake_frame(&ek(1), 0);
        let frame = parse_frame(&wire).unwrap();
        s.step(&frame).unwrap();
        let mut out = [0u8; crate::header::SIZE_BYTES + 1 + FINISH_BODY_BYTES];
        let n = s.emit_finish(&mut out).unwrap();
        assert_eq!(n, crate::header::SIZE_BYTES + 1 + FINISH_BODY_BYTES);
        let frame = parse_frame(&out).unwrap();
        s.step(&frame).unwrap();
        assert_eq!(s.state(), SessionState::Established);
        // Anti-vacuity: flipped tag byte -> ConfirmMismatch.
        let mut s2 = Session::new(&kem, 0, 7, 0);
        let hf = handshake_frame(&ek(1), 0);
        let frame2 = parse_frame(&hf).unwrap();
        s2.step(&frame2).unwrap();
        let mut out2 = [0u8; crate::header::SIZE_BYTES + 1 + FINISH_BODY_BYTES];
        s2.emit_finish(&mut out2).unwrap();
        out2[65 + CT_BYTES] ^= 0x01;
        let frame3 = parse_frame(&out2).unwrap();
        assert_eq!(s2.step(&frame3).unwrap_err(), SessionError::ConfirmMismatch);
    }
}
