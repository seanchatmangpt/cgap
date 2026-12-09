/* AOQ4 v26.12.8 lane C19 c-layout-parity: C view of the 64B hot header, LE serialized by hand. */
/* Prints the 64 serialized bytes as hex; aoq4_c_layout_check.sh compares against Rust + python3. */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include "cgap_aoq4.h"

/* Natural-alignment (no packing) mirror of the repr(C) hot header. */
typedef struct {
    uint8_t magic[4];
    uint16_t wire_version;
    uint16_t frame_flags;
    uint16_t profile_id;
    uint16_t opcode_or_refusal;
    uint32_t triage_or_band;
    uint64_t epoch_id;
    uint64_t sequence_no;
    uint64_t payload_byte_len;
    uint64_t route_tag;
    uint8_t header_gmac_tag[16];
} Aoq4Hot;

_Static_assert(sizeof(Aoq4Hot) == 64, "sizeof hot header");
_Static_assert(offsetof(Aoq4Hot, magic) == CGAP_AOQ4_MAGIC_OFFSET, "off magic");
_Static_assert(offsetof(Aoq4Hot, wire_version) == CGAP_AOQ4_WIRE_VERSION_OFFSET, "off wire_version");
_Static_assert(offsetof(Aoq4Hot, frame_flags) == CGAP_AOQ4_FRAME_FLAGS_OFFSET, "off frame_flags");
_Static_assert(offsetof(Aoq4Hot, profile_id) == CGAP_AOQ4_PROFILE_ID_OFFSET, "off profile_id");
_Static_assert(offsetof(Aoq4Hot, opcode_or_refusal) == CGAP_AOQ4_OPCODE_OR_REFUSAL_OFFSET, "off opcode");
_Static_assert(offsetof(Aoq4Hot, triage_or_band) == CGAP_AOQ4_TRIAGE_OR_BAND_OFFSET, "off triage");
_Static_assert(offsetof(Aoq4Hot, epoch_id) == CGAP_AOQ4_EPOCH_ID_OFFSET, "off epoch");
_Static_assert(offsetof(Aoq4Hot, sequence_no) == CGAP_AOQ4_SEQUENCE_NO_OFFSET, "off seq");
_Static_assert(offsetof(Aoq4Hot, payload_byte_len) == CGAP_AOQ4_PAYLOAD_BYTE_LEN_OFFSET, "off plen");
_Static_assert(offsetof(Aoq4Hot, route_tag) == CGAP_AOQ4_ROUTE_TAG_OFFSET, "off route");
_Static_assert(offsetof(Aoq4Hot, header_gmac_tag) == CGAP_AOQ4_HEADER_GMAC_TAG_OFFSET, "off gmac");
_Static_assert(offsetof(Aoq4Hot, epoch_id) % _Alignof(uint64_t) == 0, "epoch align");
_Static_assert(offsetof(Aoq4Hot, sequence_no) % _Alignof(uint64_t) == 0, "seq align");
_Static_assert(offsetof(Aoq4Hot, payload_byte_len) % _Alignof(uint64_t) == 0, "plen align");
_Static_assert(offsetof(Aoq4Hot, route_tag) % _Alignof(uint64_t) == 0, "route align");

static void put_le(uint8_t *out, size_t off, uint64_t v, size_t n) {
    for (size_t i = 0; i < n; i++) {
        out[off + i] = (uint8_t)(v >> (8 * i));
    }
}

int main(void) {
    Aoq4Hot h = {{'A', 'O', 'Q', '4'}, CGAP_AOQ4_WIRE_VERSION,
                 CGAP_AOQ4_FLAG_SHA512_ANCHOR | CGAP_AOQ4_FLAG_ARROW_SLAB,
                 CGAP_AOQ4_PROFILE_CNSA2_PURE_L5, 1, 0, 0x0102030405060708ULL,
                 0x1112131415161718ULL, 128, 0xA1A2A3A4A5A6A7A8ULL, {0}};
    for (unsigned i = 0; i < 16; i++) {
        h.header_gmac_tag[i] = (uint8_t)(0xF0 + i);
    }
    uint8_t out[64] = {0};
    for (size_t i = 0; i < 4; i++) {
        out[offsetof(Aoq4Hot, magic) + i] = h.magic[i];
    }
    put_le(out, CGAP_AOQ4_WIRE_VERSION_OFFSET, h.wire_version, 2);
    put_le(out, CGAP_AOQ4_FRAME_FLAGS_OFFSET, h.frame_flags, 2);
    put_le(out, CGAP_AOQ4_PROFILE_ID_OFFSET, h.profile_id, 2);
    put_le(out, CGAP_AOQ4_OPCODE_OR_REFUSAL_OFFSET, h.opcode_or_refusal, 2);
    put_le(out, CGAP_AOQ4_TRIAGE_OR_BAND_OFFSET, h.triage_or_band, 4);
    put_le(out, CGAP_AOQ4_EPOCH_ID_OFFSET, h.epoch_id, 8);
    put_le(out, CGAP_AOQ4_SEQUENCE_NO_OFFSET, h.sequence_no, 8);
    put_le(out, CGAP_AOQ4_PAYLOAD_BYTE_LEN_OFFSET, h.payload_byte_len, 8);
    put_le(out, CGAP_AOQ4_ROUTE_TAG_OFFSET, h.route_tag, 8);
    for (size_t i = 0; i < 16; i++) {
        out[CGAP_AOQ4_HEADER_GMAC_TAG_OFFSET + i] = h.header_gmac_tag[i];
    }
    for (size_t i = 0; i < sizeof out; i++) {
        printf("%02x", out[i]);
    }
    printf("\n");
    return 0;
}
