package shm

import (
	"unsafe"

	"avec.chatman.dev/cgap/courts/interop-chicago/corpus"
)

// unsafeSliceFacts reinterprets a mapped wire buffer as a []corpus.Fact view
// WITHOUT copying. Pure Go `unsafe`, zero cgo: the mapping is plain memory.
//
// Lifetime: the returned slice aliases b's backing memory; it is valid only
// while b (and any underlying mapping) stays live and unmodified in size.
// Returns nil for a buffer shorter than one Fact or a misaligned base.
func unsafeSliceFacts(b []byte) []corpus.Fact {
	if len(b) < corpus.FactBytes {
		return nil
	}
	if uintptr(unsafe.Pointer(&b[0]))%unsafe.Alignof(corpus.Fact{}) != 0 {
		return nil
	}
	return unsafe.Slice((*corpus.Fact)(unsafe.Pointer(&b[0])), len(b)/corpus.FactBytes)
}
