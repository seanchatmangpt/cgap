"""Fenced cgap Python adapter for the canonical 64-byte Arrow Blackboard header (`AOSL`).

Maintains strict boundary separation:
- `AOSL` 64-byte little-endian header codec and fail-closed validator (`0xEB10` / 60176).
- Keeps DuckDB (`duckdb`, `frozen-duckdb`) strictly fenced outside `affidavit` Ring 0
  (`0xEB0E` / 60174); this module never imports `duckdb` and operates solely as an
  external zero-dependency IPC framing adapter.
- Note: `wasm-strip` is for binary density ONLY (never secrecy).
  `ga_eligible = False`, standing = `PARTIAL_ALIVE`.
"""

from __future__ import annotations

from dataclasses import dataclass
import struct
from typing import Mapping, Union

__all__ = [
    "AOD2_FOOTER_BYTES",
    "AOQ1_V4_HEADER_BYTES",
    "AOSL_HEADER_BYTES",
    "AOSL_MAGIC",
    "AOSL_STRUCT",
    "BLACKBOARD_ALIGNMENT_BYTES",
    "COMPANION_FRAME_BYTES",
    "FENCED_OUT_SUBSYSTEMS",
    "FLAG_ARROW_SLAB",
    "FOSS_STEWARD_EXEMPTION_CLAIMED",
    "GA_ELIGIBLE",
    "KAPPA_ADMIT",
    "KAPPA_PARTIAL",
    "KAPPA_REFUSE",
    "KAPPA_VERDICTS",
    "LOOP_REFUSAL_VARIANTS",
    "LOOP_STAGES",
    "PCCF_V2_BYTES",
    "REFUSAL_BAD_ENVELOPE",
    "REFUSAL_BLACKBOARD_ALIGNMENT",
    "REFUSAL_BROKEN_CAUSAL_LINK",
    "REFUSAL_EDGE_TRANSPORT_VIOLATION",
    "REFUSAL_FENCED_CODE_BOUNDARY",
    "REFUSAL_IFR_REFUSAL",
    "REFUSAL_STALE_OR_DESTROYED_EPOCH",
    "RELEASE_FACE_MODE",
    "RESERVED_ZERO_SLACK",
    "STAGE_ACTUATE",
    "STAGE_ADMIT",
    "STAGE_PLAN",
    "STAGE_RECEIPT",
    "STAGE_SENSE",
    "STANDING",
    "U8_MAX",
    "U32_MAX",
    "U64_MAX",
    "WASM_STRIP_DENSITY_ONLY",
    "ArrowSlabHeader",
    "BlackboardError",
    "FencedDuckDbBlackboardAdapter",
    "LoopTransitionError",
    "LoopTransitionResult",
    "assert_ring0_fenced",
    "decode_aosl_header",
    "encode_aosl_header",
    "validate_aosl_header",
    "validate_loop_transition",
]

# Canonical 64-byte little-endian Arrow Blackboard header constants
AOSL_MAGIC: bytes = b"AOSL"
AOSL_HEADER_BYTES: int = 64
BLACKBOARD_ALIGNMENT_BYTES: int = 64
FLAG_ARROW_SLAB: int = 1 << 0
RESERVED_ZERO_SLACK: bytes = b"\x00" * 32

U8_MAX: int = 255
U32_MAX: int = (1 << 32) - 1
U64_MAX: int = (1 << 64) - 1

# Wire format:
#   [0..4]   magic: [u8; 4] = b"AOSL"
#   [4..8]   flags: u32 LE (= 1)
#   [8..16]  offset_bytes: u64 LE (multiple of 64)
#   [16..24] payload_len: u64 LE (> 0, offset_bytes + payload_len <= U64_MAX)
#   [24..32] alignment_bytes: u64 LE (= 64)
#   [32..64] reserved: [u8; 32] (all 0x00)
AOSL_STRUCT: struct.Struct = struct.Struct("<4sIQQQ32s")
if AOSL_STRUCT.size != AOSL_HEADER_BYTES:  # pragma: no cover - static invariant
    raise RuntimeError(f"AOSL_STRUCT size must be 64, got {AOSL_STRUCT.size}")

# Refusal codes (existing RefusalCode variants ONLY)
REFUSAL_BAD_ENVELOPE: int = 0xE501  # 58625 (E501BadEnvelope)
REFUSAL_STALE_OR_DESTROYED_EPOCH: int = 0xE546  # 58694 (E546StaleOrDestroyedEpoch)
REFUSAL_BROKEN_CAUSAL_LINK: int = 0xE547  # 58695 (E547BrokenCausalLink)
REFUSAL_IFR_REFUSAL: int = 0xE812  # 59410 (E812IfrRefusal)
REFUSAL_EDGE_TRANSPORT_VIOLATION: int = 0xEB0A  # 60170 (EB0AEdgeTransportViolation)
REFUSAL_FENCED_CODE_BOUNDARY: int = 0xEB0E  # 60174 (provisional fence code)
REFUSAL_BLACKBOARD_ALIGNMENT: int = 0xEB10  # 60176 (EB10BlackboardAlignment)

LOOP_REFUSAL_VARIANTS: Mapping[int, str] = {
    REFUSAL_BAD_ENVELOPE: "E501BadEnvelope",
    REFUSAL_STALE_OR_DESTROYED_EPOCH: "E546StaleOrDestroyedEpoch",
    REFUSAL_BROKEN_CAUSAL_LINK: "E547BrokenCausalLink",
    REFUSAL_IFR_REFUSAL: "E812IfrRefusal",
    REFUSAL_EDGE_TRANSPORT_VIOLATION: "EB0AEdgeTransportViolation",
    REFUSAL_BLACKBOARD_ALIGNMENT: "EB10BlackboardAlignment",
}

# Closed 5-stage Autonomic Cybernetic Loop constants (v26.12.19)
STAGE_SENSE: int = 1
STAGE_PLAN: int = 2
STAGE_ADMIT: int = 3
STAGE_ACTUATE: int = 4
STAGE_RECEIPT: int = 5
LOOP_STAGES: Mapping[int, str] = {
    STAGE_SENSE: "Sense(OCEL2)",
    STAGE_PLAN: "Plan(HTN-FOND/POWL2)",
    STAGE_ADMIT: "Admit(Kappa/Lease)",
    STAGE_ACTUATE: "Actuate(A2A/MCP)",
    STAGE_RECEIPT: "Receipt(Feedback)",
}

KAPPA_ADMIT: int = 1
KAPPA_REFUSE: int = 2
KAPPA_PARTIAL: int = 3
KAPPA_VERDICTS: Mapping[int, str] = {
    KAPPA_ADMIT: "Admit",
    KAPPA_REFUSE: "Refuse",
    KAPPA_PARTIAL: "Partial",
}

# Companion cache-line-aligned frame sizes (all integer multiples of 64 B)
AOQ1_V4_HEADER_BYTES: int = 192  # 3 x 64 B
PCCF_V2_BYTES: int = 768  # 12 x 64 B
AOD2_FOOTER_BYTES: int = 4800  # 75 x 64 B
COMPANION_FRAME_BYTES: Mapping[str, int] = {
    "AoQ1_v4": AOQ1_V4_HEADER_BYTES,
    "PccfV2": PCCF_V2_BYTES,
    "AOD2": AOD2_FOOTER_BYTES,
}

# Operational / standing metadata
WASM_STRIP_DENSITY_ONLY: bool = True
GA_ELIGIBLE: bool = False
STANDING: str = "PARTIAL_ALIVE"
RELEASE_FACE_MODE: str = "PAPER_FIRST_PRIVATE_IMPL"
FOSS_STEWARD_EXEMPTION_CLAIMED: bool = False

# Subsystems strictly fenced outside affidavit Ring 0 (0xEB0E)
FENCED_OUT_SUBSYSTEMS: frozenset[str] = frozenset({"duckdb", "frozen-duckdb"})
_RING0_ZONES: frozenset[str] = frozenset(
    {"ring0", "ring-0", "affidavit-ring0", "affidavit_ring0", "wasm-ring0"}
)


class BlackboardError(ValueError):
    """Fail-closed refusal for AOSL header violations (0xEB10) or Ring 0 fence breaches (0xEB0E)."""

    def __init__(self, code: int = REFUSAL_BLACKBOARD_ALIGNMENT, message: str = "") -> None:
        if isinstance(code, bool) or not isinstance(code, int):
            raise TypeError(f"refusal code must be an int (not bool), got {code!r}")
        self.code: int = int(code)
        self.message: str = message
        detail = f"0x{self.code:04X}" + (f": {message}" if message else "")
        super().__init__(detail)


class LoopTransitionError(BlackboardError):
    """Fail-closed refusal raised by `validate_loop_transition`."""

    def __init__(self, code: int, reason: str, detail: str = "") -> None:
        if isinstance(code, bool) or not isinstance(code, int) or code not in LOOP_REFUSAL_VARIANTS:
            raise ValueError(f"RefusalCode {code!r} is not in existing canonical set")
        self.variant: str = LOOP_REFUSAL_VARIANTS[code]
        self.reason: str = reason
        self.detail: str = detail
        msg = f"{self.variant} [{reason}]" + (f": {detail}" if detail else "")
        super().__init__(code, msg)


@dataclass(frozen=True)
class LoopTransitionResult:
    """Validated closed 5-stage autonomic loop transition."""

    from_stage: int
    to_stage: int
    from_epoch: int
    to_epoch: int
    kappa: int
    wrapped_epoch: bool


def _is_exact_int(value: object) -> bool:
    """Return True iff value is an integer and explicitly NOT a Python bool."""
    if isinstance(value, bool):
        return False
    return isinstance(value, int)


def _to_bytes_exact(value: object, field_name: str) -> bytes:
    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    raise BlackboardError(
        REFUSAL_BLACKBOARD_ALIGNMENT,
        f"{field_name} must be bytes-like",
    )


@dataclass(frozen=True)
class ArrowSlabHeader:
    """Canonical 64-byte little-endian Arrow Blackboard header (`AOSL`)."""

    offset_bytes: int
    payload_len: int
    flags: int = FLAG_ARROW_SLAB
    alignment_bytes: int = BLACKBOARD_ALIGNMENT_BYTES
    magic: bytes = AOSL_MAGIC
    reserved: bytes = RESERVED_ZERO_SLACK

    def validate(self) -> None:
        """Validate all AOSL 64-byte invariants; raises BlackboardError(0xEB10) on any violation."""
        magic_bytes = _to_bytes_exact(self.magic, "magic")
        if magic_bytes != AOSL_MAGIC:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"invalid magic {magic_bytes!r}; expected {AOSL_MAGIC!r}",
            )

        if not _is_exact_int(self.flags) or self.flags < 0 or self.flags > U32_MAX:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"flags out of u32 range: {self.flags!r}",
            )
        if self.flags != FLAG_ARROW_SLAB:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"flags must equal FLAG_ARROW_SLAB ({FLAG_ARROW_SLAB}), got {self.flags:#x}",
            )

        if (
            not _is_exact_int(self.offset_bytes)
            or self.offset_bytes < 0
            or self.offset_bytes > U64_MAX
        ):
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"offset_bytes out of u64 range: {self.offset_bytes!r}",
            )
        if self.offset_bytes % BLACKBOARD_ALIGNMENT_BYTES != 0:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"offset_bytes ({self.offset_bytes}) must be a multiple of {BLACKBOARD_ALIGNMENT_BYTES}",
            )

        if (
            not _is_exact_int(self.payload_len)
            or self.payload_len <= 0
            or self.payload_len > U64_MAX
        ):
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"payload_len must be in 1..={U64_MAX}, got {self.payload_len!r}",
            )

        if self.offset_bytes + self.payload_len > U64_MAX:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                "offset_bytes + payload_len overflows u64",
            )

        if (
            not _is_exact_int(self.alignment_bytes)
            or self.alignment_bytes != BLACKBOARD_ALIGNMENT_BYTES
        ):
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"alignment_bytes must equal {BLACKBOARD_ALIGNMENT_BYTES}, got {self.alignment_bytes!r}",
            )

        reserved_bytes = _to_bytes_exact(self.reserved, "reserved")
        if len(reserved_bytes) != 32 or reserved_bytes != RESERVED_ZERO_SLACK:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                "reserved slack [32..64] must be 32 zero bytes (0x00)",
            )

    def to_bytes(self) -> bytes:
        """Validate and encode this header into canonical 64-byte little-endian wire bytes."""
        self.validate()
        return AOSL_STRUCT.pack(
            bytes(self.magic),
            self.flags,
            self.offset_bytes,
            self.payload_len,
            self.alignment_bytes,
            bytes(self.reserved),
        )

    @classmethod
    def from_bytes(cls, raw: Union[bytes, bytearray, memoryview]) -> "ArrowSlabHeader":
        """Decode and validate a 64-byte little-endian AOSL wire header (`0xEB10`)."""
        buf = _to_bytes_exact(raw, "raw")
        if len(buf) != AOSL_HEADER_BYTES:
            raise BlackboardError(
                REFUSAL_BLACKBOARD_ALIGNMENT,
                f"AOSL header must be exactly {AOSL_HEADER_BYTES} bytes, got {len(buf)}",
            )
        magic, flags, offset_bytes, payload_len, alignment_bytes, reserved = AOSL_STRUCT.unpack(buf)
        hdr = cls(
            offset_bytes=offset_bytes,
            payload_len=payload_len,
            flags=flags,
            alignment_bytes=alignment_bytes,
            magic=magic,
            reserved=reserved,
        )
        hdr.validate()
        return hdr


def encode_aosl_header(
    offset_bytes: int,
    payload_len: int,
    *,
    flags: int = FLAG_ARROW_SLAB,
    alignment_bytes: int = BLACKBOARD_ALIGNMENT_BYTES,
    magic: bytes = AOSL_MAGIC,
    reserved: bytes = RESERVED_ZERO_SLACK,
) -> bytes:
    """Construct, validate, and encode a canonical 64-byte AOSL header."""
    return ArrowSlabHeader(
        offset_bytes=offset_bytes,
        payload_len=payload_len,
        flags=flags,
        alignment_bytes=alignment_bytes,
        magic=magic,
        reserved=reserved,
    ).to_bytes()


def decode_aosl_header(raw: Union[bytes, bytearray, memoryview]) -> ArrowSlabHeader:
    """Decode and validate a 64-byte little-endian AOSL header (`0xEB10`)."""
    return ArrowSlabHeader.from_bytes(raw)


def validate_aosl_header(
    raw_or_header: Union[bytes, bytearray, memoryview, ArrowSlabHeader],
) -> ArrowSlabHeader:
    """Validate either raw 64B AOSL wire bytes or an ArrowSlabHeader instance (`0xEB10`)."""
    if isinstance(raw_or_header, ArrowSlabHeader):
        raw_or_header.validate()
        return raw_or_header
    return ArrowSlabHeader.from_bytes(raw_or_header)


def assert_ring0_fenced(subsystem: str, *, target_zone: str = "cgap_external_ipc") -> None:
    """Refuse (`0xEB0E`) if a fenced-out subsystem (e.g. DuckDB) attempts to enter Ring 0."""
    if not isinstance(subsystem, str) or not isinstance(target_zone, str):
        raise BlackboardError(
            REFUSAL_FENCED_CODE_BOUNDARY,
            "subsystem and target_zone must be strings",
        )
    norm_sub = subsystem.strip().lower().replace("_", "-")
    norm_zone = target_zone.strip().lower().replace("_", "-")
    is_fenced_sub = norm_sub in FENCED_OUT_SUBSYSTEMS or "duckdb" in norm_sub
    if is_fenced_sub and (norm_zone in _RING0_ZONES or "ring0" in norm_zone or "ring-0" in norm_zone):
        raise BlackboardError(
            REFUSAL_FENCED_CODE_BOUNDARY,
            f"fenced subsystem {subsystem!r} is forbidden inside affidavit Ring 0 ({target_zone!r})",
        )


def validate_loop_transition(
    from_stage: int,
    to_stage: int,
    from_epoch: int,
    to_epoch: int,
    kappa: int,
) -> LoopTransitionResult:
    """Enforce the exact canonical v26.12.19 closed 5-stage autonomic cybernetic loop law."""
    # Reject Python bool (bool subclasses int) and non-integer / out-of-width inputs fail-closed.
    if isinstance(from_stage, bool) or not _is_exact_int(from_stage) or from_stage < 0 or from_stage > U8_MAX:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_from_stage_type",
            f"from_stage must be u8 int (not bool), got {from_stage!r}",
        )
    if isinstance(to_stage, bool) or not _is_exact_int(to_stage) or to_stage < 0 or to_stage > U8_MAX:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_to_stage_type",
            f"to_stage must be u8 int (not bool), got {to_stage!r}",
        )
    if isinstance(kappa, bool) or not _is_exact_int(kappa) or kappa < 0 or kappa > U8_MAX:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_kappa_type",
            f"kappa must be u8 int (not bool), got {kappa!r}",
        )
    if isinstance(from_epoch, bool) or not _is_exact_int(from_epoch) or from_epoch < 0 or from_epoch > U64_MAX:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_from_epoch_type",
            f"from_epoch must be u64 int (not bool), got {from_epoch!r}",
        )
    if isinstance(to_epoch, bool) or not _is_exact_int(to_epoch) or to_epoch < 0 or to_epoch > U64_MAX:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_to_epoch_type",
            f"to_epoch must be u64 int (not bool), got {to_epoch!r}",
        )

    # 1. If from_stage not in 1..=5 or to_stage not in 1..=5 -> Err(0xE547 / E547BrokenCausalLink)
    if from_stage not in LOOP_STAGES or to_stage not in LOOP_STAGES:
        raise LoopTransitionError(
            REFUSAL_BROKEN_CAUSAL_LINK,
            "stage_out_of_bounds",
            f"from_stage={from_stage}, to_stage={to_stage} must be in 1..=5",
        )

    # 2. If kappa not in 1..=3 -> Err(0xE501 / E501BadEnvelope)
    if kappa not in KAPPA_VERDICTS:
        raise LoopTransitionError(
            REFUSAL_BAD_ENVELOPE,
            "invalid_kappa_verdict",
            f"kappa={kappa} must be in 1..=3",
        )

    # 3. If from_epoch == 0 or to_epoch == 0 -> Err(0xE546 / E546StaleOrDestroyedEpoch)
    if from_epoch == 0 or to_epoch == 0:
        raise LoopTransitionError(
            REFUSAL_STALE_OR_DESTROYED_EPOCH,
            "zero_epoch",
            f"from_epoch={from_epoch}, to_epoch={to_epoch} must be nonzero",
        )

    # 4. If from_stage == 5 and to_stage == 1: require to_epoch == from_epoch + 1 (no u64 overflow)
    if from_stage == STAGE_RECEIPT and to_stage == STAGE_SENSE:
        if from_epoch >= U64_MAX or to_epoch != from_epoch + 1:
            raise LoopTransitionError(
                REFUSAL_STALE_OR_DESTROYED_EPOCH,
                "wrap_epoch_mismatch",
                f"Receipt(5)->Sense(1) requires to_epoch == from_epoch + 1 without u64 overflow",
            )
        return LoopTransitionResult(
            from_stage=from_stage,
            to_stage=to_stage,
            from_epoch=from_epoch,
            to_epoch=to_epoch,
            kappa=kappa,
            wrapped_epoch=True,
        )

    # 5. Else if to_stage == from_stage + 1:
    if to_stage == from_stage + 1:
        if to_epoch != from_epoch:
            raise LoopTransitionError(
                REFUSAL_STALE_OR_DESTROYED_EPOCH,
                "intra_epoch_mismatch",
                f"stage {from_stage}->{to_stage} requires to_epoch == from_epoch",
            )
        if from_stage == STAGE_ADMIT and to_stage == STAGE_ACTUATE and kappa != KAPPA_ADMIT:
            raise LoopTransitionError(
                REFUSAL_IFR_REFUSAL,
                "admit_to_actuate_without_kappa_admit",
                f"Admit(3)->Actuate(4) requires kappa=1 (Admit), got kappa={kappa}",
            )
        return LoopTransitionResult(
            from_stage=from_stage,
            to_stage=to_stage,
            from_epoch=from_epoch,
            to_epoch=to_epoch,
            kappa=kappa,
            wrapped_epoch=False,
        )

    # 6. Else -> Err(0xE547 / E547BrokenCausalLink)
    raise LoopTransitionError(
        REFUSAL_BROKEN_CAUSAL_LINK,
        "non_sequential_stage_transition",
        f"disallowed transition {from_stage}->{to_stage}",
    )


class FencedDuckDbBlackboardAdapter:
    """Fenced external cgap IPC adapter for DuckDB Arrow slabs outside affidavit Ring 0.

    Does not import or link DuckDB inside Ring 0; only marshals and validates 64-byte
    `AOSL` headers across the external IPC boundary (`0xEB0E` / `0xEB10`).
    """

    def __init__(self, zone: str = "cgap_external_ipc") -> None:
        assert_ring0_fenced("duckdb", target_zone=zone)
        self.zone: str = zone

    def wrap_slab(self, offset_bytes: int, payload_len: int) -> bytes:
        """Validate fence (`0xEB0E`) and encode a 64-byte AOSL header (`0xEB10`)."""
        assert_ring0_fenced("duckdb", target_zone=self.zone)
        return encode_aosl_header(offset_bytes=offset_bytes, payload_len=payload_len)

    def unwrap_slab(self, raw: Union[bytes, bytearray, memoryview]) -> ArrowSlabHeader:
        """Validate fence (`0xEB0E`) and decode/validate a 64-byte AOSL header (`0xEB10`)."""
        assert_ring0_fenced("duckdb", target_zone=self.zone)
        return decode_aosl_header(raw)


def _assert_code(fn_name: str, expected_code: int, fn) -> None:
    try:
        fn()
    except BlackboardError as exc:
        if isinstance(exc.code, bool) or exc.code != expected_code:
            raise AssertionError(f"{fn_name}: expected 0x{expected_code:04X}, got {exc.code!r}") from exc
        return
    raise AssertionError(f"{fn_name}: expected BlackboardError(0x{expected_code:04X}), but call succeeded")


def _assert_eb10(fn_name: str, fn) -> None:
    _assert_code(fn_name, REFUSAL_BLACKBOARD_ALIGNMENT, fn)


def _run_self_tests() -> None:
    # Companion frame alignment checks
    assert AOQ1_V4_HEADER_BYTES == 192 and AOQ1_V4_HEADER_BYTES % 64 == 0
    assert PCCF_V2_BYTES == 768 and PCCF_V2_BYTES % 64 == 0
    assert AOD2_FOOTER_BYTES == 4800 and AOD2_FOOTER_BYTES % 64 == 0
    assert WASM_STRIP_DENSITY_ONLY is True
    assert GA_ELIGIBLE is False
    assert STANDING == "PARTIAL_ALIVE"
    assert RELEASE_FACE_MODE == "PAPER_FIRST_PRIVATE_IMPL"
    assert FOSS_STEWARD_EXEMPTION_CLAIMED is False

    # Valid round-trip case
    adapter = FencedDuckDbBlackboardAdapter()
    wire = adapter.wrap_slab(offset_bytes=64, payload_len=AOQ1_V4_HEADER_BYTES)
    assert len(wire) == 64
    decoded = adapter.unwrap_slab(wire)
    assert decoded == ArrowSlabHeader(offset_bytes=64, payload_len=AOQ1_V4_HEADER_BYTES)
    assert decoded.to_bytes() == wire

    # Boundary valid case: offset_bytes = 0 and offset + payload == U64_MAX
    max_wire = encode_aosl_header(offset_bytes=0, payload_len=U64_MAX)
    assert decode_aosl_header(max_wire).payload_len == U64_MAX

    # All 8 negative 0xEB10 cases:
    # 1. Wrong header byte length (!= 64)
    _assert_eb10("neg_1_short_len", lambda: decode_aosl_header(wire[:63]))
    _assert_eb10("neg_1_long_len", lambda: decode_aosl_header(wire + b"\x00"))

    # 2. Bad magic (!= b"AOSL")
    bad_magic = b"NOPE" + wire[4:]
    _assert_eb10("neg_2_bad_magic", lambda: decode_aosl_header(bad_magic))

    # 3. Bad flags (!= FLAG_ARROW_SLAB)
    bad_flags_zero = AOSL_STRUCT.pack(AOSL_MAGIC, 0, 64, 192, 64, RESERVED_ZERO_SLACK)
    bad_flags_extra = AOSL_STRUCT.pack(
        AOSL_MAGIC, FLAG_ARROW_SLAB | 0x80, 64, 192, 64, RESERVED_ZERO_SLACK
    )
    _assert_eb10("neg_3_flags_zero", lambda: decode_aosl_header(bad_flags_zero))
    _assert_eb10("neg_3_flags_extra", lambda: decode_aosl_header(bad_flags_extra))

    # 4. Unaligned offset_bytes (offset_bytes % 64 != 0)
    bad_offset = AOSL_STRUCT.pack(AOSL_MAGIC, FLAG_ARROW_SLAB, 65, 192, 64, RESERVED_ZERO_SLACK)
    _assert_eb10("neg_4_unaligned_offset", lambda: decode_aosl_header(bad_offset))

    # 5. Zero payload_len (payload_len == 0)
    bad_len = AOSL_STRUCT.pack(AOSL_MAGIC, FLAG_ARROW_SLAB, 64, 0, 64, RESERVED_ZERO_SLACK)
    _assert_eb10("neg_5_zero_payload", lambda: decode_aosl_header(bad_len))

    # 6. offset_bytes + payload_len overflows u64
    bad_overflow = AOSL_STRUCT.pack(
        AOSL_MAGIC, FLAG_ARROW_SLAB, U64_MAX - 63, 64, 64, RESERVED_ZERO_SLACK
    )
    _assert_eb10("neg_6_u64_overflow", lambda: decode_aosl_header(bad_overflow))

    # 7. Bad alignment_bytes (!= 64)
    bad_align = AOSL_STRUCT.pack(AOSL_MAGIC, FLAG_ARROW_SLAB, 64, 192, 32, RESERVED_ZERO_SLACK)
    _assert_eb10("neg_7_bad_alignment", lambda: decode_aosl_header(bad_align))

    # 8. Non-zero reserved slack ([32..64] != 0x00)
    bad_reserved = bytearray(wire)
    bad_reserved[63] = 0x01
    _assert_eb10("neg_8_nonzero_reserved", lambda: decode_aosl_header(bytes(bad_reserved)))

    # DuckDB Ring 0 fence (0xEB0E) check
    for zone in ("affidavit-ring0", "ring0"):
        _assert_code(
            f"ring0_fence_{zone}",
            REFUSAL_FENCED_CODE_BOUNDARY,
            lambda z=zone: FencedDuckDbBlackboardAdapter(zone=z),
        )

    # Skeptic Python bool rejection checks on AOSL fields and BlackboardError
    _assert_eb10("bool_offset_true", lambda: encode_aosl_header(offset_bytes=True, payload_len=64))  # type: ignore[arg-type]
    _assert_eb10("bool_offset_false", lambda: encode_aosl_header(offset_bytes=False, payload_len=64))  # type: ignore[arg-type]
    _assert_eb10("bool_payload_true", lambda: encode_aosl_header(offset_bytes=64, payload_len=True))  # type: ignore[arg-type]
    _assert_eb10("bool_flags_true", lambda: encode_aosl_header(offset_bytes=64, payload_len=64, flags=True))  # type: ignore[arg-type]
    _assert_eb10("bool_align_true", lambda: encode_aosl_header(offset_bytes=64, payload_len=64, alignment_bytes=True))  # type: ignore[arg-type]
    try:
        BlackboardError(True)  # type: ignore[arg-type]
    except TypeError:
        pass
    else:
        raise AssertionError("BlackboardError(True) must raise TypeError")

    # Closed 5-stage Autonomic Cybernetic Loop positive transition checks
    assert validate_loop_transition(STAGE_SENSE, STAGE_PLAN, 1, 1, KAPPA_ADMIT).wrapped_epoch is False
    assert validate_loop_transition(STAGE_PLAN, STAGE_ADMIT, 1, 1, KAPPA_REFUSE).wrapped_epoch is False
    assert validate_loop_transition(STAGE_PLAN, STAGE_ADMIT, 1, 1, KAPPA_PARTIAL).wrapped_epoch is False
    assert validate_loop_transition(STAGE_ADMIT, STAGE_ACTUATE, 1, 1, KAPPA_ADMIT).wrapped_epoch is False
    assert validate_loop_transition(STAGE_ACTUATE, STAGE_RECEIPT, 1, 1, KAPPA_ADMIT).wrapped_epoch is False
    assert validate_loop_transition(STAGE_RECEIPT, STAGE_SENSE, 1, 2, KAPPA_ADMIT).wrapped_epoch is True
    assert validate_loop_transition(STAGE_RECEIPT, STAGE_SENSE, U64_MAX - 1, U64_MAX, KAPPA_ADMIT).wrapped_epoch is True

    # Closed 5-stage Autonomic Cybernetic Loop negative & skeptic bool checks
    _assert_code("loop_bool_from_stage", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(True, 2, 1, 1, 1))  # type: ignore[arg-type]
    _assert_code("loop_bool_to_stage", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(1, True, 1, 1, 1))  # type: ignore[arg-type]
    _assert_code("loop_bool_from_epoch", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(1, 2, True, 1, 1))  # type: ignore[arg-type]
    _assert_code("loop_bool_to_epoch", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(1, 2, 1, True, 1))  # type: ignore[arg-type]
    _assert_code("loop_bool_kappa", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(3, 4, 1, 1, True))  # type: ignore[arg-type]
    _assert_code("loop_bool_false_epoch", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(1, 2, False, 1, 1))  # type: ignore[arg-type]

    _assert_code("loop_stage_0", REFUSAL_BROKEN_CAUSAL_LINK, lambda: validate_loop_transition(0, 1, 1, 1, 1))
    _assert_code("loop_stage_6", REFUSAL_BROKEN_CAUSAL_LINK, lambda: validate_loop_transition(5, 6, 1, 1, 1))
    _assert_code("loop_kappa_0", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(3, 4, 1, 1, 0))
    _assert_code("loop_kappa_4", REFUSAL_BAD_ENVELOPE, lambda: validate_loop_transition(3, 4, 1, 1, 4))
    _assert_code("loop_epoch_zero", REFUSAL_STALE_OR_DESTROYED_EPOCH, lambda: validate_loop_transition(1, 2, 0, 0, 1))
    _assert_code("loop_wrap_stale", REFUSAL_STALE_OR_DESTROYED_EPOCH, lambda: validate_loop_transition(5, 1, 1, 1, 1))
    _assert_code("loop_wrap_overflow", REFUSAL_STALE_OR_DESTROYED_EPOCH, lambda: validate_loop_transition(5, 1, U64_MAX, U64_MAX, 1))
    _assert_code("loop_intra_epoch_skip", REFUSAL_STALE_OR_DESTROYED_EPOCH, lambda: validate_loop_transition(1, 2, 1, 2, 1))
    _assert_code("loop_admit_refuse_0xe812", REFUSAL_IFR_REFUSAL, lambda: validate_loop_transition(3, 4, 1, 1, KAPPA_REFUSE))
    _assert_code("loop_admit_partial_0xe812", REFUSAL_IFR_REFUSAL, lambda: validate_loop_transition(3, 4, 1, 1, KAPPA_PARTIAL))
    _assert_code("loop_skip_1_to_4", REFUSAL_BROKEN_CAUSAL_LINK, lambda: validate_loop_transition(1, 4, 1, 1, 1))
    _assert_code("loop_reverse_4_to_2", REFUSAL_BROKEN_CAUSAL_LINK, lambda: validate_loop_transition(4, 2, 1, 1, 1))
    _assert_code("loop_self_1_to_1", REFUSAL_BROKEN_CAUSAL_LINK, lambda: validate_loop_transition(1, 1, 1, 1, 1))


if __name__ == "__main__":
    _run_self_tests()
    print("arrow_blackboard self-test: PASS (valid + 8x 0xEB10 + 0xEB0E + bool guards + 5-stage loop)")
