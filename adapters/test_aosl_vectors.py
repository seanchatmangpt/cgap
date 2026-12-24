"""Zero-dependency Python 3.9+ unittest parity suite for canonical 64B AOSL vectors.

Loads `/Users/sac/affidavit/fixtures/arrow_blackboard_vectors.json` directly and
verifies exact encode, decode, and validate parity against
`/Users/sac/cgap/adapters/arrow_blackboard.py` across all 10 vectors.
"""

from __future__ import annotations

import json
from pathlib import Path
import sys
import unittest

ADAPTERS_DIR = Path(__file__).resolve().parent
if str(ADAPTERS_DIR) not in sys.path:
    sys.path.insert(0, str(ADAPTERS_DIR))

import arrow_blackboard as ab  # noqa: E402

VECTORS_PATH = Path("/Users/sac/affidavit/fixtures/arrow_blackboard_vectors.json")


def _load_fixture() -> dict:
    with VECTORS_PATH.open("r", encoding="utf-8") as fh:
        return json.load(fh)


class TestAoslVectorParity(unittest.TestCase):
    """Exact encode/decode/validate parity tests for the 10 canonical AOSL vectors."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.fixture = _load_fixture()
        cls.vectors = cls.fixture["vectors"]

    def test_fixture_contract_and_metadata_parity(self) -> None:
        fx = self.fixture
        self.assertEqual(fx["schema"], "affidavit.arrow_blackboard.aosl.v1")
        self.assertEqual(fx["standing"], ab.STANDING)
        self.assertEqual(ab.STANDING, "PARTIAL_ALIVE")
        self.assertIs(fx["ga_eligible"], False)
        self.assertIs(ab.GA_ELIGIBLE, False)
        self.assertEqual(fx["header_bytes"], ab.AOSL_HEADER_BYTES)
        self.assertEqual(fx["alignment_bytes"], ab.BLACKBOARD_ALIGNMENT_BYTES)
        self.assertEqual(fx["magic_ascii"].encode("ascii"), ab.AOSL_MAGIC)
        self.assertEqual(fx["flag_arrow_slab"], ab.FLAG_ARROW_SLAB)
        self.assertEqual(int(fx["refusal_code"], 16), ab.REFUSAL_BLACKBOARD_ALIGNMENT)
        self.assertEqual(fx["refusal_code_u16"], ab.REFUSAL_BLACKBOARD_ALIGNMENT)
        self.assertEqual(fx["refusal_code_u16"], 60176)
        self.assertEqual(fx["struct_pack_format"], ab.AOSL_STRUCT.format)

        companion = fx["companion_frame_sizes"]
        self.assertEqual(companion["aoq1_v4_header"], ab.AOQ1_V4_HEADER_BYTES)
        self.assertEqual(companion["aoq1_v4_header"], 192)
        self.assertEqual(companion["pccf_v2"], ab.PCCF_V2_BYTES)
        self.assertEqual(companion["pccf_v2"], 768)
        self.assertEqual(companion["aod2_footer"], ab.AOD2_FOOTER_BYTES)
        self.assertEqual(companion["aod2_footer"], 4800)
        self.assertEqual(ab.COMPANION_FRAME_BYTES["AoQ1_v4"], 192)
        self.assertEqual(ab.COMPANION_FRAME_BYTES["PccfV2"], 768)
        self.assertEqual(ab.COMPANION_FRAME_BYTES["AOD2"], 4800)

        self.assertEqual(len(self.vectors), 10)

    def _assert_eb10(self, fn, *args, **kwargs) -> None:
        with self.assertRaises(ab.BlackboardError) as ctx:
            fn(*args, **kwargs)
        self.assertEqual(ctx.exception.code, ab.REFUSAL_BLACKBOARD_ALIGNMENT)

    def test_all_vectors_encode_decode_validate_parity(self) -> None:
        adapter = ab.FencedDuckDbBlackboardAdapter()

        for vec in self.vectors:
            vec_id = vec["id"]
            expected = vec["expected"]
            magic_bytes = vec["magic"].encode("ascii")
            flags = vec["flags"]
            offset_bytes = vec["offset_bytes"]
            payload_len = vec["payload_len"]
            alignment_bytes = vec["alignment_bytes"]
            reserved_bytes = bytes.fromhex(vec["reserved_hex"])
            expected_wire = bytes.fromhex(vec["header_hex"])

            with self.subTest(vector_id=vec_id, expected=expected):
                self.assertEqual(len(reserved_bytes), 32)
                self.assertEqual(len(expected_wire), ab.AOSL_HEADER_BYTES)
                self.assertEqual(
                    ab.AOSL_STRUCT.pack(
                        magic_bytes,
                        flags,
                        offset_bytes,
                        payload_len,
                        alignment_bytes,
                        reserved_bytes,
                    ),
                    expected_wire,
                )

                header = ab.ArrowSlabHeader(
                    offset_bytes=offset_bytes,
                    payload_len=payload_len,
                    flags=flags,
                    alignment_bytes=alignment_bytes,
                    magic=magic_bytes,
                    reserved=reserved_bytes,
                )

                if expected == "OK":
                    # Encode parity
                    encoded = ab.encode_aosl_header(
                        offset_bytes=offset_bytes,
                        payload_len=payload_len,
                        flags=flags,
                        alignment_bytes=alignment_bytes,
                        magic=magic_bytes,
                        reserved=reserved_bytes,
                    )
                    self.assertEqual(encoded, expected_wire)
                    self.assertEqual(header.to_bytes(), expected_wire)
                    self.assertEqual(
                        adapter.wrap_slab(offset_bytes=offset_bytes, payload_len=payload_len),
                        expected_wire,
                    )

                    # Decode parity (bytes, bytearray, memoryview, classmethod, adapter)
                    decoded = ab.decode_aosl_header(expected_wire)
                    self.assertEqual(decoded, header)
                    self.assertEqual(decoded.magic, magic_bytes)
                    self.assertEqual(decoded.flags, flags)
                    self.assertEqual(decoded.offset_bytes, offset_bytes)
                    self.assertEqual(decoded.payload_len, payload_len)
                    self.assertEqual(decoded.alignment_bytes, alignment_bytes)
                    self.assertEqual(decoded.reserved, reserved_bytes)
                    self.assertEqual(ab.ArrowSlabHeader.from_bytes(expected_wire), header)
                    self.assertEqual(ab.decode_aosl_header(bytearray(expected_wire)), header)
                    self.assertEqual(ab.decode_aosl_header(memoryview(expected_wire)), header)
                    self.assertEqual(adapter.unwrap_slab(expected_wire), header)

                    # Validate parity
                    self.assertIsNone(header.validate())
                    self.assertEqual(ab.validate_aosl_header(header), header)
                    self.assertEqual(ab.validate_aosl_header(expected_wire), header)
                else:
                    expected_code = int(expected, 16)
                    self.assertEqual(expected_code, ab.REFUSAL_BLACKBOARD_ALIGNMENT)

                    # Encode refusal parity
                    self._assert_eb10(
                        ab.encode_aosl_header,
                        offset_bytes=offset_bytes,
                        payload_len=payload_len,
                        flags=flags,
                        alignment_bytes=alignment_bytes,
                        magic=magic_bytes,
                        reserved=reserved_bytes,
                    )
                    self._assert_eb10(header.to_bytes)

                    # Decode refusal parity
                    self._assert_eb10(ab.decode_aosl_header, expected_wire)
                    self._assert_eb10(ab.ArrowSlabHeader.from_bytes, expected_wire)
                    self._assert_eb10(adapter.unwrap_slab, expected_wire)

                    # Validate refusal parity
                    self._assert_eb10(header.validate)
                    self._assert_eb10(ab.validate_aosl_header, header)
                    self._assert_eb10(ab.validate_aosl_header, expected_wire)


if __name__ == "__main__":
    unittest.main(verbosity=2)
